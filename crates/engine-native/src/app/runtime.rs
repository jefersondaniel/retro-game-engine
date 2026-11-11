//! Native frame loop for desktop, Android, and iOS.
//!
//! This module wires the shared `Game` contract to winit events, asset loading,
//! the native audio backend, portable input resolution, and the native
//! OpenGL renderer. On Android, `suspended`/`resumed` drop and rebuild the
//! window surface (the GL context survives), pause the audio stream, and stop
//! frames until the activity is visible again. Keep the per-frame ordering aligned with the wasm runtime:
//! sample input, prepare loads/subsystems, collect worker replies, call
//! `Game::frame`, then draw. Workers (ADR 0022) are OS threads; exit waits
//! briefly for their current messages.

use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::Context as _;
use engine_core::host::{
    finish_storage_blocking, refresh_renderer_backend_caps_for_reset, thread_workers, GameAdapter,
    HostAdapter, RuntimeBuilder, StorageDriver, MAX_FRAME_DT,
};
use engine_core::{
    Assets, Audio, FrameContext, Game, GameConfig, HostEffect, InputBindings, InputResolver,
    LoadDependencyRequester, RenderStats, Renderer, RendererConfig, Rumble, SampledInputs, Storage,
    UVec2, ViewportConfig, Workers,
};
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow};
use winit::window::WindowId;

use super::audio::{NativeAudioDiagnostics, NativeAudioDiagnosticsReader, NativeAudioOutput};
use super::diagnostics::{should_request_redraw, HostReportLimiter};
use super::event_loop::create_event_loop;
use super::frame_pacing::{NativeFrameDriver, NativeFrameLimiter};
#[cfg(feature = "frame-stages")]
use super::frame_stages::{
    AudioRefill, FrameFlags, FrameStageRecord, FrameStageRecorder, HostStage,
};
use super::gl::{create_windowed_context, NativeGl, NativeGlDiagnostics, WindowedContext};
use super::input::NativeInput;
use super::keep_screen_on::KeepScreenOn;
use super::storage::{start_storage, EXIT_FLUSH_TIMEOUT};
use engine_audio::SoftwareAudioBackend;
use engine_core::host::load_workers::LoadWorkerPool;
#[cfg(feature = "frame-stages")]
use engine_glow::frame_stages::StageClock;

#[path = "runtime_capture.rs"]
mod capture_policy;

/// How long exit waits for workers to finish their current message.
/// Code that only a build with frame-stage recording has (the `frame-stages`
/// feature): without it, what is inside expands to nothing, so the frame
/// loop reads no clock and keeps nothing for it.
#[cfg(feature = "frame-stages")]
macro_rules! with_frame_stages {
    ($($code:tt)*) => { $($code)* };
}
#[cfg(not(feature = "frame-stages"))]
macro_rules! with_frame_stages {
    ($($code:tt)*) => {};
}

const WORKER_SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(5);
/// How often to ask again for a redraw the platform has not delivered. Window
/// events still wake the loop at once; this only keeps a request from being
/// lost for good.
const UNDELIVERED_REDRAW_RECHECK: Duration = Duration::from_millis(100);
const MAX_NATIVE_AUDIO_SAMPLE_RATE: u32 = 384_000;
const MAX_NATIVE_AUDIO_CHANNELS: u16 = 32;
const NATIVE_AUDIO_PRIME_HZ: u32 = 60;
/// Mixed audio kept queued ahead of the device: about three 60 Hz frames, so
/// a dropped frame or two does not run the callback dry.
const NATIVE_AUDIO_TARGET_QUEUE: Duration = Duration::from_millis(50);
/// The first fill queues more: the first presented frames compile shaders
/// and upload textures. Later frames mix nothing until the queue is back at
/// the target, so this only adds latency while the game starts.
const NATIVE_AUDIO_STARTUP_QUEUE: Duration = Duration::from_millis(150);
const MAX_NATIVE_AUDIO_FRAME_BUFFER_SAMPLES: usize =
    (MAX_NATIVE_AUDIO_SAMPLE_RATE as usize / 4) * MAX_NATIVE_AUDIO_CHANNELS as usize;

pub(crate) fn run<G: Game>() -> anyhow::Result<()> {
    run_with_options::<G>(RuntimeOptions::default()).map(|_| ())
}

pub(crate) fn run_with_options<G: Game>(
    options: RuntimeOptions,
) -> anyhow::Result<Option<FrameCapture>> {
    let event_loop = create_event_loop()?;
    event_loop.set_control_flow(ControlFlow::Poll);
    let mut app = NativeApp::<G>::new(options);
    let event_result = event_loop.run_app(&mut app);
    if let Err(error) = event_result {
        return Err(anyhow::anyhow!("native event loop failed: {error}"));
    }
    if let Some(error) = app.error.take() {
        return Err(error);
    }
    if app.state.is_none() {
        return Err(event_loop_exited_before_runtime_started());
    }
    Ok(app.capture.take())
}

fn event_loop_exited_before_runtime_started() -> anyhow::Error {
    anyhow::anyhow!("native event loop exited before desktop runtime started")
}

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct RuntimeOptions {
    pub(crate) capture_frame: Option<u64>,
    pub(crate) capture_ready: Option<fn(RenderStats) -> bool>,
    pub(crate) max_frames: Option<u64>,
    pub(crate) audio_mode: RuntimeAudioMode,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum RuntimeAudioMode {
    #[default]
    RealDevice,
    #[cfg(feature = "smoke")]
    SilentForVisualSmoke,
}

#[derive(Debug)]
#[cfg_attr(not(feature = "smoke"), allow(dead_code))]
pub(crate) struct FrameCapture {
    pub(crate) frame: u64,
    pub(crate) size: UVec2,
    pub(crate) pixels_rgba8: Vec<u8>,
    pub(crate) render_stats: RenderStats,
    pub(crate) diagnostics: NativeGlDiagnostics,
}

struct NativeApp<G: Game> {
    options: RuntimeOptions,
    config: GameConfig,
    state: Option<NativeRuntime<G>>,
    error: Option<anyhow::Error>,
    capture: Option<FrameCapture>,
}

impl<G: Game> NativeApp<G> {
    fn new(options: RuntimeOptions) -> Self {
        super::logging::install();
        Self {
            options,
            config: G::config(),
            state: None,
            error: None,
            capture: None,
        }
    }

    fn fail(&mut self, event_loop: &ActiveEventLoop, error: anyhow::Error) {
        self.error = Some(error);
        self.exit(event_loop);
    }

    /// Stop the app. Desktop and Android leave the event loop and `run`
    /// returns. On iOS winit ignores `exit()` and `run_app` never returns
    /// (UIKit owns the main loop), so the host finishes here instead: dropping
    /// the runtime waits for workers and saved data, then any error is
    /// reported and the process ends, as on Android.
    fn exit(&mut self, event_loop: &ActiveEventLoop) {
        #[cfg(target_os = "ios")]
        {
            let _ = event_loop;
            drop(self.state.take());
            let code = match self.error.take() {
                Some(error) => {
                    eprintln!("ios host stopped with an error: {error:#}");
                    1
                }
                None => 0,
            };
            std::process::exit(code);
        }
        #[cfg(not(target_os = "ios"))]
        event_loop.exit();
    }
}

impl<G: Game> ApplicationHandler for NativeApp<G> {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.error.is_some() {
            return;
        }
        event_loop.set_control_flow(ControlFlow::Poll);
        if let Some(state) = self.state.as_mut() {
            state.frame_driver.reset_next_dt();
            if let Err(error) = state.resume_after_suspend() {
                self.fail(event_loop, error);
            }
            return;
        }
        match NativeRuntime::<G>::new(event_loop, self.config, self.options) {
            Ok(state) => self.state = Some(state),
            Err(error) => self.fail(event_loop, error),
        }
    }

    /// Android runs its input drain right after this in the same iteration; the
    /// host reads the queue first and keeps it until `about_to_wait` (ADR 0054).
    #[cfg(target_os = "android")]
    fn new_events(&mut self, _event_loop: &ActiveEventLoop, _cause: winit::event::StartCause) {
        if let Some(state) = self.state.as_mut() {
            state.input_collector.begin_loop_iteration();
        }
    }

    fn suspended(&mut self, event_loop: &ActiveEventLoop) {
        if let Some(state) = self.state.as_mut() {
            state.frame_driver.reset_next_dt();
            if let Err(error) = state.suspend() {
                self.fail(event_loop, error);
                return;
            }
        }
        // No drawable frames until `resumed`; don't spin the loop meanwhile.
        event_loop.set_control_flow(ControlFlow::Wait);
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        window_id: WindowId,
        event: WindowEvent,
    ) {
        let Some(state) = self.state.as_mut() else {
            return;
        };
        if state.window_id() != window_id {
            return;
        }
        state.input_collector.handle_window_event(&event);
        if let WindowEvent::Focused(focused) = event {
            state.focused = focused;
        }
        if matches!(event, WindowEvent::Focused(false)) {
            state.frame_driver.reset_next_dt();
        }
        if matches!(event, WindowEvent::Focused(true)) {
            request_full_screen();
        }
        if matches!(event, WindowEvent::RedrawRequested) {
            state.redraw_pending = false;
        }
        match event {
            WindowEvent::CloseRequested => {
                state.stopped = true;
                self.exit(event_loop);
            }
            event if should_resize_surface_for_window_event(&event) => {
                state.windowed.resize();
            }
            WindowEvent::RedrawRequested if !state.windowed.has_surface() => {}
            WindowEvent::RedrawRequested => match state.tick(event_loop, self.options) {
                Ok(capture) => {
                    if self.capture.is_none() {
                        self.capture = capture;
                    }
                    if state.stopped {
                        self.exit(event_loop);
                    }
                }
                Err(error) => self.fail(event_loop, error),
            },
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if let Some(state) = self.state.as_mut() {
            #[cfg(target_os = "android")]
            state.input_collector.end_loop_iteration();
            if state.windowed.has_surface()
                && should_request_redraw(self.error.is_some(), state.stopped)
            {
                // An Android app covered by another window (a screensaver,
                // say) is paused but keeps its surface: winit delivers no
                // redraws and `suspended` never comes. Asking again at once
                // would spin a core until the app is uncovered.
                if state.redraw_pending {
                    state.windowed.request_redraw();
                    event_loop.set_control_flow(ControlFlow::WaitUntil(
                        Instant::now() + UNDELIVERED_REDRAW_RECHECK,
                    ));
                    return;
                }
                // Without vsync, wait for the next display interval instead
                // of spinning.
                let interval = state.windowed.frame_limit();
                match state.frame_limiter.wait_until(interval, Instant::now()) {
                    Some(deadline) => event_loop.set_control_flow(ControlFlow::WaitUntil(deadline)),
                    None => {
                        event_loop.set_control_flow(ControlFlow::Poll);
                        state.redraw_pending = true;
                        state.windowed.request_redraw();
                    }
                }
            }
        }
    }
}

/// Android: hide the status and navigation bars (sticky immersive mode). The
/// window then grows, and winit reports the new size as a resize. Desktop
/// windows keep their decorations.
fn request_full_screen() {
    #[cfg(target_os = "android")]
    super::android::request_immersive_mode();
}

fn should_resize_surface_for_window_event(event: &WindowEvent) -> bool {
    matches!(
        event,
        WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. }
    )
}

struct NativeRuntime<G: Game> {
    adapter: GameAdapter<G>,
    assets: Assets,
    _loader_pool: LoadWorkerPool,
    renderer: Renderer,
    audio: Audio,
    storage: Storage,
    storage_driver: StorageDriver,
    workers: Workers,
    audio_output: Option<NativeAudioOutput>,
    audio_diagnostics: Option<NativeAudioDiagnosticsReader>,
    last_audio_diagnostics: NativeAudioDiagnostics,
    audio_output_buffer: Vec<i16>,
    audio_pump: NativeAudioPump,
    input_collector: NativeInput,
    input_resolver: InputResolver,
    input_bindings: InputBindings,
    input: SampledInputs,
    rumble: Rumble,
    host_effects: Vec<HostEffect>,
    render_stats: RenderStats,
    gl: NativeGl,
    windowed: WindowedContext,
    keep_screen_on: KeepScreenOn,
    frame_driver: NativeFrameDriver,
    frame_limiter: NativeFrameLimiter,
    /// Window focus; false while an Android app is suspended.
    focused: bool,
    /// A redraw was requested and has not been delivered yet.
    redraw_pending: bool,
    pending_graphics_reset: bool,
    stopped: bool,
    #[cfg(feature = "frame-stages")]
    frame_stages: FrameStageRecorder,
}

impl<G: Game> NativeRuntime<G> {
    fn new(
        event_loop: &ActiveEventLoop,
        config: GameConfig,
        options: RuntimeOptions,
    ) -> anyhow::Result<Self> {
        let size = validate_internal_resolution(config.internal_resolution)
            .context("native runtime rejected game internal resolution")?;
        let input_config = config
            .input
            .validate()
            .context("native runtime rejected input config")?;
        let (windowed, gl_context, context_kind) =
            create_windowed_context(event_loop, config.title, size)
                .context("native window/OpenGL startup failed")?;
        let gl = NativeGl::new(gl_context, context_kind, windowed.host_fences())
            .context("native OpenGL renderer initialization failed")?;
        let backend_caps = gl.backend_caps();

        let mut runtime_builder =
            RuntimeBuilder::new().context("native runtime failed to allocate resource owner")?;
        let mut assets = runtime_builder.take_assets()?;
        assets.set_path_case(config.asset_path_case);
        for loader in G::loaders() {
            assets
                .register_boxed(loader)
                .context("native runtime failed to register a game loader")?;
        }
        let sources = super::loader::host_sources(config.asset_path_case)
            .context("native asset sources failed to open")?;
        let dependency_requester: Arc<dyn LoadDependencyRequester> = assets.dependency_requester();
        let load_channels = assets
            .load_channels()
            .ok_or_else(|| anyhow::anyhow!("asset load channels were already taken"))?;
        let mut renderer = runtime_builder
            .take_renderer(RendererConfig {
                viewport: ViewportConfig {
                    size,
                    projection: config.projection,
                },
                backend_caps,
                ..RendererConfig::default()
            })
            .context("native renderer construction failed")?;
        renderer.set_render_resolution(config.render_resolution);
        renderer.set_present_filter(config.present_filter);
        renderer.set_texture_budget(config.texture_budget);
        let audio_config = config.audio;
        let mut runtime_audio =
            create_audio(&mut runtime_builder, audio_config, options.audio_mode)
                .context("native audio startup failed")?;
        let mut audio = runtime_audio.audio;
        // The format the mix runs at, which the device may have changed from the requested one.
        let audio_config = runtime_audio.mix_format;
        let audio_output_buffer = Vec::new();
        let audio_pump = NativeAudioPump::new(audio_config);
        let input_collector =
            NativeInput::new(&input_config).context("native input startup failed")?;
        let input_resolver = InputResolver::new(&input_config);
        let input = SampledInputs::empty_for_host_config(&input_config);
        let mut input_bindings = InputBindings::for_host_config(&input_config);
        let mut rumble = Rumble::default();
        let mut host_effects = Vec::new();
        let (storage_driver, mut storage) =
            start_storage::<G>(&config).context("native saved-data startup failed")?;
        let mut workers = thread_workers::<G>().context("native worker startup failed")?;
        let frame_driver = NativeFrameDriver::new();
        let mut first_ctx = FrameContext {
            frame: 0,
            dt: Duration::ZERO,
            time: frame_driver.time_now(),
            focused: true,
            input: &input,
            input_bindings: &mut input_bindings,
            rumble: &mut rumble,
            render_stats: RenderStats::default(),
            assets: &mut assets,
            renderer: &mut renderer,
            audio: &mut audio,
            storage: &mut storage,
            workers: &mut workers,
            host_effects: &mut host_effects,
        };
        // Requests submitted by Game::new remain queued until all fallible game
        // construction is complete. Otherwise an error could join a worker
        // waiting for an Assets reservation before Assets itself is dropped.
        let (adapter, loader_pool) = LoadWorkerPool::start_after(
            || GameAdapter::<G>::new(&mut first_ctx).context("native game construction failed"),
            "engine-native",
            load_channels.requests,
            load_channels.completions,
            dependency_requester,
            sources,
        )
        .context("native asset load worker startup failed")?;

        // Schedule the first frame immediately; some desktop compositors do not
        // deliver an initial redraw without an explicit request after startup.
        windowed.request_redraw();
        request_full_screen();

        Ok(Self {
            adapter,
            assets,
            _loader_pool: loader_pool,
            renderer,
            audio,
            storage,
            storage_driver,
            workers,
            audio_output: runtime_audio.output.take(),
            audio_diagnostics: runtime_audio.diagnostics.take(),
            last_audio_diagnostics: runtime_audio.initial_diagnostics,
            audio_output_buffer,
            audio_pump,
            input_collector,
            input_resolver,
            input,
            input_bindings,
            rumble,
            host_effects,
            render_stats: RenderStats::default(),
            gl,
            windowed,
            keep_screen_on: KeepScreenOn::new(config.title),
            frame_driver,
            frame_limiter: NativeFrameLimiter::default(),
            focused: true,
            redraw_pending: false,
            pending_graphics_reset: false,
            stopped: false,
            #[cfg(feature = "frame-stages")]
            frame_stages: FrameStageRecorder::new(audio_config.sample_rate, audio_config.channels),
        })
    }

    fn window_id(&self) -> WindowId {
        self.windowed.window_id()
    }

    /// Android pause: the native window is about to be destroyed.
    fn suspend(&mut self) -> anyhow::Result<()> {
        if !self.windowed.has_surface() {
            return Ok(());
        }
        if let Some(output) = &self.audio_output {
            output.set_paused(true);
        }
        self.focused = false;
        self.input_collector
            .handle_window_event(&WindowEvent::Focused(false));
        self.windowed
            .suspend_surface()
            .context("native runtime could not release the window surface on suspend")
    }

    /// Android resume after a pause; a no-op on desktop, where the surface
    /// never goes away.
    fn resume_after_suspend(&mut self) -> anyhow::Result<()> {
        if self.windowed.has_surface() {
            return Ok(());
        }
        self.windowed
            .resume_surface()
            .context("native runtime could not rebuild the window surface on resume")?;
        if let Some(output) = &self.audio_output {
            output.set_paused(false);
        }
        self.focused = true;
        request_full_screen();
        self.windowed.request_redraw();
        Ok(())
    }

    fn tick(
        &mut self,
        event_loop: &ActiveEventLoop,
        options: RuntimeOptions,
    ) -> anyhow::Result<Option<FrameCapture>> {
        if self.stopped {
            return Ok(None);
        }

        with_frame_stages! {
            let stage_start = StageClock::now();
        }
        let frame_step = self.frame_driver.begin_frame();
        with_frame_stages! {
            let mut stage_record = FrameStageRecord::begin(frame_step.frame, stage_start);
            stage_record.dt_ns = frame_step.dt.as_nanos() as u64;
            if frame_step.dt.is_zero() {
                stage_record.flags.set(FrameFlags::DT_RESET);
            }
            if self.focused {
                stage_record.flags.set(FrameFlags::FOCUSED);
            }
            if self.pending_graphics_reset {
                stage_record.flags.set(FrameFlags::GRAPHICS_RESET);
            }
        }
        self.host_effects.clear();
        if self.pending_graphics_reset {
            self.pending_graphics_reset = false;
            self.perform_graphics_reset(event_loop, frame_step.frame)
                .with_context(|| {
                    format!(
                        "native frame {} graphics reset handling failed",
                        frame_step.frame
                    )
                })?;
            self.host_effects.clear();
            if self.stopped {
                return Ok(None);
            }
        }

        let physical_output_size = self.windowed.physical_size();
        self.input_collector.sample_into_for_viewport(
            self.renderer.viewport(),
            physical_output_size,
            &self.input_bindings,
            &mut self.input,
        );
        self.input_resolver.resolve(&mut self.input);

        self.assets.prepare().with_context(|| {
            format!(
                "native frame {} asset completion prepare failed",
                frame_step.frame
            )
        })?;
        // Images placed from here on may go on pages the GPU finished with.
        self.gl.poll_gpu_completion(&mut self.renderer);
        self.assets
            .prepare_renderer(&mut self.renderer)
            .with_context(|| {
                format!(
                    "native frame {} renderer asset prepare failed",
                    frame_step.frame
                )
            })?;
        self.assets
            .prepare_audio(&mut self.audio)
            .with_context(|| {
                format!(
                    "native frame {} audio asset prepare failed",
                    frame_step.frame
                )
            })?;
        self.renderer.prepare().with_context(|| {
            format!("native frame {} renderer prepare failed", frame_step.frame)
        })?;
        self.audio
            .prepare()
            .with_context(|| format!("native frame {} audio prepare failed", frame_step.frame))?;

        self.workers.pump();
        with_frame_stages! {
            let stage_start = stage_record.end_host_stage(HostStage::Preparation, stage_start);
        }
        let mut ctx = FrameContext {
            frame: frame_step.frame,
            dt: frame_step.dt,
            time: frame_step.time,
            focused: self.focused,
            input: &self.input,
            input_bindings: &mut self.input_bindings,
            rumble: &mut self.rumble,
            render_stats: self.render_stats,
            assets: &mut self.assets,
            renderer: &mut self.renderer,
            audio: &mut self.audio,
            storage: &mut self.storage,
            workers: &mut self.workers,
            host_effects: &mut self.host_effects,
        };
        self.adapter
            .frame(&mut ctx)
            .with_context(|| format!("native frame {} game frame failed", frame_step.frame))?;
        drop(ctx);
        with_frame_stages! {
            let stage_start = stage_record.end_host_stage(HostStage::Application, stage_start);
        }
        self.input_collector.apply_rumble(&mut self.rumble);
        self.storage_driver.pump(&mut self.storage, frame_step.dt);
        with_frame_stages! {
            let stage_start = stage_record.end_host_stage(HostStage::AfterApplication, stage_start);
            let audio_before = self.last_audio_diagnostics;
        }

        let queued_samples = self
            .audio_output
            .as_ref()
            .map(NativeAudioOutput::queued_samples);
        let audio_sample_count = self
            .audio_pump
            .sample_count(frame_step.dt, queued_samples)
            .with_context(|| format!("native frame {} audio pump failed", frame_step.frame))?;
        if audio_sample_count > 0 {
            self.audio_output_buffer.resize(audio_sample_count, 0);
            self.audio.fill(&mut self.audio_output_buffer);
            if let Some(output) = &mut self.audio_output {
                output.push_samples(&self.audio_output_buffer);
            }
        }
        self.report_audio_output_diagnostics(frame_step.frame);
        with_frame_stages! {
            let stage_start = stage_record.end_host_stage(HostStage::AudioFill, stage_start);
            stage_record.audio = audio_refill(
                queued_samples,
                audio_sample_count,
                self.audio_diagnostics.is_some(),
                audio_before,
                self.last_audio_diagnostics,
            );
            if physical_output_size.x == 0 || physical_output_size.y == 0 {
                stage_record.flags.set(FrameFlags::NO_SURFACE);
            }
        }
        self.render_stats = self
            .gl
            .render(&mut self.renderer, physical_output_size)
            .with_context(|| format!("native frame {} OpenGL render failed", frame_step.frame))?;
        with_frame_stages! {
            let stage_start = stage_record.end_host_stage(HostStage::Render, stage_start);
            stage_record.render = self.render_stats;
            stage_record.set_renderer(self.gl.renderer_stages());
        }
        let capture =
            if options.should_capture(frame_step.frame, self.render_stats) {
                Some(FrameCapture {
                    frame: frame_step.frame,
                    size: physical_output_size,
                    pixels_rgba8: self.gl.capture_rgba8(physical_output_size).with_context(
                        || format!("native frame {} OpenGL capture failed", frame_step.frame),
                    )?,
                    render_stats: self.render_stats,
                    diagnostics: self.gl.diagnostics(),
                })
            } else {
                None
            };
        with_frame_stages! {
            // The read-back of a capture falls in the remainder.
            let stage_start = if capture.is_some() {
                stage_record.flags.set(FrameFlags::CAPTURED);
                StageClock::now()
            } else {
                stage_start
            };
        }
        self.windowed
            .swap_buffers()
            .with_context(|| format!("native frame {} buffer swap failed", frame_step.frame))?;
        with_frame_stages! {
            let stage_start = stage_record.end_host_stage(HostStage::Swap, stage_start);
        }
        self.apply_host_effects(event_loop, frame_step.frame)
            .with_context(|| format!("native frame {} host effects failed", frame_step.frame))?;
        with_frame_stages! {
            let stage_end = stage_record.end_host_stage(HostStage::HostEffects, stage_start);
        }
        if options.should_stop_after_frame(frame_step.frame, capture.is_some()) {
            self.stopped = true;
        }
        with_frame_stages! {
            stage_record.returned_ns = stage_end.monotonic_ns;
            self.finish_frame_stages(stage_record);
        }
        Ok(capture)
    }

    /// Keeps the frame's record while sampling, and writes a finished sample.
    #[cfg(feature = "frame-stages")]
    fn finish_frame_stages(&mut self, record: FrameStageRecord) {
        let Some(sample) = self.frame_stages.finish_frame(record) else {
            return;
        };
        let frames = sample.records.len();
        let validity = if sample.is_valid() {
            "complete"
        } else {
            "invalid: more frames than the storage holds"
        };
        match sample.write() {
            Ok(path) => engine_core::log::info!(
                "frame stages: {frames} frame(s), {validity}, written to {}",
                path.display()
            ),
            Err(error) => {
                engine_core::log::warn!("frame stages: could not write the sample: {error}")
            }
        }
    }

    fn apply_host_effects(
        &mut self,
        event_loop: &ActiveEventLoop,
        frame: u64,
    ) -> anyhow::Result<()> {
        let actions = collect_host_effect_actions(&self.host_effects);
        let mut report_limiter = HostReportLimiter::default();
        for action in actions {
            match action {
                NativeHostEffectAction::RequestQuit => {
                    self.stopped = true;
                }
                NativeHostEffectAction::RequestOutputSize(size) => {
                    if let Some(applied) = self.windowed.request_inner_size(size) {
                        if let Some(message) = output_size_request_report(size, applied) {
                            if report_limiter.record() {
                                eprintln!("native host report at frame {frame}: {message}");
                            }
                        }
                    }
                }
                NativeHostEffectAction::SetWindowTitle(title) => {
                    self.windowed.set_title(&title);
                }
                NativeHostEffectAction::ReportError(message) => {
                    if report_limiter.record() {
                        eprintln!("native host report at frame {frame}: {message}");
                    }
                }
                NativeHostEffectAction::RequestGraphicsReset => {
                    self.pending_graphics_reset = true;
                }
                NativeHostEffectAction::SetFullscreen(fullscreen) => {
                    self.windowed.set_fullscreen(fullscreen);
                }
                NativeHostEffectAction::SetCursorVisible(visible) => {
                    self.windowed.set_cursor_visible(visible);
                }
                NativeHostEffectAction::SetKeepScreenOn(on) => {
                    self.keep_screen_on.set(on);
                }
                #[cfg(feature = "frame-stages")]
                NativeHostEffectAction::SampleFrameStages(sampling) => {
                    self.frame_stages.request(sampling);
                }
            }
        }
        if report_limiter.suppressed() > 0 {
            eprintln!(
                "native host report at frame {frame}: suppressed {} additional report(s) this frame",
                report_limiter.suppressed()
            );
        }

        if self.stopped {
            event_loop.exit();
        }
        Ok(())
    }

    fn perform_graphics_reset(
        &mut self,
        event_loop: &ActiveEventLoop,
        frame: u64,
    ) -> anyhow::Result<()> {
        self.gl.reset_cached_gpu_state();
        refresh_renderer_backend_caps_for_reset(&mut self.renderer, self.gl.backend_caps())
            .context("native graphics reset rejected refreshed renderer capabilities")?;
        self.host_effects.clear();
        let mut ctx = FrameContext {
            frame,
            dt: Duration::ZERO,
            time: self.frame_driver.time_now(),
            focused: self.focused,
            input: &self.input,
            input_bindings: &mut self.input_bindings,
            rumble: &mut self.rumble,
            render_stats: self.render_stats,
            assets: &mut self.assets,
            renderer: &mut self.renderer,
            audio: &mut self.audio,
            storage: &mut self.storage,
            workers: &mut self.workers,
            host_effects: &mut self.host_effects,
        };
        self.adapter
            .on_graphics_reset(&mut ctx)
            .context("native game graphics-reset callback failed")?;
        drop(ctx);
        self.input_collector.apply_rumble(&mut self.rumble);
        self.apply_host_effects(event_loop, frame)
            .context("native graphics-reset host effects failed")
    }

    fn report_audio_output_diagnostics(&mut self, frame: u64) {
        let Some(reader) = &self.audio_diagnostics else {
            return;
        };
        let current = reader.snapshot();
        for report in audio_output_diagnostic_reports(self.last_audio_diagnostics, current) {
            eprintln!("native audio output at frame {frame}: {report}");
        }
        self.last_audio_diagnostics = current;
    }
}

fn validate_internal_resolution(size: UVec2) -> anyhow::Result<UVec2> {
    if size.x == 0 || size.y == 0 {
        anyhow::bail!(
            "game internal resolution must be non-zero, got {}x{}",
            size.x,
            size.y
        );
    }
    Ok(size)
}

fn create_audio(
    runtime: &mut RuntimeBuilder,
    audio_config: engine_core::AudioConfig,
    mode: RuntimeAudioMode,
) -> anyhow::Result<NativeRuntimeAudio> {
    validate_native_audio_config(audio_config)?;
    match mode {
        RuntimeAudioMode::RealDevice => {
            // The mix runs at the rate the device plays, which is the requested one unless
            // the device can't play it.
            let mix_format = NativeAudioOutput::choose_format(audio_config)?;
            if mix_format != audio_config {
                engine_core::log::warn!(
                    "audio: the output device doesn't play {} Hz; mixing at {} Hz",
                    audio_config.sample_rate,
                    mix_format.sample_rate
                );
            }
            let audio_backend = SoftwareAudioBackend::new(mix_format)?;
            let output =
                NativeAudioOutput::new(mix_format, audio_backend.stream_diagnostics_reader())?;
            let diagnostics = output.diagnostics_reader();
            let initial_diagnostics = diagnostics.snapshot();
            Ok(NativeRuntimeAudio {
                audio: runtime.take_audio_with_backend(mix_format, Box::new(audio_backend))?,
                mix_format,
                output: Some(output),
                diagnostics: Some(diagnostics),
                initial_diagnostics,
            })
        }
        #[cfg(feature = "smoke")]
        RuntimeAudioMode::SilentForVisualSmoke => Ok(NativeRuntimeAudio {
            audio: runtime.take_audio(audio_config)?,
            mix_format: audio_config,
            output: None,
            diagnostics: None,
            initial_diagnostics: NativeAudioDiagnostics::default(),
        }),
    }
}

impl<G: Game> Drop for NativeRuntime<G> {
    fn drop(&mut self) {
        // Exit is the one place blocking is fine: make sure saves land on disk.
        if !self.workers.shutdown(WORKER_SHUTDOWN_TIMEOUT) {
            eprintln!(
                "native workers: a worker was still busy after {WORKER_SHUTDOWN_TIMEOUT:?}; exiting without waiting"
            );
        }
        if !finish_storage_blocking(
            &mut self.storage_driver,
            &mut self.storage,
            EXIT_FLUSH_TIMEOUT,
        ) {
            if let engine_core::StorageStatus::Failed(error) = self.storage.status() {
                eprintln!("native storage: saved data may be incomplete: {error}");
            } else {
                eprintln!("native storage: timed out writing saved data on exit");
            }
        }
    }
}

/// A frame's audio refill: what was queued, what was pushed, and the
/// output's counts since the reading before this one.
#[cfg(feature = "frame-stages")]
fn audio_refill(
    queued_before: Option<usize>,
    requested: usize,
    deltas_read: bool,
    before: NativeAudioDiagnostics,
    after: NativeAudioDiagnostics,
) -> AudioRefill {
    let delta =
        |after: u64, before: u64| u32::try_from(after.saturating_sub(before)).unwrap_or(u32::MAX);
    AudioRefill {
        queued_before: queued_before.map(|queued| queued as u32),
        requested: requested as u32,
        underrun_samples: delta(after.underrun_samples, before.underrun_samples),
        dropped_samples: delta(after.dropped_samples, before.dropped_samples),
        stream_errors: delta(after.stream_errors, before.stream_errors),
        deltas_read,
    }
}

struct NativeRuntimeAudio {
    audio: Audio,
    /// The format the mix runs at: the requested one unless the device can't play it.
    mix_format: engine_core::AudioConfig,
    output: Option<NativeAudioOutput>,
    diagnostics: Option<NativeAudioDiagnosticsReader>,
    initial_diagnostics: NativeAudioDiagnostics,
}

fn audio_output_diagnostic_reports(
    previous: NativeAudioDiagnostics,
    current: NativeAudioDiagnostics,
) -> Vec<String> {
    let dropped_delta = current
        .dropped_samples
        .saturating_sub(previous.dropped_samples);
    let underrun_delta = current
        .underrun_samples
        .saturating_sub(previous.underrun_samples);
    let stream_error_delta = current.stream_errors.saturating_sub(previous.stream_errors);

    let mut reports = Vec::new();
    if underrun_delta > 0 {
        reports.push(format!(
            "wrote {underrun_delta} silent sample(s) because the output ring was empty"
        ));
    }
    if dropped_delta > 0 {
        reports.push(format!(
            "dropped {dropped_delta} sample(s) because the output ring was full"
        ));
    }
    if stream_error_delta > 0 {
        reports.push(format!(
            "observed {stream_error_delta} stream error callback(s)"
        ));
    }
    reports
}

fn validate_native_audio_config(config: engine_core::AudioConfig) -> anyhow::Result<()> {
    if config.sample_rate == 0 {
        anyhow::bail!("native desktop audio sample rate must be non-zero");
    }
    if config.channels == 0 {
        anyhow::bail!("native desktop audio channel count must be non-zero");
    }
    if config.sample_rate > MAX_NATIVE_AUDIO_SAMPLE_RATE {
        anyhow::bail!(
            "native desktop audio sample rate {} exceeds supported maximum {}",
            config.sample_rate,
            MAX_NATIVE_AUDIO_SAMPLE_RATE
        );
    }
    if config.channels > MAX_NATIVE_AUDIO_CHANNELS {
        anyhow::bail!(
            "native desktop audio channel count {} exceeds supported maximum {}",
            config.channels,
            MAX_NATIVE_AUDIO_CHANNELS
        );
    }
    native_audio_max_frame_buffer_samples(config)?;
    Ok(())
}

fn native_audio_max_frame_buffer_samples(
    config: engine_core::AudioConfig,
) -> anyhow::Result<usize> {
    let frames = (config.sample_rate / 4).max(1) as usize;
    let samples = frames
        .checked_mul(config.channels.max(1) as usize)
        .ok_or_else(|| {
            anyhow::anyhow!("native desktop audio maximum frame buffer size overflowed")
        })?;
    if samples > MAX_NATIVE_AUDIO_FRAME_BUFFER_SAMPLES {
        anyhow::bail!(
            "native desktop audio maximum frame buffer requires {samples} samples, exceeding maximum {MAX_NATIVE_AUDIO_FRAME_BUFFER_SAMPLES}"
        );
    }
    Ok(samples)
}

#[derive(Debug)]
struct NativeAudioPump {
    sample_rate: u32,
    channels: u16,
    fractional_frames: f64,
    primed: bool,
}

impl NativeAudioPump {
    fn new(config: engine_core::AudioConfig) -> Self {
        Self {
            sample_rate: config.sample_rate,
            channels: config.channels,
            fractional_frames: 0.0,
            primed: false,
        }
    }

    /// Samples to mix this frame. With a device (`queued_samples` known) the
    /// pump refills the output ring to a target level instead of mixing by
    /// elapsed time: a late frame then only drains the cushion, and the
    /// silence the callback wrote during a stall is not queued again as
    /// extra latency. Without a device (visual smoke) it mixes by `dt`.
    fn sample_count(
        &mut self,
        dt: Duration,
        queued_samples: Option<usize>,
    ) -> anyhow::Result<usize> {
        let whole_frames = match queued_samples {
            Some(queued_samples) => {
                let queued_frames = queued_samples / self.channels.max(1) as usize;
                self.target_queue_frames(dt).saturating_sub(queued_frames)
            }
            None => self.frames_for_dt(dt),
        };

        let sample_count = whole_frames
            .checked_mul(self.channels.max(1) as usize)
            .ok_or_else(|| anyhow::anyhow!("native desktop audio pump sample count overflowed"))?;
        if sample_count > MAX_NATIVE_AUDIO_FRAME_BUFFER_SAMPLES {
            anyhow::bail!(
                "native desktop audio pump requested {sample_count} samples, exceeding maximum {MAX_NATIVE_AUDIO_FRAME_BUFFER_SAMPLES}"
            );
        }
        Ok(sample_count)
    }

    /// Queue `NATIVE_AUDIO_TARGET_QUEUE` (`NATIVE_AUDIO_STARTUP_QUEUE` on the
    /// first fill), or two frames when the game runs slower than that, so the
    /// ring outlasts the next frame either way. The cap keeps the request
    /// within the frame buffer limit.
    fn target_queue_frames(&mut self, dt: Duration) -> usize {
        let mut target = NATIVE_AUDIO_TARGET_QUEUE.max(dt * 2);
        if !std::mem::replace(&mut self.primed, true) {
            target = target.max(NATIVE_AUDIO_STARTUP_QUEUE);
        }
        let target = target.min(MAX_FRAME_DT);
        (target.as_secs_f64() * self.sample_rate as f64).ceil() as usize
    }

    fn frames_for_dt(&mut self, dt: Duration) -> usize {
        let frames = dt.as_secs_f64() * self.sample_rate as f64 + self.fractional_frames;
        let mut whole_frames = frames.floor() as usize;
        self.fractional_frames = frames - whole_frames as f64;

        if !self.primed {
            self.primed = true;
            whole_frames = whole_frames.max(audio_prime_frames(self.sample_rate));
            self.fractional_frames = 0.0;
        }
        whole_frames
    }
}

fn audio_prime_frames(sample_rate: u32) -> usize {
    ((sample_rate / NATIVE_AUDIO_PRIME_HZ).max(1)) as usize
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum NativeHostEffectAction {
    RequestQuit,
    RequestOutputSize(UVec2),
    SetWindowTitle(String),
    ReportError(String),
    RequestGraphicsReset,
    SetFullscreen(bool),
    SetCursorVisible(bool),
    SetKeepScreenOn(bool),
    #[cfg(feature = "frame-stages")]
    SampleFrameStages(engine_core::FrameStageSampling),
}

fn collect_host_effect_actions(effects: &[HostEffect]) -> Vec<NativeHostEffectAction> {
    let mut actions = Vec::with_capacity(effects.len());
    for effect in effects {
        match effect {
            HostEffect::RequestQuit => {
                actions.push(NativeHostEffectAction::RequestQuit);
            }
            HostEffect::RequestOutputSize { width, height } => {
                actions.push(NativeHostEffectAction::RequestOutputSize(UVec2::new(
                    (*width).max(1),
                    (*height).max(1),
                )));
            }
            HostEffect::SetWindowTitle(title) => {
                actions.push(NativeHostEffectAction::SetWindowTitle(title.clone()));
            }
            HostEffect::ReportError(message) => {
                actions.push(NativeHostEffectAction::ReportError(message.clone()));
            }
            HostEffect::RequestGraphicsReset => {
                actions.push(NativeHostEffectAction::RequestGraphicsReset);
            }
            HostEffect::SetFullscreen(fullscreen) => {
                actions.push(NativeHostEffectAction::SetFullscreen(*fullscreen));
            }
            HostEffect::SetCursorVisible(visible) => {
                actions.push(NativeHostEffectAction::SetCursorVisible(*visible));
            }
            HostEffect::SetKeepScreenOn(on) => {
                actions.push(NativeHostEffectAction::SetKeepScreenOn(*on));
            }
            // Players copy files into the user:// directory themselves.
            HostEffect::ImportUserContent(_) => {}
            #[cfg(feature = "frame-stages")]
            HostEffect::SampleFrameStages(sampling) => {
                actions.push(NativeHostEffectAction::SampleFrameStages(*sampling));
            }
            // Recorded only by a build with the `frame-stages` feature.
            #[cfg(not(feature = "frame-stages"))]
            HostEffect::SampleFrameStages(_) => {}
        }
    }
    actions
}

fn output_size_request_report(requested: UVec2, applied: UVec2) -> Option<String> {
    if requested == applied {
        return None;
    }
    Some(format!(
        "native output size request was adjusted by the platform: requested {}x{}, applied {}x{}",
        requested.x, requested.y, applied.x, applied.y
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use winit::dpi::PhysicalSize;

    #[test]
    fn internal_resolution_rejects_zero_axes() {
        assert!(validate_internal_resolution(UVec2::new(320, 240)).is_ok());
        assert!(validate_internal_resolution(UVec2::new(0, 240)).is_err());
        assert!(validate_internal_resolution(UVec2::new(320, 0)).is_err());
    }

    #[test]
    fn audio_pump_refills_the_device_queue_to_its_target() {
        let mut pump = NativeAudioPump::new(engine_core::AudioConfig {
            sample_rate: 48_000,
            channels: 2,
        });
        let frame = Duration::from_millis(16);

        // The first fill queues 150 ms (14,400 samples at 48 kHz stereo);
        // after that the target is 50 ms (4,800 samples).
        assert_eq!(pump.sample_count(Duration::ZERO, Some(0)).unwrap(), 14_400);
        assert_eq!(pump.sample_count(frame, Some(12_864)).unwrap(), 0);
        assert_eq!(pump.sample_count(frame, Some(3_264)).unwrap(), 1_536);
        assert_eq!(pump.sample_count(frame, Some(4_800)).unwrap(), 0);
        assert_eq!(pump.sample_count(frame, Some(9_000)).unwrap(), 0);
    }

    #[test]
    fn audio_pump_covers_slow_frames_then_returns_to_its_target() {
        let mut pump = NativeAudioPump::new(engine_core::AudioConfig {
            sample_rate: 48_000,
            channels: 2,
        });

        // A 100 ms frame queues two such frames; the stall's silence is not
        // queued again, and later frames mix nothing until the queue is back
        // at 50 ms.
        assert_eq!(
            pump.sample_count(Duration::from_millis(100), Some(0))
                .unwrap(),
            19_200
        );
        assert_eq!(
            pump.sample_count(Duration::from_millis(16), Some(17_664))
                .unwrap(),
            0
        );
        // Stalls past the frame-dt clamp stay within the frame buffer limit.
        assert_eq!(
            pump.sample_count(Duration::from_secs(1), Some(0)).unwrap(),
            24_000
        );
    }

    #[test]
    fn audio_pump_primes_then_tracks_elapsed_time() {
        let mut pump = NativeAudioPump::new(engine_core::AudioConfig {
            sample_rate: 48_000,
            channels: 2,
        });

        assert_eq!(
            pump.sample_count(Duration::ZERO, None)
                .expect("prime sample count should fit"),
            1_600
        );
        assert_eq!(
            pump.sample_count(Duration::from_millis(16), None)
                .expect("elapsed sample count should fit"),
            1_536
        );
        assert_eq!(
            pump.sample_count(Duration::from_millis(17), None)
                .expect("elapsed sample count should fit"),
            1_632
        );
    }

    #[test]
    fn audio_pump_preserves_fractional_frames() {
        let mut pump = NativeAudioPump::new(engine_core::AudioConfig {
            sample_rate: 44_100,
            channels: 2,
        });

        assert_eq!(
            pump.sample_count(Duration::ZERO, None)
                .expect("prime sample count should fit"),
            1_470
        );
        let sample_counts = (0..10)
            .map(|_| {
                pump.sample_count(Duration::from_micros(1_000), None)
                    .expect("fractional sample count should fit")
            })
            .collect::<Vec<_>>();

        assert_eq!(sample_counts.iter().sum::<usize>(), 882);
        assert!(sample_counts.contains(&88));
        assert!(sample_counts.contains(&90));
    }

    #[test]
    fn native_audio_config_validation_rejects_zero_values_before_device_setup() {
        assert!(validate_native_audio_config(engine_core::AudioConfig {
            sample_rate: 48_000,
            channels: 2,
        })
        .is_ok());

        let sample_rate_error = validate_native_audio_config(engine_core::AudioConfig {
            sample_rate: 0,
            channels: 2,
        })
        .expect_err("zero sample rate should fail");
        assert!(sample_rate_error.to_string().contains("sample rate"));

        let channel_error = validate_native_audio_config(engine_core::AudioConfig {
            sample_rate: 48_000,
            channels: 0,
        })
        .expect_err("zero channels should fail");
        assert!(channel_error.to_string().contains("channel count"));
    }

    #[test]
    fn native_audio_config_validation_rejects_unbounded_allocations() {
        let sample_rate_error = validate_native_audio_config(engine_core::AudioConfig {
            sample_rate: MAX_NATIVE_AUDIO_SAMPLE_RATE + 1,
            channels: 2,
        })
        .expect_err("oversized sample rate should fail");
        assert!(sample_rate_error.to_string().contains("sample rate"));
        assert!(sample_rate_error.to_string().contains("maximum"));

        let channel_error = validate_native_audio_config(engine_core::AudioConfig {
            sample_rate: 48_000,
            channels: MAX_NATIVE_AUDIO_CHANNELS + 1,
        })
        .expect_err("oversized channel count should fail");
        assert!(channel_error.to_string().contains("channel count"));
        assert!(channel_error.to_string().contains("maximum"));
    }

    #[test]
    fn native_audio_max_frame_buffer_sample_count_is_checked() {
        assert_eq!(
            native_audio_max_frame_buffer_samples(engine_core::AudioConfig {
                sample_rate: 48_000,
                channels: 2,
            })
            .expect("default config should fit"),
            24_000
        );

        let max_samples = native_audio_max_frame_buffer_samples(engine_core::AudioConfig {
            sample_rate: MAX_NATIVE_AUDIO_SAMPLE_RATE,
            channels: MAX_NATIVE_AUDIO_CHANNELS,
        })
        .expect("maximum native config should fit");
        assert_eq!(max_samples, MAX_NATIVE_AUDIO_FRAME_BUFFER_SAMPLES);
    }

    #[test]
    fn audio_output_diagnostic_reports_only_new_failures() {
        let previous = NativeAudioDiagnostics {
            underrun_samples: 4,
            dropped_samples: 8,
            stream_errors: 1,
            ..NativeAudioDiagnostics::default()
        };
        let current = NativeAudioDiagnostics {
            callbacks: 10,
            drained_samples: 2_048,
            non_zero_samples: 1_024,
            underrun_samples: 7,
            dropped_samples: 13,
            stream_errors: 3,
            ..NativeAudioDiagnostics::default()
        };

        let reports = audio_output_diagnostic_reports(previous, current);

        assert_eq!(reports.len(), 3);
        assert!(reports[0].contains("3 silent sample"));
        assert!(reports[1].contains("dropped 5 sample"));
        assert!(reports[2].contains("2 stream error callback"));
    }

    #[test]
    fn audio_output_diagnostic_reports_ignore_unchanged_counters() {
        let diagnostics = NativeAudioDiagnostics {
            underrun_samples: 4,
            dropped_samples: 8,
            stream_errors: 1,
            ..NativeAudioDiagnostics::default()
        };

        assert!(audio_output_diagnostic_reports(diagnostics, diagnostics).is_empty());
    }

    #[test]
    fn event_loop_exit_before_runtime_start_is_an_error() {
        let error = event_loop_exited_before_runtime_started();

        assert!(error
            .to_string()
            .contains("native event loop exited before desktop runtime started"));
    }

    #[test]
    fn surface_resize_predicate_tracks_window_resize_events() {
        assert!(should_resize_surface_for_window_event(
            &WindowEvent::Resized(PhysicalSize::new(640, 360))
        ));
        assert!(!should_resize_surface_for_window_event(
            &WindowEvent::CloseRequested
        ));
    }

    #[test]
    fn host_effect_actions_preserve_order_and_cover_all_native_effects() {
        let effects = vec![
            HostEffect::RequestOutputSize {
                width: 640,
                height: 360,
            },
            HostEffect::SetWindowTitle("first".to_owned()),
            HostEffect::RequestOutputSize {
                width: 0,
                height: 0,
            },
            HostEffect::ReportError("diagnostic".to_owned()),
            HostEffect::RequestGraphicsReset,
            HostEffect::SetWindowTitle("second".to_owned()),
            HostEffect::SetFullscreen(true),
            HostEffect::SetCursorVisible(false),
            HostEffect::SetKeepScreenOn(true),
            HostEffect::RequestQuit,
        ];

        let actions = collect_host_effect_actions(&effects);

        assert_eq!(
            actions,
            vec![
                NativeHostEffectAction::RequestOutputSize(UVec2::new(640, 360)),
                NativeHostEffectAction::SetWindowTitle("first".to_owned()),
                NativeHostEffectAction::RequestOutputSize(UVec2::new(1, 1)),
                NativeHostEffectAction::ReportError("diagnostic".to_owned()),
                NativeHostEffectAction::RequestGraphicsReset,
                NativeHostEffectAction::SetWindowTitle("second".to_owned()),
                NativeHostEffectAction::SetFullscreen(true),
                NativeHostEffectAction::SetCursorVisible(false),
                NativeHostEffectAction::SetKeepScreenOn(true),
                NativeHostEffectAction::RequestQuit,
            ]
        );
    }

    #[test]
    fn output_size_request_report_names_platform_adjustments() {
        assert!(output_size_request_report(UVec2::new(640, 360), UVec2::new(640, 360)).is_none());

        let report = output_size_request_report(UVec2::new(640, 360), UVec2::new(642, 361))
            .expect("platform-adjusted output size should be reported");
        assert!(report.contains("requested 640x360"));
        assert!(report.contains("applied 642x361"));
    }
}
