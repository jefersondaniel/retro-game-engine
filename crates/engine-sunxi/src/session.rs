//! One running game: the engine's parts, and the order a frame visits them.
//!
//! A frame is: read the pads, let finished loads in, run the game, draw, show
//! the frame and wait for its vsync. Everything happens on the one thread that
//! calls `tick`, apart from the engine's own load, audio decode and mixing
//! threads and the renderer's helper. The order follows the other hosts
//! (`engine-libretro`'s session is the closest), so a game behaves the same
//! here.
//!
//! Time comes from the display: `dt` is the time between the vsyncs that
//! showed the last two frames, so a frame that took two refreshes reports
//! twice the time and motion stays even. The first frame's `dt` is zero, as
//! on every host (ADR 0037).
//!
//! Where a frame is drawn depends on whether the game keeps its picture.
//! Ordinarily each frame starts from the clear colour and is drawn straight
//! into one of the display's buffers, which are fast to write and very slow
//! to read. A game that draws over its last frame (`ClearMode::Never`) or
//! asks for it to be kept (`FrameImage::Kept`) is drawn into ordinary memory
//! instead (`KeptImage`), and that is copied to the display. A frame the game
//! asks to repeat is not drawn in either case: the screen already shows it.

use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime};

use anyhow::Result;
use engine_core::host::load_workers::{HostSources, LoadWorkerPool};
use engine_core::host::{
    finish_storage_blocking, load_storage_blocking, thread_workers, GameAdapter, HostAdapter,
    RuntimeBuilder, StorageDriver, MAX_FRAME_DT,
};
use engine_core::{
    log, Assets, Audio, ClearMode, FileStorage, FrameContext, FrameImage, FramePacing, FrameTime,
    Game, GameConfig, HostEffect, InputBindings, InputResolver, RenderStats, Renderer,
    RendererConfig, Rumble, SampledInputs, Storage, ViewportConfig, Workers,
};
use engine_soft::{FrameBuffer, FrameReport, LastFrame, SoftRenderer};

use crate::audio::{Output, Pcm};
use crate::display::{monotonic_now, Display};
use crate::input::Pads;
use crate::stats::Stats;

const STORAGE_LOAD_TIMEOUT: Duration = Duration::from_secs(10);
const STORAGE_FLUSH_TIMEOUT: Duration = Duration::from_secs(5);
const WORKER_SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(5);

/// The logical frame in ordinary memory, for retained or rotated frames.
struct KeptImage {
    pixels: Vec<u8>,
    /// It holds the last frame drawn; false until one has been.
    holds: bool,
}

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
    image: Option<KeptImage>,
    /// The screen shows a frame of the current size.
    shown: bool,
    frame: u64,
    /// The monotonic clock's time when the session started: the origin of
    /// `ctx.time.elapsed()` and of input times.
    origin: Duration,
    dt: Duration,
    /// When the last frame reached the screen, on the monotonic clock.
    last_vsync: Option<Duration>,
    render_stats: RenderStats,
    stats: Option<Stats>,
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
            time: frame_time(monotonic_now().saturating_sub($session.origin)),
            focused: true,
            available_heap_bytes: None,
            input: &$session.input,
            input_bindings: &mut $session.input_bindings,
            rumble: &mut $session.rumble,
            render_stats: $session.render_stats,
            assets: &mut $session.assets,
            renderer: &mut $session.renderer,
            audio: &mut $session.audio,
            storage: &mut $session.storage,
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
        let soft = SoftRenderer::new();
        // The device first: the mix runs at the rate it plays.
        let (pcm, mix_format) = Pcm::open_for(config.audio);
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
            backend_caps: soft.backend_caps(),
            ..Default::default()
        })?;
        // The frame is drawn at the logical size and the display engine
        // scales it, so neither of these changes the picture here. They are
        // set so that a game reading them back gets what it configured.
        renderer.set_render_resolution(config.render_resolution);
        renderer.set_present_filter(config.present_filter);
        renderer.set_texture_budget(config.texture_budget);
        let mut audio = builder.take_audio_with_backend(mix_format, Box::new(audio_backend))?;
        let output = Output::start(pcm, mixer, mix_format);
        let backend = G::storage().unwrap_or_else(|| Box::new(FileStorage::new(save_root)));
        let (mut storage_driver, mut storage) = StorageDriver::start(config.storage_id, backend)?;
        load_storage_blocking(&mut storage_driver, &mut storage, STORAGE_LOAD_TIMEOUT)?;
        let origin = monotonic_now();
        // The pads are read once before the game is built, so its
        // constructor sees this host's capabilities (no keyboard) and the
        // controllers that are connected.
        let mut pads = Pads::new(&input_config, origin);
        let mut resolver = InputResolver::new(&input_config);
        let mut input = SampledInputs::empty_for_host_config(&input_config);
        let mut input_bindings = InputBindings::for_host_config(&input_config);
        pads.sample(Duration::ZERO, true, &input_bindings, &mut input);
        // The built-in controls identify the SJGAM panel family. Open
        // the display before the game workers start.
        let display = Display::open(renderer.viewport().size, pads.has_sjgam_controls())?;
        resolver.resolve(&mut input);
        let mut rumble = Rumble::default();
        let mut effects = Vec::new();
        let mut workers = thread_workers::<G>()?;
        let adapter = GameAdapter::<G>::new(&mut FrameContext {
            frame: 0,
            dt: Duration::ZERO,
            time: frame_time(Duration::ZERO),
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
                    // Mapped loads map (ADR 0098).
                    content: std::sync::Arc::new(engine_files::directory_source(root, case)),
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
        // What the constructor asked of the host (to quit, to report an
        // error) stays queued and is acted on with the first frame's.
        let stats = Stats::from_environment();
        let mut soft = soft;
        soft.measure_phases(stats.is_some());
        // Both cores draw unless told otherwise: on the H133 two threads
        // take 0.54 to 0.68 of one thread's time.
        let threads = std::env::var("ENGINE_SUNXI_THREADS")
            .ok()
            .and_then(|value| value.parse().ok())
            .unwrap_or(2);
        log::info!("drawing with {} thread(s)", soft.set_threads(threads));
        Ok(Self {
            adapter,
            assets,
            _loader: loader,
            renderer,
            audio,
            storage,
            storage_driver,
            workers,
            output,
            pads,
            resolver,
            input_bindings,
            input,
            rumble,
            effects,
            soft,
            display,
            image: None,
            shown: false,
            frame: 0,
            origin,
            dt: Duration::ZERO,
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
        // The stages are only timed when the timings are printed.
        let timed = self.stats.is_some();
        let stamp = || timed.then(Instant::now);
        let frame_start = stamp();
        let clock = monotonic_now().saturating_sub(self.origin);
        let devices_changed = self.display.take_input_change();
        self.pads.sample(
            clock,
            devices_changed,
            &self.input_bindings,
            &mut self.input,
        );
        // Without this the pads are read but no action ever fires.
        self.resolver.resolve(&mut self.input);
        self.quit |= self.pads.wants_quit();
        self.assets.prepare()?;
        self.assets.prepare_renderer(&mut self.renderer)?;
        self.assets.prepare_audio(&mut self.audio)?;
        self.renderer.prepare()?;
        self.audio.prepare()?;
        self.workers.pump();
        self.adapter.frame(frame_context!(self, self.dt))?;
        self.pads.drop_rumble(&mut self.rumble);
        self.storage_driver.pump(&mut self.storage, self.dt);
        let game_done = stamp();

        self.output.pump(&mut self.audio, self.dt);
        let audio_done = stamp();

        let report = self.draw()?;
        self.render_stats = report.stats;
        let draw_done = stamp();

        // Where the frame goes on the screen is the game's projection, and
        // the screen around it takes the clear colour, as the other hosts'
        // bars do.
        let viewport = self.renderer.viewport();
        let window = viewport
            .fit_to_physical_output(self.display.screen())
            .content_rect_physical();
        let clear = self.renderer.clear_color();
        let byte = |value: f32| (value.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        let bars = [byte(clear.r), byte(clear.g), byte(clear.b)];
        let vsync = if report.drew {
            self.shown = true;
            self.display.present(window, bars)?
        } else {
            // A repeated frame: the screen already shows its pixels, and
            // only where they go may have changed.
            self.display.hold(window, bars)?
        };
        let shown = stamp();
        // Whole frames of time, from the display's own clock.
        self.dt = match (vsync, self.last_vsync) {
            (Some(now), Some(last)) => now.saturating_sub(last),
            _ => monotonic_now()
                .saturating_sub(self.origin)
                .saturating_sub(clock),
        }
        .min(MAX_FRAME_DT);
        self.last_vsync = vsync;

        let mut reset = false;
        for effect in self.effects.drain(..) {
            match effect {
                HostEffect::RequestQuit => self.quit = true,
                HostEffect::ReportError(message) => log::error!("game error: {message}"),
                HostEffect::RequestGraphicsReset => reset = true,
                // One screen, no window, no cursor, and nothing dims it.
                HostEffect::RequestOutputSize { .. }
                | HostEffect::SetWindowTitle(_)
                | HostEffect::SetFullscreen(_)
                | HostEffect::SetCursorVisible(_)
                | HostEffect::SetKeepScreenOn(_)
                | HostEffect::ImportUserContent(_)
                | HostEffect::SampleFrameStages(_) => {}
            }
        }
        if reset {
            // Nothing is held outside the engine's own memory, so there is
            // nothing to rebuild; the game still gets the callback it asked
            // for, as on the other hosts.
            self.adapter
                .on_graphics_reset(frame_context!(self, Duration::ZERO))?;
        }
        if let (Some(stats), Some(start), Some(game), Some(audio), Some(draw), Some(shown)) = (
            &mut self.stats,
            frame_start,
            game_done,
            audio_done,
            draw_done,
            shown,
        ) {
            stats.frame(
                [game - start, audio - game, draw - audio, shown - draw],
                self.dt,
                &report,
                self.output.underruns(),
            );
        }
        self.frame = self.frame.saturating_add(1);
        Ok(())
    }

    /// Draw the scene into the display's back buffer, unless the game asked
    /// for the last frame again (`FrameReport::drew` is then false).
    fn draw(&mut self) -> Result<FrameReport> {
        let size = self.renderer.viewport().size;
        if size != self.display.size() {
            // The game changed its logical size: new buffers of that size.
            self.display.resize(size)?;
            log::info!("drawing {} by {} pixels", size.x, size.y);
            self.image = None;
            self.shown = false;
        }
        let stride = size.x as usize * 4;
        let keeps_its_picture = self.renderer.clear_mode() == ClearMode::Never
            || self.renderer.frame_image() == FrameImage::Kept;
        if !keeps_its_picture && !self.display.rotated_panel() {
            self.image = None;
            // The screen shows the last frame; this buffer holds an older
            // one, and each buffer is known by name, so the renderer can
            // leave alone the bands that would come out the same.
            let last = if self.shown {
                LastFrame::Shown
            } else {
                LastFrame::Gone
            };
            let key = self.display.back_key();
            let mut frame =
                FrameBuffer::new(self.display.back_buffer(), size.x, size.y, stride)?.kept_as(key);
            return self.soft.render(&mut self.renderer, &mut frame, last);
        }
        let image = self.image.get_or_insert_with(|| KeptImage {
            pixels: vec![0; stride * size.y as usize],
            holds: false,
        });
        let last = if image.holds {
            LastFrame::InFrame
        } else {
            LastFrame::Gone
        };
        let mut frame = FrameBuffer::new(&mut image.pixels, size.x, size.y, stride)?;
        let report = self.soft.render(&mut self.renderer, &mut frame, last)?;
        image.holds = true;
        if report.drew {
            self.display.write_frame(&image.pixels);
        }
        Ok(report)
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
