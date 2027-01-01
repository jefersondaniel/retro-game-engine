//! One running game: the engine's parts, and the order a frame visits them.
//!
//! A frame is: read the controls, let finished loads in, run the game, mix
//! sound, draw, and queue the frame for the screen, which waits when the game
//! is ahead of it. The order is the other hosts' (`engine-sunxi`'s session is
//! the closest), so a game behaves the same here.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use anyhow::Result;
use engine_core::host::load_workers::{HostSources, LoadWorkerPool};
use engine_core::host::rumble::take_requests;
use engine_core::host::sources::DirectorySource;
use engine_core::host::{
    finish_storage_blocking, load_storage_blocking, thread_workers, GameAdapter, HostAdapter,
    RuntimeBuilder, StorageDriver, MAX_FRAME_DT,
};
use engine_core::{
    log, Assets, Audio, FileStorage, FrameContext, FramePacing, FrameTime, Game, GameConfig,
    HostEffect, InputBindings, InputResolver, RenderStats, Renderer, RendererConfig, Rumble,
    SampledInputs, Storage, ViewportConfig, Workers,
};

use crate::audio::{mix_format, Output};
use crate::gxm::GxmRenderer;
use crate::input::Controls;
use crate::sys;

const STORAGE_LOAD_TIMEOUT: Duration = Duration::from_secs(10);
const STORAGE_FLUSH_TIMEOUT: Duration = Duration::from_secs(5);
const WORKER_SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(5);

/// The game's saved data. Dropping it makes a bounded attempt to finish
/// pending writes, including on startup failure or panic unwinding.
struct SavedData {
    storage: Storage,
    driver: StorageDriver,
}

impl Drop for SavedData {
    fn drop(&mut self) {
        if !finish_storage_blocking(&mut self.driver, &mut self.storage, STORAGE_FLUSH_TIMEOUT) {
            log::error!(
                "saved game data may be incomplete: {:?}",
                self.storage.status()
            );
        }
    }
}

pub(crate) struct Session<G: Game> {
    // First: written before anything else is taken down.
    saved: SavedData,
    adapter: GameAdapter<G>,
    // Before the pool: dropping Assets releases workers waiting on
    // owner-thread dependency reservations, so the pool can join them.
    assets: Assets,
    _loader: LoadWorkerPool,
    renderer: Renderer,
    audio: Audio,
    workers: Workers,
    output: Output,
    controls: Controls,
    /// Turns the sampled buttons into the game's named actions.
    resolver: InputResolver,
    input_bindings: InputBindings,
    input: SampledInputs,
    rumble: Rumble,
    effects: Vec<HostEffect>,
    gxm: GxmRenderer,
    frame: u64,
    origin: Instant,
    dt: Duration,
    /// When the last frame was handed to the screen.
    last_shown: Option<Instant>,
    render_stats: RenderStats,
    available_heap_bytes: Option<u64>,
    keep_screen_on: bool,
    quit: bool,
}

fn frame_time(elapsed: Duration) -> FrameTime {
    FrameTime::new_for_host(
        elapsed,
        SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap_or_default(),
        FramePacing::Variable,
    )
}

/// The game's view of the session for one call. A macro, not a method: it
/// borrows most of the session's fields while the adapter is borrowed too.
macro_rules! frame_context {
    ($session:ident, $dt:expr) => {
        &mut FrameContext {
            frame: $session.frame,
            dt: $dt,
            time: frame_time($session.origin.elapsed()),
            focused: true,
            available_heap_bytes: $session.available_heap_bytes,
            input: &$session.input,
            input_bindings: &mut $session.input_bindings,
            rumble: &mut $session.rumble,
            render_stats: $session.render_stats,
            assets: &mut $session.assets,
            renderer: &mut $session.renderer,
            audio: &mut $session.audio,
            storage: &mut $session.saved.storage,
            workers: &mut $session.workers,
            host_effects: &mut $session.effects,
        }
    };
}

impl<G: Game> Session<G> {
    /// Start the game. `root` holds its assets; saved data goes in
    /// `save_root`.
    pub(crate) fn new(config: GameConfig, root: PathBuf, save_root: PathBuf) -> Result<Self> {
        let input_config = config.input.validate()?;
        let mix_format = mix_format(config.audio);
        let (audio_backend, mixer) = engine_audio::SoftwareAudioBackend::split(mix_format)?;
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
            backend_caps: GxmRenderer::backend_caps(),
            ..Default::default()
        })?;
        renderer.set_render_resolution(config.render_resolution);
        renderer.set_present_filter(config.present_filter);
        renderer.set_texture_budget(config.texture_budget);
        let mut audio = builder.take_audio_with_backend(mix_format, Box::new(audio_backend))?;
        let output = Output::start(mixer, mix_format);
        let backend = G::storage().unwrap_or_else(|| Box::new(FileStorage::new(save_root)));
        let (mut driver, mut storage) = StorageDriver::start(config.storage_id, backend)?;
        load_storage_blocking(&mut driver, &mut storage, STORAGE_LOAD_TIMEOUT)?;
        let mut saved = SavedData { storage, driver };
        let gxm = GxmRenderer::new()?;
        let origin = Instant::now();
        // Read once before the game is built, so its constructor sees this
        // host's capabilities (no keyboard) and its controller.
        let mut controls = Controls::new(&input_config);
        let mut resolver = InputResolver::new(&input_config);
        let mut input = SampledInputs::empty_for_host_config(&input_config);
        let mut input_bindings = InputBindings::for_host_config(&input_config);
        controls.sample(
            Duration::ZERO,
            renderer.viewport(),
            &input_bindings,
            &mut input,
        );
        resolver.resolve(&mut input);
        let mut rumble = Rumble::default();
        let mut effects = Vec::new();
        let mut workers = thread_workers::<G>()?;
        // Last, so that what the engine took is not counted.
        let available_heap_bytes = Some(sys::available_heap_bytes());
        let adapter = GameAdapter::<G>::new(&mut FrameContext {
            frame: 0,
            dt: Duration::ZERO,
            time: frame_time(Duration::ZERO),
            focused: true,
            available_heap_bytes,
            input: &input,
            input_bindings: &mut input_bindings,
            rumble: &mut rumble,
            render_stats: RenderStats::default(),
            assets: &mut assets,
            renderer: &mut renderer,
            audio: &mut audio,
            storage: &mut saved.storage,
            workers: &mut workers,
            host_effects: &mut effects,
        });
        // Start load threads only after construction succeeds, as the other
        // hosts do: a failure must not join a loader waiting on Assets.
        let case = config.asset_path_case;
        let started_loads = adapter.and_then(|adapter| {
            let loader = LoadWorkerPool::start(
                "engine-vita",
                channels.requests,
                channels.completions,
                deps,
                HostSources {
                    // The system maps no files, so mapped loads read them.
                    content: Arc::new(DirectorySource::new(root, case)),
                    user: None,
                    app: None,
                },
            )?;
            Ok((adapter, loader))
        });
        let (adapter, loader) = match started_loads {
            Ok(started) => started,
            Err(error) => {
                workers.shutdown(WORKER_SHUTDOWN_TIMEOUT);
                return Err(error);
            }
        };
        Ok(Self {
            saved,
            adapter,
            assets,
            _loader: loader,
            renderer,
            audio,
            workers,
            output,
            controls,
            resolver,
            input_bindings,
            input,
            rumble,
            effects,
            gxm,
            frame: 0,
            origin,
            dt: Duration::ZERO,
            last_shown: None,
            render_stats: RenderStats::default(),
            available_heap_bytes,
            keep_screen_on: false,
            quit: false,
        })
    }

    /// Whether the game asked to stop.
    pub(crate) fn wants_quit(&self) -> bool {
        self.quit
    }

    /// Run one frame and show it.
    pub(crate) fn tick(&mut self) -> Result<()> {
        self.controls.sample(
            self.origin.elapsed(),
            self.renderer.viewport(),
            &self.input_bindings,
            &mut self.input,
        );
        self.resolver.resolve(&mut self.input);
        self.gxm.report_drawn(&mut self.renderer);
        self.assets.prepare()?;
        self.assets.prepare_renderer(&mut self.renderer)?;
        self.assets.prepare_audio(&mut self.audio)?;
        self.renderer.prepare()?;
        self.audio.prepare()?;
        self.workers.pump();
        self.adapter.frame(frame_context!(self, self.dt))?;
        // The console has no motors: take the requests so they don't pile up.
        take_requests(&mut self.rumble).for_each(drop);
        self.saved.driver.pump(&mut self.saved.storage, self.dt);
        self.output.pump(&mut self.audio, self.dt);

        self.render_stats = self.gxm.render(&mut self.renderer)?;
        let shown = Instant::now();
        // The first frame's is zero, as on every host (ADR 0037).
        self.dt = self
            .last_shown
            .map_or(Duration::ZERO, |last| shown - last)
            .min(MAX_FRAME_DT);
        self.last_shown = Some(shown);

        let mut reset = false;
        for effect in self.effects.drain(..) {
            match effect {
                HostEffect::RequestQuit => self.quit = true,
                HostEffect::ReportError(message) => log::error!("game error: {message}"),
                HostEffect::RequestGraphicsReset => reset = true,
                HostEffect::SetKeepScreenOn(on) => self.keep_screen_on = on,
                // One screen of one size, no window and no cursor.
                HostEffect::RequestOutputSize { .. }
                | HostEffect::SetWindowTitle(_)
                | HostEffect::SetFullscreen(_)
                | HostEffect::SetCursorVisible(_)
                | HostEffect::ImportUserContent(_)
                | HostEffect::SampleFrameStages(_) => {}
            }
        }
        if self.keep_screen_on {
            const DEFAULT: u32 = 0;
            // SAFETY: takes a number only.
            unsafe { sys::sceKernelPowerTick(DEFAULT) };
        }
        if reset {
            // The GPU never loses its memory here, so there is nothing to
            // rebuild; the game still gets the callback it asked for.
            self.adapter
                .on_graphics_reset(frame_context!(self, Duration::ZERO))?;
        }
        self.frame = self.frame.saturating_add(1);
        Ok(())
    }
}

impl<G: Game> Drop for Session<G> {
    fn drop(&mut self) {
        if !self.workers.shutdown(WORKER_SHUTDOWN_TIMEOUT) {
            log::warn!("a worker was still busy after {WORKER_SHUTDOWN_TIMEOUT:?}");
        }
    }
}
