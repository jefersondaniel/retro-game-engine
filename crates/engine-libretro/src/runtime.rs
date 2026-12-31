//! One thread-affine game session driven by frontend callbacks.
//!
//! The core proxy owns negotiation; this module owns engine state and frame
//! ordering. A session draws with one of two backends for its whole life
//! (`Graphics`): OpenGL, whose objects are optional across loss/reset and
//! never deleted by Drop, or the CPU renderer (`soft.rs`), which holds nothing
//! outside the core's memory. Everything but the drawing is the same code.
//! Saved data (ADR 0021) defaults to `FileStorage` in the frontend save
//! directory; Drop waits briefly for pending writes. Workers (ADR 0022) are OS
//! threads; Drop waits for them because the frontend may unload the core's
//! code afterwards, and a thread still running it would crash the frontend.
use crate::{
    audio::{AudioPump, FPS},
    input::Input,
    output_plan::Output,
    output_quality::{OutputQuality, SceneDrawing},
    soft::SoftOutput,
};
use engine_core::host::load_workers::LoadWorkerPool;
use engine_core::{
    host::{
        finish_storage_blocking, load_storage_blocking, refresh_renderer_backend_caps_for_reset,
        thread_workers, GameAdapter, HostAdapter, RuntimeBuilder, StorageDriver,
    },
    *,
};
use engine_glow::{ContextOwnership, GlowRenderer};
use glow::HasContext;
use libretro::{ControllerDevice, Runtime};
use std::{
    path::PathBuf,
    time::{Duration, Instant, SystemTime},
};

/// The largest logical size a game may have under libretro, on each side.
/// It bounds the game's coordinate space, not the frames handed to the
/// frontend, which `output_plan.rs` announces (ADR 0100).
pub(crate) const MAX_GEOMETRY: u32 = 2048;

/// What a session draws with.
// There is one of these a session and it is never copied about, so the
// larger variant costs nothing worth a box and its indirection.
#[allow(clippy::large_enum_variant)]
pub(crate) enum Graphics {
    /// The frontend's OpenGL context. `None` between a context's destruction
    /// and the next reset: frames wait for it.
    Gl(Option<GlowRenderer>),
    /// The CPU renderer and the frame it hands the frontend.
    Soft(SoftOutput),
}

impl Graphics {
    pub(crate) fn soft() -> Self {
        Self::Soft(SoftOutput::new())
    }

    fn backend_caps(&self) -> RendererBackendCaps {
        match self {
            Self::Gl(Some(gl)) => gl.backend_caps(),
            Self::Gl(None) => unreachable!("a session starts with a live context"),
            Self::Soft(soft) => soft.backend_caps(),
        }
    }

    /// Free what a failed session start leaves behind. The context that
    /// made the GL objects is current: the caller was handed it just now.
    fn discard(self) {
        if let Self::Gl(Some(gl)) = self {
            unsafe {
                gl.delete_with_current_context();
            }
        }
    }
}
const STORAGE_LOAD_TIMEOUT: Duration = Duration::from_secs(10);
const STORAGE_FLUSH_TIMEOUT: Duration = Duration::from_secs(5);
/// Long, because returning while a worker thread still runs core code risks
/// a crash when the frontend unloads the core.
const WORKER_SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(30);
pub(crate) struct Session<G: Game> {
    adapter: GameAdapter<G>,
    // Before the pool: dropping Assets releases workers waiting on
    // owner-thread dependency reservations, so the pool can join them.
    assets: Assets,
    _loader: LoadWorkerPool,
    renderer: Renderer,
    audio: Audio,
    storage: Storage,
    storage_driver: StorageDriver,
    workers: Workers,
    audio_pump: AudioPump,
    input_source: Input,
    resolver: InputResolver,
    input_bindings: InputBindings,
    input: SampledInputs,
    rumble: Rumble,
    effects: Vec<HostEffect>,
    frame: u64,
    /// Origin of `ctx.time.elapsed()`.
    started: Instant,
    stats: RenderStats,
    graphics: Graphics,
    /// How the last OpenGL frame's scene was drawn, said in the log when it
    /// changes.
    scene_drawing: Option<SceneDrawing>,
}

/// Libretro calls `retro_run` exactly `FPS` times per emulated second, and
/// the core never loses focus: the frontend stops calling it instead.
fn frame_time(started: Instant) -> FrameTime {
    FrameTime::new_for_host(
        started.elapsed(),
        SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap_or_default(),
        FramePacing::Fixed { hz: FPS },
    )
}
impl<G: Game> Session<G> {
    pub fn new(
        config: GameConfig,
        root: PathBuf,
        user_root: Option<PathBuf>,
        save_root: PathBuf,
        graphics: Graphics,
    ) -> anyhow::Result<Self> {
        let backend_caps = graphics.backend_caps();
        let result = (|| {
            let input_config = config.input.validate()?;
            let audio_pump = AudioPump::new(config.audio)?;
            let mut builder = RuntimeBuilder::new()?;
            let mut assets = builder.take_assets()?;
            assets.set_path_case(config.asset_path_case);
            for loader in G::loaders() {
                assets.register_boxed(loader)?;
            }
            let channels = assets
                .load_channels()
                .ok_or_else(|| anyhow::anyhow!("load channels already taken"))?;
            let deps = assets.dependency_requester();
            let mut renderer = builder.take_renderer(RendererConfig {
                viewport: ViewportConfig {
                    size: config.internal_resolution,
                    projection: config.projection,
                },
                backend_caps,
                ..Default::default()
            })?;
            renderer.set_render_resolution(config.render_resolution);
            renderer.set_present_filter(config.present_filter);
            renderer.set_texture_budget(config.texture_budget);
            let mut audio = builder.take_audio_with_backend(
                config.audio,
                Box::new(engine_audio::SoftwareAudioBackend::new(config.audio)?),
            )?;
            let backend = G::storage().unwrap_or_else(|| Box::new(FileStorage::new(save_root)));
            let (mut storage_driver, mut storage) =
                StorageDriver::start(config.storage_id, backend)?;
            load_storage_blocking(&mut storage_driver, &mut storage, STORAGE_LOAD_TIMEOUT)?;
            let input = SampledInputs::empty_for_host_config(&input_config);
            let mut input_bindings = InputBindings::for_host_config(&input_config);
            let mut rumble = Rumble::default();
            let mut effects = Vec::new();
            let mut workers = thread_workers::<G>()?;
            let started = Instant::now();
            let adapter = GameAdapter::<G>::new(&mut FrameContext {
                frame: 0,
                dt: Duration::ZERO,
                time: frame_time(started),
                focused: true,
                available_heap_bytes: None,
                input: &input,
                input_bindings: &mut input_bindings,
                rumble: &mut rumble,
                render_stats: RenderStats::default(),
                assets: &mut assets,
                renderer: &mut renderer,
                audio: &mut audio,
                storage: &mut storage,
                workers: &mut workers,
                host_effects: &mut effects,
            });
            // Start load threads only after construction succeeds, as on
            // native: a failure must not join a loader waiting on Assets.
            let started_loads = adapter.and_then(|adapter| {
                let loader = LoadWorkerPool::start(
                    "engine-libretro",
                    channels.requests,
                    channels.completions,
                    deps,
                    crate::loader::host_sources(root, user_root, config.asset_path_case),
                )?;
                Ok((adapter, loader))
            });
            let (adapter, loader) = match started_loads {
                Ok(started) => started,
                Err(error) => {
                    shutdown_workers(&mut workers);
                    return Err(error);
                }
            };
            // Construction effects are unsupported; startup uses GameConfig.
            effects.clear();
            Ok(Self {
                adapter,
                assets,
                _loader: loader,
                renderer,
                audio,
                storage,
                storage_driver,
                workers,
                audio_pump,
                input_source: Input::new(&input_config),
                resolver: InputResolver::new(&input_config),
                input,
                input_bindings,
                rumble,
                effects,
                frame: 0,
                started,
                stats: RenderStats::default(),
                // Put in below: until the session exists, a failure must
                // still be able to free the GL objects.
                graphics: Graphics::Gl(None),
                scene_drawing: None,
            })
        })();
        match result {
            Ok(mut session) => {
                session.graphics = graphics;
                // Only now, so a start that failed left no thread behind.
                if let Graphics::Soft(soft) = &mut session.graphics {
                    soft.start_threads();
                }
                Ok(session)
            }
            Err(error) => {
                graphics.discard();
                Err(error)
            }
        }
    }
    /// Write pending saved data before this session is replaced (soft reset)
    /// or dropped, so a following session loads the latest values.
    pub fn flush_storage(&mut self) {
        if !finish_storage_blocking(
            &mut self.storage_driver,
            &mut self.storage,
            STORAGE_FLUSH_TIMEOUT,
        ) {
            eprintln!(
                "libretro: saved game data may be incomplete: {:?}",
                self.storage.status()
            );
        }
    }
    /// Whether a frame can be drawn now: always on the CPU, and with OpenGL
    /// while the frontend's context is alive.
    pub fn has_graphics(&self) -> bool {
        !matches!(self.graphics, Graphics::Gl(None))
    }
    /// The GL renderer, taken out; `None` on the CPU or with no context.
    fn take_gl(&mut self) -> Option<GlowRenderer> {
        match &mut self.graphics {
            Graphics::Gl(gl) => gl.take(),
            Graphics::Soft(_) => None,
        }
    }
    pub fn abandon_graphics(&mut self) {
        if let Some(gl) = self.take_gl() {
            gl.abandon_after_context_loss();
        }
    }
    pub fn destroy_graphics(&mut self) {
        if let Some(gl) = self.take_gl() {
            unsafe {
                gl.delete_with_current_context();
            }
        }
    }
    pub fn take_graphics_context(&mut self) -> anyhow::Result<glow::Context> {
        let gl = self
            .take_gl()
            .ok_or_else(|| anyhow::anyhow!("no live graphics context"))?;
        // Called only on the owner thread while the same context remains current.
        Ok(unsafe { gl.destroy_and_take_context() })
    }
    pub fn reset_graphics(&mut self, gl: GlowRenderer) -> anyhow::Result<()> {
        self.abandon_graphics();
        if let Err(error) =
            refresh_renderer_backend_caps_for_reset(&mut self.renderer, gl.backend_caps())
        {
            unsafe {
                gl.delete_with_current_context();
            }
            return Err(error);
        }
        self.graphics = Graphics::Gl(Some(gl));
        self.graphics_were_reset()
    }
    /// Tell the game its graphics were reset (`Game::on_graphics_reset`).
    fn graphics_were_reset(&mut self) -> anyhow::Result<()> {
        self.effects.clear();
        self.adapter.on_graphics_reset(&mut FrameContext {
            frame: self.frame,
            dt: Duration::ZERO,
            time: frame_time(self.started),
            focused: true,
            available_heap_bytes: None,
            input: &self.input,
            input_bindings: &mut self.input_bindings,
            rumble: &mut self.rumble,
            render_stats: self.stats,
            assets: &mut self.assets,
            renderer: &mut self.renderer,
            audio: &mut self.audio,
            storage: &mut self.storage,
            workers: &mut self.workers,
            host_effects: &mut self.effects,
        })?;
        Ok(())
    }
    /// One frame. `output` says what size it is drawn at, and tells the
    /// frontend (ADR 0100); with OpenGL, `quality` says what size its scene
    /// is drawn at (ADR 0101).
    pub fn tick(
        &mut self,
        rt: &mut Runtime<'_>,
        devices: &[ControllerDevice],
        output: &mut Output,
        quality: OutputQuality,
    ) -> anyhow::Result<()> {
        if !self.has_graphics() {
            return Ok(());
        }
        // Libretro paces frames; its input and rumble clock is frame time.
        let frame_clock = Duration::from_secs_f64(self.frame as f64 / FPS as f64);
        self.input_source.sample(
            rt,
            devices,
            self.renderer.viewport().size,
            frame_clock,
            &self.input_bindings,
            &mut self.input,
        );
        self.resolver.resolve(&mut self.input);
        self.assets.prepare()?;
        // Images placed from here on may go on pages the GPU finished with
        // (ADR 0071). The frontend's context is current through `retro_run`.
        if let Graphics::Gl(Some(gl)) = &mut self.graphics {
            unsafe { gl.poll_gpu_completion(&mut self.renderer) };
        }
        self.assets.prepare_renderer(&mut self.renderer)?;
        self.assets.prepare_audio(&mut self.audio)?;
        self.renderer.prepare()?;
        self.audio.prepare()?;
        self.workers.pump();
        self.adapter.frame(&mut FrameContext {
            frame: self.frame,
            dt: Duration::from_secs_f64(1.0 / FPS as f64),
            time: frame_time(self.started),
            focused: true,
            available_heap_bytes: None,
            input: &self.input,
            input_bindings: &mut self.input_bindings,
            rumble: &mut self.rumble,
            render_stats: self.stats,
            assets: &mut self.assets,
            renderer: &mut self.renderer,
            audio: &mut self.audio,
            storage: &mut self.storage,
            workers: &mut self.workers,
            host_effects: &mut self.effects,
        })?;
        self.input_source
            .apply_rumble(&mut self.rumble, frame_clock);
        self.storage_driver
            .pump(&mut self.storage, Duration::from_secs_f64(1.0 / FPS as f64));
        self.audio_pump.fill(&mut self.audio);
        self.audio_pump
            .submit(|samples| rt.audio_sample_batch(samples));
        // The game keeps its logical size; the frame may have fewer pixels.
        let logical = self.renderer.viewport().size;
        let output_plan = output.frame(rt, logical);
        let size = output_plan.drawn;
        self.stats = match &mut self.graphics {
            Graphics::Gl(gl) => {
                let fbo = rt.current_framebuffer().ok_or_else(|| {
                    anyhow::anyhow!("frontend current framebuffer callback unavailable")
                })?;
                let gl = gl.as_mut().expect("checked at the top of the frame");
                let stats = match quality.scene_size(size, logical) {
                    Some(scene) => unsafe {
                        gl.render_supersampled(&mut self.renderer, size, Some(fbo), scene)?
                    },
                    None => unsafe { gl.render(&mut self.renderer, size, Some(fbo))? },
                };
                rt.video_refresh_hw(size.x, size.y, 0);
                // What was drawn, which a driver refusing the larger image
                // makes the frame's size.
                let drawing = SceneDrawing {
                    quality,
                    frame: size,
                    scene: gl.supersampled_scene(),
                };
                if self.scene_drawing != Some(drawing) {
                    rt.logger()
                        .info(format!("retro-game-engine: {}", drawing.describe()));
                    self.scene_drawing = Some(drawing);
                }
                stats
            }
            // The CPU renderer draws at the frame's size whatever the
            // quality (ADR 0101).
            Graphics::Soft(soft) => soft.frame(&mut self.renderer, rt, size)?,
        };
        let mut reset = false;
        let mut quitting = false;
        for effect in self.effects.drain(..) {
            match effect {
                HostEffect::RequestQuit => {
                    rt.environment().shutdown();
                    quitting = true;
                }
                HostEffect::ReportError(message) => {
                    rt.logger().error(&message);
                    rt.set_message(message, 180);
                }
                HostEffect::RequestGraphicsReset => reset = true,
                // The frontend owns the window, fullscreen, cursor, and whether
                // the screen sleeps (RetroArch's suspend_screensaver_enable).
                HostEffect::RequestOutputSize { .. }
                | HostEffect::SetWindowTitle(_)
                | HostEffect::SetFullscreen(_)
                | HostEffect::SetCursorVisible(_)
                | HostEffect::SetKeepScreenOn(_)
                | HostEffect::ImportUserContent(_)
                // Frame stages are recorded only by native hosts.
                | HostEffect::SampleFrameStages(_) => {}
            }
        }
        if reset {
            match &mut self.graphics {
                Graphics::Gl(_) => {
                    let context = self.take_graphics_context()?;
                    let gl = graphics_from_context(rt, context)?;
                    self.reset_graphics(gl)?;
                }
                // Nothing is held outside the core's memory, so there is
                // nothing to rebuild: the next frame is drawn whole, and the
                // game gets the callback it asked for, as on the other hosts.
                Graphics::Soft(soft) => {
                    soft.forget();
                    self.graphics_were_reset()?;
                }
            }
        }
        // Only for a frame that was handed over, of a game that goes on: a
        // frame that failed returned above, and one that quit needs no more.
        if !quitting {
            output.frame_submitted(rt, &output_plan);
        }
        if self.audio_pump.dropped > 0 && self.frame % 600 == 0 {
            rt.logger().warn(format!(
                "libretro audio frontend backlog dropped {} samples",
                self.audio_pump.dropped
            ));
        }
        self.frame = self.frame.saturating_add(1);
        Ok(())
    }
}
pub(crate) fn create_graphics(rt: &mut Runtime<'_>) -> anyhow::Result<GlowRenderer> {
    let gl = rt.create_glow_context().map_err(anyhow::Error::msg)?;
    graphics_from_context(rt, gl)
}

pub(crate) fn graphics_from_context(
    rt: &mut Runtime<'_>,
    gl: glow::Context,
) -> anyhow::Result<GlowRenderer> {
    let version = gl.version();
    let context = if version.is_embedded {
        if version.major >= 3 {
            engine_gl::LibretroGlContext::OpenGlEs3
        } else {
            engine_gl::LibretroGlContext::OpenGlEs2
        }
    } else {
        engine_gl::LibretroGlContext::OpenGL
    };
    rt.logger()
        .info(format!("retro-game-engine GL context: {version:?}"));
    unsafe {
        GlowRenderer::new(
            gl,
            context,
            ContextOwnership::Shared,
            UVec2::splat(MAX_GEOMETRY),
        )
    }
}

fn shutdown_workers(workers: &mut Workers) {
    if !workers.shutdown(WORKER_SHUTDOWN_TIMEOUT) {
        eprintln!(
            "libretro: a worker was still busy after {WORKER_SHUTDOWN_TIMEOUT:?}; the frontend may crash if it unloads the core now"
        );
    }
}

impl<G: Game> Drop for Session<G> {
    fn drop(&mut self) {
        shutdown_workers(&mut self.workers);
        self.flush_storage();
    }
}
