//! ABI metadata proxy and thread-affine engine session ownership.
//!
//! libretro-core's global proxy requires Send. Engine state lives in TLS and is
//! never moved across threads; a session token prevents stale proxy reuse.
//!
//! This is also where a load chooses what the core draws with (ADR 0095):
//! the core option "Renderer" (`RendererChoice`) and, left on `auto`, what the
//! frontend offers. With OpenGL the session starts when the frontend's
//! context arrives (`hw_context_reset`); on the CPU it starts in `load_game`,
//! as there is nothing to wait for. The choice lasts until the content is
//! unloaded.
//!
//! A load also reads the core option "Output size" (`OutputSizeChoice`),
//! and the core keeps what it announced to the frontend (`Output`) across
//! sessions: a soft reset starts the game again, but the frontend still
//! holds the frames it allocated for (ADR 0100). "Output quality"
//! (`OutputQuality`, ADR 0101) is read at load too, and again whenever the
//! frontend says an option changed, as it changes nothing the frontend
//! holds.
use std::io::Write as _;

use crate::{
    output_plan::Output,
    output_quality::OutputQuality,
    output_size::OutputSizeChoice,
    runtime::{create_graphics, graphics_from_context, Graphics, Session, MAX_GEOMETRY},
};
use engine_core::{Game, GameConfig};
use libretro::{
    ControllerDevice, Core, CoreOptionDefinition, CoreOptionValue, CoreOptions, Environment,
    GameInfo, HwRenderConfig, InputPort, Runtime, SystemAvInfo, SystemAvInfoResponse, SystemInfo,
};
use std::{
    any::Any,
    cell::RefCell,
    marker::PhantomData,
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
    thread::{self, ThreadId},
};
/// The graphics contexts the core asks for, in order; the frontend's
/// preferred type is tried first, then these until one is accepted.
///
/// Desktop OpenGL comes first: it is what desktop frontends' `gl` drivers
/// offer. OpenGL ES 2 comes before OpenGL ES 3 because accepting a request
/// does not mean the frontend can create it: RetroArch for Android accepts an
/// ES 3 request, asks EGL for an ES 3 configuration only when it opens its
/// video driver, and on a GPU with ES 2.0 alone it exits there, past the point
/// where the core could ask again. libretro gives a core no way to learn
/// beforehand which version the frontend can create.
///
/// What the order costs: the renderer draws with ES 2 features and picks its
/// optional ones (vertex arrays, sync fences, sampler objects) from the
/// version of the context it is handed. EGL lets a driver answer an ES 2
/// request with a later version, and the drivers measured do (Mali-T720 and
/// Adreno 308 hand back the same ES 3 context for either request), but it
/// does not require it: on a driver that hands back exactly ES 2.0, the
/// renderer runs without sync fences and sampler objects where an ES 3
/// request would have given them.
///
/// ES 3 comes before ES 2.0 by version: a frontend that refuses plain ES 2
/// is not the case above, so it is asked for the better context first.
fn context_requests() -> [HwRenderConfig; 4] {
    [
        HwRenderConfig::opengl().with_bottom_left_origin(true),
        HwRenderConfig::opengles2().with_bottom_left_origin(true),
        HwRenderConfig::opengles3().with_bottom_left_origin(true),
        HwRenderConfig::opengles_version(2, 0).with_bottom_left_origin(true),
    ]
}

/// The core option that chooses the renderer. Frontends keep options by
/// core, so the key needs no game's name in it.
const RENDERER_OPTION: &str = "rge_renderer";

/// What the person running the core asked it to draw with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RendererChoice {
    /// OpenGL if the frontend gives a context, the CPU renderer if not.
    Auto,
    /// OpenGL, or the load fails.
    OpenGl,
    /// The CPU renderer; the frontend is asked for no context.
    Software,
}

impl RendererChoice {
    /// The option's value. A frontend without core options, or one holding
    /// a value from another version of the core, gets `Auto`.
    fn read(environment: &mut Environment<'_>) -> Self {
        match environment.get_variable(RENDERER_OPTION).as_deref() {
            Some("opengl") => Self::OpenGl,
            Some("software") => Self::Software,
            _ => Self::Auto,
        }
    }

    fn option() -> CoreOptionDefinition {
        CoreOptionDefinition::new(RENDERER_OPTION, "Renderer", "auto")
            .with_info(
                "What draws the game. Auto uses OpenGL when the video driver offers it and \
                 the CPU otherwise. The CPU renderer needs no graphics driver; it samples \
                 textures without filtering. Applies when content is next loaded.",
            )
            .with_values([
                CoreOptionValue::new("auto").with_label("Auto"),
                CoreOptionValue::new("opengl").with_label("OpenGL"),
                CoreOptionValue::new("software").with_label("CPU"),
            ])
    }
}

/// Every core option, in the order frontends list them.
fn core_options() -> CoreOptions {
    CoreOptions::new([
        RendererChoice::option(),
        OutputSizeChoice::option(),
        OutputQuality::option(),
    ])
}

/// What a loaded core draws with, decided once a load.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Backend {
    OpenGl,
    Software,
}

thread_local! {static SESSION:RefCell<Option<(u64,Box<dyn Any>)>>=const{RefCell::new(None)};}
static NEXT_SESSION: AtomicU64 = AtomicU64::new(1);

/// Long, because these threads look for their end many times a second.
const THREAD_END_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(30);

/// When this is dropped, also by a panic, no thread of the engine's own runs core
/// code any more.
struct EndThreads;

impl Drop for EndThreads {
    fn drop(&mut self) {
        engine_core::host::threads::end_all(THREAD_END_TIMEOUT, || {
            // Not `eprintln!`, which panics when nobody reads it.
            let _ = writeln!(
                std::io::stderr(),
                "libretro: a thread of the engine still runs after {THREAD_END_TIMEOUT:?}; waiting, because unloading the core now would crash the frontend"
            );
        });
    }
}

/// The right to reach a proxy's session: whether the caller is on the
/// owner thread, and the proxy's token. Copied out of the proxy, so a
/// callback can lend the session other fields of the proxy at once.
#[derive(Clone, Copy)]
struct SessionAccess {
    on_owner: bool,
    token: u64,
}

impl SessionAccess {
    fn with<G: Game, T>(
        self,
        f: impl FnOnce(&mut Session<G>) -> anyhow::Result<T>,
    ) -> anyhow::Result<T> {
        anyhow::ensure!(
            self.on_owner,
            "libretro callback moved off the engine owner thread"
        );
        SESSION.with(|slot| {
            let mut slot = slot
                .try_borrow_mut()
                .map_err(|_| anyhow::anyhow!("reentrant engine callback"))?;
            let (token, state) = slot
                .as_mut()
                .ok_or_else(|| anyhow::anyhow!("game session is not initialized"))?;
            anyhow::ensure!(*token == self.token, "stale libretro session");
            f(state
                .downcast_mut::<Session<G>>()
                .ok_or_else(|| anyhow::anyhow!("game session type mismatch"))?)
        })
    }
}

pub struct EngineCore<G: Game> {
    config: GameConfig,
    owner: Option<ThreadId>,
    token: u64,
    root: Option<PathBuf>,
    /// `user://`: `<system dir>/<storage id>/` (ADR 0039).
    user_root: Option<PathBuf>,
    save_root: Option<PathBuf>,
    devices: Vec<ControllerDevice>,
    failed: bool,
    soft_reset: bool,
    /// `None` while no content is loaded.
    backend: Option<Backend>,
    /// What the frontend was told of the frames, and what decides them.
    output: Output,
    /// How finely frames smaller than the game are drawn, with OpenGL.
    quality: OutputQuality,
    _game: PhantomData<fn() -> G>,
}
impl<G: Game> Default for EngineCore<G> {
    fn default() -> Self {
        let config = G::config();
        Self {
            output: Output::before_load(&config),
            config,
            owner: None,
            token: NEXT_SESSION.fetch_add(1, Ordering::Relaxed),
            root: None,
            user_root: None,
            save_root: None,
            devices: Vec::new(),
            failed: false,
            soft_reset: false,
            backend: None,
            quality: OutputQuality::Smooth,
            _game: PhantomData,
        }
    }
}
impl<G: Game> EngineCore<G> {
    fn on_owner(&self) -> bool {
        self.owner == Some(thread::current().id())
    }
    fn session_access(&self) -> SessionAccess {
        SessionAccess {
            on_owner: self.on_owner(),
            token: self.token,
        }
    }
    fn with_session<T>(
        &self,
        f: impl FnOnce(&mut Session<G>) -> anyhow::Result<T>,
    ) -> anyhow::Result<T> {
        self.session_access().with(f)
    }
    fn cleanup(&mut self) {
        if !self.on_owner() {
            if self.owner.is_some() {
                // The game stays, but nothing of it may run when the core is unloaded.
                drop(EndThreads);
                eprintln!("libretro: wrong-thread teardown rejected; owner session quarantined until owner cleanup/thread exit");
            }
            self.failed = true;
            return;
        }
        // Before the game goes, whose own end may panic.
        let end_threads = EndThreads;
        SESSION.with(|slot| {
            if let Ok(mut slot) = slot.try_borrow_mut() {
                if slot.as_ref().is_some_and(|(token, _)| *token == self.token) {
                    slot.take();
                }
            }
        });
        drop(end_threads);
        self.root = None;
        self.user_root = None;
        self.save_root = None;
        self.soft_reset = false;
        // The next load reads the options again.
        self.backend = None;
        self.output = Output::before_load(&self.config);
    }
    fn fail(&mut self, rt: &mut Runtime<'_>, error: anyhow::Error) {
        self.failed = true;
        let message = format!("retro-game-engine: {error:#}");
        rt.logger().error(&message);
        rt.set_message(&message, 600);
        rt.environment().shutdown();
    }
    fn start_or_reset(&mut self, rt: &mut Runtime<'_>, context_reset: bool) -> anyhow::Result<()> {
        anyhow::ensure!(
            self.on_owner(),
            "graphics callback moved off engine owner thread"
        );
        let live_context = if context_reset {
            // A real reset may follow loss: abandon old names without deleting
            // them through the frontend's replacement context.
            self.with_session(|session| {
                session.abandon_graphics();
                Ok(())
            })
            .ok();
            None
        } else {
            Some(self.with_session(|session| session.take_graphics_context())?)
        };
        if self.soft_reset {
            self.output.announce_again();
        }
        let gl = match live_context {
            Some(context) => graphics_from_context(rt, context)?,
            None => create_graphics(rt)?,
        };
        if self.session_exists() && !self.soft_reset {
            self.with_session(|session| session.reset_graphics(gl))?;
        } else {
            self.start_session(Graphics::Gl(Some(gl)))?;
        }
        Ok(())
    }
    /// Start the game on the CPU renderer: at load, and again when the
    /// frontend resets the core.
    fn start_on_the_cpu(&mut self) -> anyhow::Result<()> {
        anyhow::ensure!(self.on_owner(), "start moved off engine owner thread");
        if self.soft_reset {
            self.output.announce_again();
        }
        self.start_session(Graphics::soft())
    }
    fn session_exists(&self) -> bool {
        SESSION.with(|slot| {
            slot.borrow()
                .as_ref()
                .is_some_and(|(token, _)| *token == self.token)
        })
    }
    /// A new game session drawing with `graphics`, in place of the one there
    /// is, if any (a frontend reset).
    fn start_session(&mut self, graphics: Graphics) -> anyhow::Result<()> {
        let root = self
            .root
            .clone()
            .ok_or_else(|| anyhow::anyhow!("no content loaded"))?;
        let save_root = self.save_root.clone().unwrap_or_else(|| root.clone());
        if self.session_exists() {
            // Soft reset: the old session must finish writing before the
            // new one loads saved data.
            self.with_session(|session| {
                session.flush_storage();
                Ok(())
            })?;
        }
        let session = Session::<G>::new(
            self.config,
            root,
            self.user_root.clone(),
            save_root,
            graphics,
        )?;
        SESSION.with(|slot| *slot.borrow_mut() = Some((self.token, Box::new(session))));
        self.soft_reset = false;
        Ok(())
    }
    /// Decide what this load draws with, asking the frontend for an OpenGL
    /// context unless the CPU renderer was chosen.
    fn choose_backend(&mut self, rt: &mut Runtime<'_>) -> anyhow::Result<Backend> {
        let choice = RendererChoice::read(&mut rt.environment());
        if choice == RendererChoice::Software {
            return Ok(Backend::Software);
        }
        if rt
            .environment()
            .set_hw_render_from_candidates(&context_requests())
            .is_some()
        {
            return Ok(Backend::OpenGl);
        }
        anyhow::ensure!(
            choice == RendererChoice::Auto,
            "frontend rejected desktop compatibility GL/GLES2/GLES3; select its compatible GL \
             video driver, or set the core option Renderer to Auto or CPU"
        );
        // Said where the person playing sees it, not only in the log: the
        // CPU renderer can be many times slower, and nothing else tells them
        // why. A frontend that accepts a request and then cannot create the
        // context never gets here; choosing CPU in the option is the way out
        // of that.
        let notice = "No OpenGL context from this video driver: drawing on the CPU. \
                      Choose an OpenGL video driver for hardware rendering.";
        rt.logger().warn(format!("retro-game-engine: {notice}"));
        rt.set_message(notice, 600);
        Ok(Backend::Software)
    }
}
impl<G: Game> Core for EngineCore<G> {
    fn system_info(&self) -> SystemInfo {
        let mut info = SystemInfo::new(self.config.title, env!("CARGO_PKG_VERSION"));
        info.valid_extensions = Some("rge".into());
        info.need_fullpath = true;
        info
    }
    fn av_info(&self) -> SystemAvInfo {
        self.output.system_av_info()
    }
    fn on_set_environment(&mut self, env: &mut Environment<'_>) {
        env.set_support_no_game(true);
        crate::logging::install(env.logger());
        // Here, not at load, so the frontend can show the option before any
        // content is running. A frontend with no core options is on `Auto`.
        if let Err(error) = env.set_core_options(&core_options()) {
            eprintln!("libretro: the core options were not registered: {error:?}");
        }
    }
    fn load_game(&mut self, game: Option<GameInfo<'_>>, rt: &mut Runtime<'_>) -> bool {
        let result = (|| -> anyhow::Result<()> {
            if self.owner.is_some() {
                anyhow::ensure!(self.on_owner(), "load_game moved off owner thread");
                self.cleanup();
            }
            self.owner = Some(thread::current().id());
            self.failed = false;
            let size = self.config.internal_resolution;
            anyhow::ensure!(
                size.x > 0 && size.y > 0 && size.x <= MAX_GEOMETRY && size.y <= MAX_GEOMETRY,
                "libretro initial geometry must be within 1..={MAX_GEOMETRY}"
            );
            let input = self.config.input.validate()?;
            crate::audio::AudioPump::new(self.config.audio)?;
            self.devices = vec![ControllerDevice::Joypad; input.player_count()];
            rt.environment()
                .set_input_descriptors(&crate::input::descriptors(input.player_count()));
            self.root = Some(match game {
                Some(game) => {
                    let path = PathBuf::from(
                        game.path_lossy()
                            .ok_or_else(|| anyhow::anyhow!("content requires a .rge marker path"))?
                            .as_ref(),
                    );
                    anyhow::ensure!(
                        path.extension().is_some_and(|ext| ext == "rge"),
                        "content must be a .rge marker"
                    );
                    let path = path.canonicalize()?;
                    path.parent()
                        .ok_or_else(|| anyhow::anyhow!("marker has no parent directory"))?
                        .to_owned()
                }
                None => PathBuf::from(rt.environment().system_directory().ok_or_else(|| {
                    anyhow::anyhow!("no-content launch requires frontend system directory")
                })?)
                .join("retro-game-engine"),
            });
            self.user_root = rt
                .environment()
                .system_directory()
                .zip(self.config.storage_id.as_str())
                .map(|(system, id)| PathBuf::from(system).join(id));
            // Libretro convention: without a frontend save directory, saves go
            // next to the content (the asset root).
            self.save_root = rt.environment().save_directory().map(PathBuf::from);
            anyhow::ensure!(
                rt.environment()
                    .set_pixel_format(libretro::PixelFormat::Xrgb8888),
                "frontend rejected 32-bit output format"
            );
            let backend = self.choose_backend(rt)?;
            self.backend = Some(backend);
            // Before the frontend asks for the AV info, which it does once
            // the load returns.
            let output_size = OutputSizeChoice::read(&mut rt.environment());
            self.output = Output::at_load(&self.config, output_size, backend == Backend::OpenGl);
            self.quality = OutputQuality::read(&mut rt.environment());
            if backend == Backend::Software {
                self.start_on_the_cpu()?;
            }
            Ok(())
        })();
        match result {
            Ok(()) => true,
            Err(error) => {
                self.fail(rt, error);
                false
            }
        }
    }
    fn hw_context_reset(&mut self, rt: &mut Runtime<'_>) {
        // A frontend has no reason to call this for a core that asked for no
        // context; one that does is not handed the session.
        if self.failed || self.backend != Some(Backend::OpenGl) {
            return;
        }
        self.output.context_was_reset();
        if let Err(error) = self.start_or_reset(rt, true) {
            self.fail(rt, error);
        }
    }
    fn hw_context_destroy(&mut self, rt: &mut Runtime<'_>) {
        if self.backend != Some(Backend::OpenGl) {
            return;
        }
        if !self.on_owner() {
            self.fail(
                rt,
                anyhow::anyhow!("context destroy moved off owner thread"),
            );
            return;
        }
        let _ = self.with_session(|session| {
            session.destroy_graphics();
            Ok(())
        });
    }
    fn run(&mut self, rt: &mut Runtime<'_>) {
        if self.failed {
            return;
        }
        if self.soft_reset {
            let restarted = match self.backend {
                Some(Backend::Software) => self.start_on_the_cpu(),
                // With OpenGL the restart waits for a live context.
                _ if self
                    .with_session(|session| Ok(session.has_graphics()))
                    .unwrap_or(false) =>
                {
                    self.start_or_reset(rt, false)
                }
                _ => Ok(()),
            };
            if let Err(error) = restarted {
                self.fail(rt, error);
                return;
            }
        }
        // Only the quality applies while the game runs; the other options
        // wait for the next load. Asking costs the frontend a flag read.
        if self.backend == Some(Backend::OpenGl) && rt.environment().variables_updated() {
            self.quality = OutputQuality::read(&mut rt.environment());
        }
        let access = self.session_access();
        let (devices, output, quality) = (&self.devices, &mut self.output, self.quality);
        if let Err(error) =
            access.with(|session: &mut Session<G>| session.tick(rt, devices, output, quality))
        {
            self.fail(rt, error);
        }
    }
    fn system_av_info_response(&mut self, response: SystemAvInfoResponse, rt: &mut Runtime<'_>) {
        // A core that failed asked the frontend to shut it down; what it
        // answers changes nothing now.
        if self.failed {
            return;
        }
        self.output.answered(response, rt);
    }
    fn reset(&mut self) {
        if self.on_owner() {
            self.soft_reset = true;
        } else {
            self.failed = true;
            eprintln!("libretro: wrong-thread reset rejected");
        }
    }
    fn unload_game(&mut self) {
        self.cleanup();
    }
    fn deinit(&mut self) {
        self.cleanup();
    }
    fn set_controller_port_device(&mut self, port: InputPort, device: ControllerDevice) {
        if let Some(slot) = self.devices.get_mut(port.as_raw() as usize) {
            *slot = device;
        }
    }
}

#[cfg(test)]
#[path = "core_tests.rs"]
mod tests;
