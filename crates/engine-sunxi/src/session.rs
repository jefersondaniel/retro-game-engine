//! One running game: the engine's parts, and the order a frame visits them.
//!
//! A frame is: read the pads, let finished loads in, run the game, mix sound,
//! draw, show the frame and wait for its vsync. Everything happens on the one
//! thread that calls `tick`, apart from the engine's own load and audio decode
//! threads. The order follows the other hosts (`engine-libretro`'s session is
//! the closest), so a game behaves the same here.
//!
//! Time comes from the display: `dt` is the time between the vsyncs that
//! showed the last two frames, so a frame that took two refreshes reports
//! twice the time and motion stays even (ADR 0037).

use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime};

use anyhow::Result;
use engine_core::host::load_workers::{HostSources, LoadWorkerPool};
use engine_core::host::sources::DirectorySource;
use engine_core::host::{
    finish_storage_blocking, load_storage_blocking, thread_workers, GameAdapter, HostAdapter,
    RuntimeBuilder, StorageDriver, MAX_FRAME_DT,
};
use engine_core::{
    Assets, Audio, FileStorage, FrameContext, FramePacing, FrameTime, Game, GameConfig, HostEffect,
    InputBindings, InputResolver, RenderStats, Renderer, RendererConfig, Rumble, SampledInputs,
    Storage, ViewportConfig, Workers,
};
use engine_soft::{FrameBuffer, FrameReport, SoftRenderer};

use crate::audio::Output;
use crate::display::Display;
use crate::input::Pads;
use crate::stats::Stats;

const STORAGE_LOAD_TIMEOUT: Duration = Duration::from_secs(10);
const STORAGE_FLUSH_TIMEOUT: Duration = Duration::from_secs(5);
const WORKER_SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(5);
/// What a frame lasts until the display has shown two.
const FIRST_FRAME_DT: Duration = Duration::from_nanos(16_666_667);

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
    output: Output,
    pads: Pads,
    /// Turns the sampled buttons into the game's named actions.
    resolver: InputResolver,
    input_bindings: InputBindings,
    input: SampledInputs,
    rumble: Rumble,
    effects: Vec<HostEffect>,
    soft: SoftRenderer,
    display: Display,
    frame: u64,
    /// Origin of `ctx.time.elapsed()` and of input times.
    started: Instant,
    dt: Duration,
    /// When the last frame reached the screen, on the monotonic clock.
    last_vsync: Option<Duration>,
    render_stats: RenderStats,
    stats: Option<Stats>,
    quit: bool,
}

fn frame_time(started: Instant) -> FrameTime {
    FrameTime::new_for_host(
        started.elapsed(),
        SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap_or_default(),
        FramePacing::Variable,
    )
}

impl<G: Game> Session<G> {
    /// Start the game. `root` holds its assets; saved data goes in
    /// `save_root`.
    pub(crate) fn new(config: GameConfig, root: PathBuf, save_root: PathBuf) -> Result<Self> {
        let input_config = config.input.validate()?;
        let soft = SoftRenderer::new();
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
            backend_caps: soft.backend_caps(),
            ..Default::default()
        })?;
        // The frame is drawn at the logical size and the display engine
        // scales it, so there is no separate render resolution or present
        // filter to apply.
        renderer.set_texture_budget(config.texture_budget);
        let mut audio = builder.take_audio_with_backend(
            config.audio,
            Box::new(engine_audio::SoftwareAudioBackend::new(config.audio)?),
        )?;
        let backend = G::storage().unwrap_or_else(|| Box::new(FileStorage::new(save_root)));
        let (mut storage_driver, mut storage) = StorageDriver::start(config.storage_id, backend)?;
        load_storage_blocking(&mut storage_driver, &mut storage, STORAGE_LOAD_TIMEOUT)?;
        let input = SampledInputs::empty_for_host_config(&input_config);
        let mut input_bindings = InputBindings::for_host_config(&input_config);
        let mut rumble = Rumble::default();
        let mut effects = Vec::new();
        let mut workers = thread_workers::<G>()?;
        let display = Display::open(renderer.viewport().size)?;
        let started = Instant::now();
        let adapter = GameAdapter::<G>::new(&mut FrameContext {
            frame: 0,
            dt: Duration::ZERO,
            time: frame_time(started),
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
            host_effects: &mut effects,
        });
        // Start load threads only after construction succeeds, as the other
        // hosts do: a failure must not join a loader waiting on Assets.
        let case = config.asset_path_case;
        let started_loads = adapter.and_then(|adapter| {
            let loader = LoadWorkerPool::start(
                "engine-sunxi",
                channels.requests,
                channels.completions,
                deps,
                HostSources {
                    content: std::sync::Arc::new(DirectorySource::new(root, case)),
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
        // Construction effects are unsupported; startup uses GameConfig.
        effects.clear();
        let stats = Stats::from_environment();
        let mut soft = soft;
        soft.measure_phases(stats.is_some());
        // Both cores draw unless told otherwise: on the H133 two threads
        // take 0.54 to 0.68 of one thread's time.
        let threads = std::env::var("ENGINE_SUNXI_THREADS")
            .ok()
            .and_then(|value| value.parse().ok())
            .unwrap_or(2);
        if soft.set_threads(threads) > 1 {
            eprintln!("drawing with two threads");
        }
        Ok(Self {
            adapter,
            assets,
            _loader: loader,
            renderer,
            audio,
            storage,
            storage_driver,
            workers,
            output: Output::open(config.audio),
            pads: Pads::new(&input_config),
            resolver: InputResolver::new(&input_config),
            input_bindings,
            input,
            rumble,
            effects,
            soft,
            display,
            frame: 0,
            started,
            dt: FIRST_FRAME_DT,
            last_vsync: None,
            render_stats: RenderStats::default(),
            stats,
            quit: false,
        })
    }

    /// Whether the game asked to stop, or a player held Select and Start.
    pub(crate) fn wants_quit(&self) -> bool {
        self.quit
    }

    /// Run one frame and show it.
    pub(crate) fn tick(&mut self) -> Result<()> {
        let frame_start = Instant::now();
        let clock = self.started.elapsed();
        self.pads
            .sample(clock, &self.input_bindings, &mut self.input);
        // Without this the pads are read but no action ever fires.
        self.resolver.resolve(&mut self.input);
        self.quit |= self.pads.wants_quit();
        self.assets.prepare()?;
        self.assets.prepare_renderer(&mut self.renderer)?;
        self.assets.prepare_audio(&mut self.audio)?;
        self.renderer.prepare()?;
        self.audio.prepare()?;
        self.workers.pump();
        self.adapter.frame(&mut FrameContext {
            frame: self.frame,
            dt: self.dt,
            time: frame_time(self.started),
            focused: true,
            input: &self.input,
            input_bindings: &mut self.input_bindings,
            rumble: &mut self.rumble,
            render_stats: self.render_stats,
            assets: &mut self.assets,
            renderer: &mut self.renderer,
            audio: &mut self.audio,
            storage: &mut self.storage,
            workers: &mut self.workers,
            host_effects: &mut self.effects,
        })?;
        self.pads.drop_rumble(&mut self.rumble);
        self.storage_driver.pump(&mut self.storage, self.dt);
        let game_done = Instant::now();

        self.output.pump(&mut self.audio, self.dt.as_secs_f32());
        let audio_done = Instant::now();

        let report = self.draw()?;
        self.render_stats = report.stats;
        let draw_done = Instant::now();

        let vsync = self.display.present()?;
        let shown = Instant::now();
        // Whole frames of time, from the display's own clock.
        self.dt = match (vsync, self.last_vsync) {
            (Some(now), Some(last)) => now.saturating_sub(last).min(MAX_FRAME_DT),
            _ => frame_start.elapsed().min(MAX_FRAME_DT),
        };
        self.last_vsync = vsync;

        for effect in self.effects.drain(..) {
            match effect {
                HostEffect::RequestQuit => self.quit = true,
                HostEffect::ReportError(message) => eprintln!("game error: {message}"),
                // One screen, no window, no cursor, and nothing dims it.
                HostEffect::RequestOutputSize { .. }
                | HostEffect::SetWindowTitle(_)
                | HostEffect::SetFullscreen(_)
                | HostEffect::SetCursorVisible(_)
                | HostEffect::SetKeepScreenOn(_)
                | HostEffect::ImportUserContent(_)
                | HostEffect::RequestGraphicsReset
                | HostEffect::SampleFrameStages(_) => {}
            }
        }
        if let Some(stats) = &mut self.stats {
            stats.frame(
                [
                    game_done - frame_start,
                    audio_done - game_done,
                    draw_done - audio_done,
                    shown - draw_done,
                ],
                self.dt,
                &report,
                self.output.underruns(),
            );
        }
        self.frame = self.frame.saturating_add(1);
        Ok(())
    }

    /// Draw the scene into the display's back buffer.
    fn draw(&mut self) -> Result<FrameReport> {
        let size = self.renderer.viewport().size;
        if size != self.display.size() {
            // The game changed its logical size: new buffers of that size.
            self.display = Display::open(size)?;
        }
        let stride = size.x as usize * 4;
        // Each of the two buffers holds what was last drawn into it, so the
        // renderer can skip the bands that would come out the same.
        let key = self.display.back_key();
        let mut frame =
            FrameBuffer::new(self.display.back_buffer(), size.x, size.y, stride)?.kept_as(key);
        // The back buffer holds the frame before last and is slow to read,
        // so it never counts as holding the last frame: every frame is drawn
        // whole. `ClearMode::Never` therefore clears here; see the crate docs.
        self.soft.render(&mut self.renderer, &mut frame, false)
    }
}

impl<G: Game> Drop for Session<G> {
    fn drop(&mut self) {
        if !self.workers.shutdown(WORKER_SHUTDOWN_TIMEOUT) {
            eprintln!("a worker was still busy after {WORKER_SHUTDOWN_TIMEOUT:?}");
        }
        if !finish_storage_blocking(
            &mut self.storage_driver,
            &mut self.storage,
            STORAGE_FLUSH_TIMEOUT,
        ) {
            eprintln!(
                "saved game data may be incomplete: {:?}",
                self.storage.status()
            );
        }
    }
}
