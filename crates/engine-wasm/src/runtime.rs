//! Browser runtime orchestration for the wasm host runner.
//!
//! The runtime wires the framework subsystems to browser input, loading,
//! WebAudio, and WebGL. Preserve the frame order here when adding host behavior:
//! apply WebGL context loss/restore, sample input, drain loads, prepare
//! subsystems, collect worker replies, call `Game::frame`, pump saved-data
//! writes, then draw. While the
//! context is lost, frames keep running and only drawing is skipped.
//!
//! `Game::new` runs once saved data (IndexedDB by default) has loaded. A
//! synchronous backend constructs the game inside `run`; an async one finishes
//! loading over the first animation frames, which draw nothing until then.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::mpsc::TryRecvError;
use std::sync::Arc;
use std::time::Duration;

use engine_core::host::{
    refresh_renderer_backend_caps_for_reset, GameAdapter, HostAdapter, RuntimeBuilder,
    StorageDriver,
};
use engine_core::{
    Assets, Audio, CompletedLoadTx, FrameContext, Game, HostEffect, InputBindings, InputResolver,
    LoadDependencyRequester, LoadRequestRx, RenderStats, Renderer, RendererConfig, Rumble,
    SampledInputs, Storage, UVec2, ViewportConfig, WorkerRegistry, Workers,
};
use wasm_bindgen::prelude::Closure;

use crate::audio::WebAudioBackend;
use crate::browser::{
    canvas, install_canvas_output_listeners, normalize_size, request_animation_frame,
    set_canvas_image_rendering, set_document_title, CanvasFullscreen, CanvasImageRendering,
    CanvasOutputClampReason, CanvasOutputClampTransition, CanvasOutputListeners,
    CanvasOutputSnapshot, CanvasOutputState, LogicalOutputCap, ScreenWakeLock, UserGestures,
};
use crate::diagnostics::Diagnostics;
use crate::input::BrowserInput;
use crate::lifecycle::{install_lifecycle_listeners, FrameClock, LifecycleListeners, PageFocus};
use crate::loader::{spawn_load, DecodeScheduler, OffThreadDecoder};
use crate::storage::IndexedDbStorage;
use crate::user_content::UserContentImporter;
use crate::webgl::{BrowserGl, ContextTransition};
use crate::worker::WebWorkerExecutor;

/// How long the first frames wait for saved data before starting without it.
const STORAGE_LOAD_TIMEOUT: Duration = Duration::from_secs(10);

pub(crate) fn run<G: Game>() -> anyhow::Result<()> {
    let diagnostics = Diagnostics::new();
    let config = G::config();
    // Before the rest of startup allocates, so what it loads lands in the
    // reserved space (ADR 0083).
    diagnostics.heap_reserved(crate::heap::reserve(config.web_heap));
    let input_config = config.input.validate()?;
    let size = validate_internal_resolution(config.internal_resolution)?;
    let canvas = canvas(config.title, size)?;
    let gl = BrowserGl::new(&canvas)?;
    let output_state = Rc::new(RefCell::new(CanvasOutputState::new(
        size,
        gl.output_limits(),
    )));
    let output_listeners = install_canvas_output_listeners(&canvas, Rc::clone(&output_state))?;
    let backend_caps = gl.backend_caps();

    let mut runtime_builder = RuntimeBuilder::new()?;
    let mut assets = runtime_builder.take_assets()?;
    assets.set_path_case(config.asset_path_case);
    for loader in G::loaders() {
        assets.register_boxed(loader)?;
    }
    let dependency_requester = assets.dependency_requester();
    let load_channels = assets
        .load_channels()
        .ok_or_else(|| anyhow::anyhow!("asset load channels were already taken"))?;
    let mut renderer = runtime_builder.take_renderer(RendererConfig {
        viewport: ViewportConfig {
            size,
            projection: config.projection,
        },
        backend_caps,
        ..RendererConfig::default()
    })?;
    renderer.set_render_resolution(config.render_resolution);
    renderer.set_present_filter(config.present_filter);
    renderer.set_texture_budget(config.texture_budget);
    let web_audio = WebAudioBackend::new(diagnostics.clone())?;
    let audio_unlock = web_audio.unlock_handle();
    let audio = runtime_builder.take_audio_with_backend(config.audio, Box::new(web_audio))?;
    let gestures = UserGestures::default();
    let fullscreen = CanvasFullscreen::new(&canvas, gestures.clone(), config.fullscreen);
    let wake_lock = ScreenWakeLock::new(gestures.clone())?;
    let user_content = UserContentImporter::new(
        config.storage_id.as_str().unwrap_or("default"),
        gestures.clone(),
    );
    let drop_listeners = user_content.listen_for_drops(&canvas)?;
    let input_collector = BrowserInput::new(
        &canvas,
        ViewportConfig {
            size,
            projection: config.projection,
        },
        Rc::clone(&output_state),
        audio_unlock,
        gestures,
        &input_config,
    )?;
    let frame_clock = FrameClock::new();
    let lifecycle_listeners = install_lifecycle_listeners(
        &canvas,
        input_collector.lifecycle_handle(&canvas),
        frame_clock.reset_handle(),
        diagnostics.clone(),
    )?;
    let page_focus = PageFocus::new();
    let page_focus_listeners = page_focus.listen()?;
    let input_resolver = InputResolver::new(&input_config);
    let input = SampledInputs::empty_for_host_config(&input_config);
    let input_bindings = InputBindings::for_host_config(&input_config);
    let host_effects = Vec::new();
    let storage_backend = G::storage().unwrap_or_else(|| Box::new(IndexedDbStorage::new()));
    let (storage_driver, storage) = StorageDriver::start(config.storage_id, storage_backend)?;
    let worker_registry = WorkerRegistry::for_game::<G>()?;
    let off_thread_decoder =
        OffThreadDecoder::new(Arc::clone(&worker_registry), diagnostics.clone());
    let workers = Workers::new(
        Arc::clone(&worker_registry),
        Box::new(WebWorkerExecutor::new(worker_registry, diagnostics.clone())),
    );

    let mut runtime = WasmRuntime::<G> {
        adapter: None,
        assets,
        asset_requests: load_channels.requests,
        asset_completions: load_channels.completions,
        dependency_requester,
        decode_scheduler: DecodeScheduler::new(),
        off_thread_decoder,
        renderer,
        audio,
        storage,
        storage_driver,
        storage_wait_started_ms: crate::browser::now_ms(),
        started_ms: crate::browser::now_ms(),
        workers,
        input_collector,
        input_resolver,
        input,
        input_bindings,
        rumble: Rumble::default(),
        host_effects,
        render_stats: RenderStats::default(),
        gl,
        canvas,
        fullscreen,
        wake_lock,
        user_content,
        seen_user_content_revision: 0,
        _drop_listeners: drop_listeners,
        output_state,
        _output_listeners: output_listeners,
        _lifecycle_listeners: lifecycle_listeners,
        page_focus,
        _page_focus_listeners: page_focus_listeners,
        presentation_size: size,
        canvas_image_rendering: CanvasImageRendering::PageDefault,
        frame: 0,
        frame_clock,
        asset_path_case: config.asset_path_case,
        user_game: config.storage_id.as_str().unwrap_or("default").into(),
        stopped: false,
        diagnostics,
    };
    // Synchronous backends finish here, so construction errors still fail
    // startup directly; async backends finish from `tick`.
    runtime.start_game_when_storage_loaded()?;

    start_animation_loop(Rc::new(RefCell::new(runtime)))?;
    Ok(())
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

struct WasmRuntime<G: Game> {
    /// `None` until saved data has loaded and `Game::new` has run.
    adapter: Option<GameAdapter<G>>,
    assets: Assets,
    asset_requests: LoadRequestRx,
    asset_completions: CompletedLoadTx,
    dependency_requester: Arc<dyn LoadDependencyRequester>,
    decode_scheduler: DecodeScheduler,
    off_thread_decoder: OffThreadDecoder,
    renderer: Renderer,
    audio: Audio,
    storage: Storage,
    storage_driver: StorageDriver,
    storage_wait_started_ms: f64,
    /// Page-clock time at startup: the origin of `ctx.time.elapsed()`.
    started_ms: f64,
    workers: Workers,
    input_collector: BrowserInput,
    input_resolver: InputResolver,
    input_bindings: InputBindings,
    input: SampledInputs,
    rumble: Rumble,
    host_effects: Vec<HostEffect>,
    render_stats: RenderStats,
    gl: BrowserGl,
    canvas: web_sys::HtmlCanvasElement,
    fullscreen: CanvasFullscreen,
    wake_lock: ScreenWakeLock,
    user_content: UserContentImporter,
    seen_user_content_revision: u64,
    _drop_listeners: [crate::browser::EventListener; 2],
    output_state: Rc<RefCell<CanvasOutputState>>,
    _output_listeners: CanvasOutputListeners,
    _lifecycle_listeners: LifecycleListeners,
    /// `ctx.focused`, asked of the page only when it may have changed.
    page_focus: PageFocus,
    _page_focus_listeners: Vec<crate::browser::EventListener>,
    presentation_size: UVec2,
    /// The canvas's `image-rendering` as last set (`PageDefault` at first:
    /// the engine has set nothing).
    canvas_image_rendering: CanvasImageRendering,
    frame: u64,
    frame_clock: FrameClock,
    asset_path_case: engine_core::AssetPathCase,
    /// Names the game's `user://` directory.
    user_game: Rc<str>,
    stopped: bool,
    diagnostics: Diagnostics,
}

impl<G: Game> WasmRuntime<G> {
    fn tick(&mut self, timestamp_ms: f64) -> anyhow::Result<()> {
        if self.stopped {
            return Ok(());
        }

        self.diagnostics.begin_frame();
        let dt = self.frame_clock.advance(timestamp_ms);
        if self.frame_clock.resumed() {
            // A browser may drop a hidden page's canvas without losing the
            // context; the next frame is drawn even if it is a repeat.
            self.gl.forget_canvas_frame();
        }
        self.host_effects.clear();
        if !self.start_game_when_storage_loaded()? {
            return Ok(());
        }
        self.apply_context_transition()?;
        let output_snapshot = self.prepare_output_for_frame();
        if self.page_focus.event_pending() {
            // Back from another tab or the back-forward cache, a pad may
            // show without a connection event.
            self.input_collector.note_page_event();
        }
        self.input_collector
            .sample_into(&self.input_bindings, &mut self.input);
        self.input_resolver.resolve(&mut self.input);
        let revision = self.user_content.revision();
        if revision != self.seen_user_content_revision {
            self.seen_user_content_revision = revision;
            self.assets.note_user_content_changed();
        }

        self.drain_load_requests();
        self.off_thread_decoder.pump();
        self.assets.prepare()?;
        // Images placed from here on may go on pages the GPU finished with
        // (ADR 0071).
        self.gl.poll_gpu_completion(&mut self.renderer);
        self.assets.prepare_renderer(&mut self.renderer)?;
        self.assets.prepare_audio(&mut self.audio)?;
        self.renderer.prepare()?;
        self.audio.prepare()?;

        self.workers.pump();
        let mut ctx = FrameContext {
            frame: self.frame,
            dt,
            time: crate::browser::frame_time(timestamp_ms, self.started_ms),
            focused: self.page_focus.focused(timestamp_ms),
            available_heap_bytes: None,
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
        let adapter = self
            .adapter
            .as_mut()
            .expect("tick returns early until the game is constructed");
        adapter.frame(&mut ctx)?;
        drop(ctx);
        self.input_collector.apply_rumble(&mut self.rumble);
        self.storage_driver.pump(&mut self.storage, dt);
        self.input_collector.set_viewport(self.renderer.viewport());
        let output_snapshot = self.follow_renderer_output_after_game_frame(output_snapshot);

        let rendered = self
            .gl
            .render(&mut self.renderer, output_snapshot.physical_output_size);
        if let Some(error) = self.gl.take_earlier_gl_error() {
            self.diagnostics.webgl_error_left_by_earlier_call(error);
        }
        self.render_stats = rendered?;
        self.apply_host_effects()?;

        self.frame += 1;
        Ok(())
    }

    /// Construct the game once saved data is available. Returns whether the
    /// game exists.
    fn start_game_when_storage_loaded(&mut self) -> anyhow::Result<bool> {
        if self.adapter.is_some() {
            return Ok(true);
        }
        if !self.storage_driver.poll_load(&mut self.storage) {
            // A browser that never answers IndexedDB must not keep the game
            // from starting; it runs without saved data instead.
            let waited_ms = crate::browser::now_ms() - self.storage_wait_started_ms;
            if waited_ms < STORAGE_LOAD_TIMEOUT.as_millis() as f64 {
                return Ok(false);
            }
            self.storage_driver.abandon_load(
                &mut self.storage,
                &format!("no answer within {STORAGE_LOAD_TIMEOUT:?}"),
            );
        }
        let now_ms = crate::browser::now_ms();
        let mut ctx = FrameContext {
            frame: 0,
            dt: Duration::ZERO,
            time: crate::browser::frame_time(now_ms, self.started_ms),
            focused: self.page_focus.focused(now_ms),
            available_heap_bytes: None,
            input: &self.input,
            input_bindings: &mut self.input_bindings,
            rumble: &mut self.rumble,
            render_stats: RenderStats::default(),
            assets: &mut self.assets,
            renderer: &mut self.renderer,
            audio: &mut self.audio,
            storage: &mut self.storage,
            workers: &mut self.workers,
            host_effects: &mut self.host_effects,
        };
        let adapter = GameAdapter::<G>::new(&mut ctx)?;
        drop(ctx);
        // Construction effects are unsupported; startup uses GameConfig.
        self.host_effects.clear();
        self.input_collector.set_viewport(self.renderer.viewport());
        self.adapter = Some(adapter);
        Ok(true)
    }

    /// Stop the frame loop for good. Workers are terminated; there is no
    /// current message to wait for in the browser.
    fn stop(&mut self) {
        self.stopped = true;
        self.wake_lock.set(false);
        self.workers.shutdown(Duration::ZERO);
        self.off_thread_decoder.shutdown();
    }

    fn apply_context_transition(&mut self) -> anyhow::Result<()> {
        match self.gl.poll_context()? {
            ContextTransition::None => Ok(()),
            ContextTransition::Lost => {
                self.diagnostics.webgl_context_lost();
                Ok(())
            }
            ContextTransition::Restored => {
                self.diagnostics.webgl_context_restored();
                // Effects the game emits from `on_graphics_reset` are drained
                // with this tick's other effects after rendering.
                let mut effects = std::mem::take(&mut self.host_effects);
                let result = self.rebuild_after_graphics_reset(&mut effects);
                self.host_effects = effects;
                result
            }
        }
    }

    /// Shared by real context restores and diagnostic graphics resets: GPU
    /// objects are already rebuilt; refresh limits/caps and let the game react.
    fn rebuild_after_graphics_reset(
        &mut self,
        host_effects: &mut Vec<HostEffect>,
    ) -> anyhow::Result<()> {
        self.output_state
            .borrow_mut()
            .set_limits(self.gl.output_limits());
        refresh_renderer_backend_caps_for_reset(&mut self.renderer, self.gl.backend_caps())?;
        let now_ms = crate::browser::now_ms();
        let mut ctx = FrameContext {
            frame: self.frame,
            dt: Duration::ZERO,
            time: crate::browser::frame_time(now_ms, self.started_ms),
            focused: self.page_focus.focused(now_ms),
            available_heap_bytes: None,
            input: &self.input,
            input_bindings: &mut self.input_bindings,
            rumble: &mut self.rumble,
            render_stats: self.render_stats,
            assets: &mut self.assets,
            renderer: &mut self.renderer,
            audio: &mut self.audio,
            storage: &mut self.storage,
            workers: &mut self.workers,
            host_effects,
        };
        if let Some(adapter) = self.adapter.as_mut() {
            adapter.on_graphics_reset(&mut ctx)?;
        }
        drop(ctx);
        self.input_collector.set_viewport(self.renderer.viewport());
        Ok(())
    }

    fn drain_load_requests(&mut self) {
        loop {
            match self.asset_requests.try_recv() {
                Ok(request) => spawn_load(
                    request,
                    self.asset_completions.clone(),
                    self.dependency_requester.clone(),
                    self.decode_scheduler.clone(),
                    self.off_thread_decoder.clone(),
                    self.diagnostics.clone(),
                    crate::loader::LoadSettings {
                        case: self.asset_path_case,
                        user_game: Rc::clone(&self.user_game),
                    },
                ),
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => return,
            }
        }
    }

    fn prepare_output_for_frame(&mut self) -> CanvasOutputSnapshot {
        self.follow_renderer_output();
        let update = self
            .output_state
            .borrow_mut()
            .prepare_for_frame(&self.canvas);
        if let Some(transition) = update.clamp_transition {
            self.log_output_clamp_transition(transition);
        }
        // The browser may make the canvas's layer again at a new size or
        // ratio although the store kept its size (ADR 0084).
        if update.presentation_size_changed || update.dpr_changed {
            self.gl.forget_canvas_frame();
        }
        self.input_collector.set_output_snapshot(update.snapshot);
        update.snapshot
    }

    /// After `Game::frame`, which may have changed the render resolution,
    /// the viewport or the present filter: a store capped for the old ones is
    /// resized before this frame is rendered, and pointer mapping gets the new
    /// one with the new viewport. Two comparisons when nothing changed.
    fn follow_renderer_output_after_game_frame(
        &mut self,
        snapshot: CanvasOutputSnapshot,
    ) -> CanvasOutputSnapshot {
        self.follow_renderer_output();
        let resized = self
            .output_state
            .borrow_mut()
            .apply_changed_backing_store(&self.canvas);
        match resized {
            Some(snapshot) => {
                self.input_collector.set_output_snapshot(snapshot);
                snapshot
            }
            None => snapshot,
        }
    }

    /// Cap the store and set `image-rendering` for the renderer's render
    /// resolution, viewport and present filter.
    fn follow_renderer_output(&mut self) {
        // A frame made at the logical size needs no larger store: the
        // compositor scales it onto the page (`output_cap.rs`, ADR 0084).
        let cap = LogicalOutputCap::for_frame(
            self.renderer.render_resolution(),
            self.renderer.viewport(),
        );
        self.output_state.borrow_mut().set_logical_cap(cap);
        let rendering = CanvasImageRendering::for_frame(cap, self.renderer.present_filter());
        if rendering != self.canvas_image_rendering {
            match set_canvas_image_rendering(&self.canvas, rendering) {
                Ok(()) => self.canvas_image_rendering = rendering,
                Err(error) => self.diagnostics.canvas_image_rendering_failed(&error),
            }
            self.gl.forget_canvas_frame();
        }
    }

    fn log_output_clamp_transition(&self, transition: CanvasOutputClampTransition) {
        let suppressed = if transition.suppressed_transitions > 0 {
            format!(
                "; suppressed {} intermediate output clamp transitions",
                transition.suppressed_transitions
            )
        } else {
            String::new()
        };
        self.diagnostics.output_clamp_transition(format!(
            "wasm canvas backing-store clamp changed from {} to {}{}",
            clamp_reason_label(transition.previous),
            clamp_reason_label(transition.current),
            suppressed
        ));
    }

    fn apply_host_effects(&mut self) -> anyhow::Result<()> {
        let mut effects = std::mem::take(&mut self.host_effects);
        let result = crate::host_effects::drain_host_effects(&mut effects, |effect, queue| {
            match effect {
                HostEffect::SetWindowTitle(title) => {
                    if let Err(error) = set_document_title(&title) {
                        self.diagnostics.window_title_failed(&error);
                    }
                }
                HostEffect::ReportError(message) => self.diagnostics.host_report_error(&message),
                HostEffect::RequestGraphicsReset => {
                    // While the context is lost, the restore path performs the
                    // reset and calls `on_graphics_reset` instead.
                    if self.gl.reset_cached_gpu_state() {
                        self.rebuild_after_graphics_reset(queue)?;
                    }
                }
                HostEffect::SetFullscreen(fullscreen) => self.fullscreen.set_fullscreen(fullscreen),
                HostEffect::SetCursorVisible(visible) => {
                    self.fullscreen.set_cursor_visible(visible)
                }
                HostEffect::SetKeepScreenOn(on) => self.wake_lock.set(on),
                HostEffect::ImportUserContent(pick) => self.user_content.request(pick),
                // Frame stages are recorded only by native hosts.
                HostEffect::SampleFrameStages(_) => {}
                HostEffect::RequestQuit | HostEffect::RequestOutputSize { .. } => {
                    unreachable!("coordinator consumes quit and output size")
                }
            }
            Ok(())
        });
        self.host_effects = effects;
        let outcome = result?;
        if outcome.quit {
            self.stop();
        }

        if let Some((width, height)) = outcome.requested_size {
            let size = normalize_size(UVec2::new(width, height));
            if size != self.presentation_size {
                if let Err(error) = self
                    .output_state
                    .borrow_mut()
                    .request_presentation_size(&self.canvas, size)
                {
                    self.diagnostics.canvas_size_failed(&error);
                } else {
                    self.presentation_size = size;
                }
            }
        }
        Ok(())
    }
}

fn clamp_reason_label(reason: Option<CanvasOutputClampReason>) -> &'static str {
    match reason {
        None => "unclamped",
        Some(CanvasOutputClampReason::SideLimit) => "side-limit clamp",
        Some(CanvasOutputClampReason::PixelBudget) => "pixel-budget clamp",
        Some(CanvasOutputClampReason::SideLimitAndPixelBudget) => "side-limit+pixel-budget clamp",
    }
}

fn start_animation_loop<G: Game>(runtime: Rc<RefCell<WasmRuntime<G>>>) -> anyhow::Result<()> {
    let callback_cell: Rc<RefCell<Option<Closure<dyn FnMut(f64)>>>> = Rc::new(RefCell::new(None));
    let callback_cell_for_closure = Rc::clone(&callback_cell);

    *callback_cell.borrow_mut() = Some(Closure::wrap(Box::new(move |timestamp_ms: f64| {
        let should_continue = {
            let mut runtime = runtime.borrow_mut();
            match runtime.tick(timestamp_ms) {
                Ok(()) => !runtime.stopped,
                Err(error) => {
                    runtime.diagnostics.frame_failed(&error);
                    runtime.stop();
                    false
                }
            }
        };

        let scheduled = if should_continue {
            let callback_ref = callback_cell_for_closure.borrow();
            match callback_ref.as_ref().map(request_animation_frame) {
                Some(Ok(_)) => true,
                Some(Err(error)) => {
                    runtime.borrow().diagnostics.raf_failed(&error);
                    false
                }
                None => false,
            }
        } else {
            false
        };
        if !scheduled {
            // Drop the self-owned callback only after its RefCell borrow ends.
            // wasm-bindgen keeps an executing closure alive until it returns.
            release_animation_callback(&callback_cell_for_closure);
        }
    }) as Box<dyn FnMut(f64)>));

    let scheduled = {
        let callback_ref = callback_cell.borrow();
        let callback = callback_ref
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("animation callback was not installed"))?;
        request_animation_frame(callback)
    };
    if scheduled.is_err() {
        release_animation_callback(&callback_cell);
    }
    // The callback owns the cell while scheduled; every termination path breaks
    // that one cycle. No leaked raw Rc keeps a stopped runtime alive.
    scheduled.map(|_| ())
}

fn release_animation_callback<T>(cell: &RefCell<Option<T>>) {
    cell.borrow_mut().take();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terminating_animation_releases_self_owned_callback_and_runtime() {
        type Callback = Box<dyn FnMut()>;
        let runtime = Rc::new(());
        let runtime_weak = Rc::downgrade(&runtime);
        let cell: Rc<RefCell<Option<Callback>>> = Rc::new(RefCell::new(None));
        let weak = Rc::downgrade(&cell);
        let callback_cell = cell.clone();
        *cell.borrow_mut() = Some(Box::new(move || {
            let _keep_runtime_alive = &runtime;
            release_animation_callback(&callback_cell);
        }));
        drop(cell);
        let retained = weak.upgrade().expect("scheduled callback owns the loop");
        assert!(runtime_weak.upgrade().is_some());
        release_animation_callback(&retained);
        assert!(runtime_weak.upgrade().is_none());
        drop(retained);
        assert!(weak.upgrade().is_none());
    }

    #[test]
    fn internal_resolution_rejects_zero_axes() {
        assert!(validate_internal_resolution(UVec2::new(320, 240)).is_ok());
        assert!(validate_internal_resolution(UVec2::new(0, 240)).is_err());
        assert!(validate_internal_resolution(UVec2::new(320, 0)).is_err());
    }
}
