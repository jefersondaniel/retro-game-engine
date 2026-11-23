//! ABI metadata proxy and thread-affine engine session ownership.
//!
//! libretro-core's global proxy requires Send. Engine state lives in TLS and is
//! never moved across threads; a session token prevents stale proxy reuse.
use crate::runtime::{create_graphics, graphics_from_context, Session, MAX_GEOMETRY};
use engine_core::{Game, GameConfig};
use libretro::{
    ControllerDevice, Core, Environment, GameInfo, HwRenderConfig, InputPort, Runtime,
    SystemAvInfo, SystemInfo,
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

thread_local! {static SESSION:RefCell<Option<(u64,Box<dyn Any>)>>=const{RefCell::new(None)};}
static NEXT_SESSION: AtomicU64 = AtomicU64::new(1);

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
    _game: PhantomData<fn() -> G>,
}
impl<G: Game> Default for EngineCore<G> {
    fn default() -> Self {
        Self {
            config: G::config(),
            owner: None,
            token: NEXT_SESSION.fetch_add(1, Ordering::Relaxed),
            root: None,
            user_root: None,
            save_root: None,
            devices: Vec::new(),
            failed: false,
            soft_reset: false,
            _game: PhantomData,
        }
    }
}
impl<G: Game> EngineCore<G> {
    fn on_owner(&self) -> bool {
        self.owner == Some(thread::current().id())
    }
    fn with_session<T>(
        &self,
        f: impl FnOnce(&mut Session<G>) -> anyhow::Result<T>,
    ) -> anyhow::Result<T> {
        anyhow::ensure!(
            self.on_owner(),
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
    fn cleanup(&mut self) {
        if !self.on_owner() {
            if self.owner.is_some() {
                eprintln!("libretro: wrong-thread teardown rejected; owner session quarantined until owner cleanup/thread exit");
            }
            self.failed = true;
            return;
        }
        SESSION.with(|slot| {
            if let Ok(mut slot) = slot.try_borrow_mut() {
                if slot.as_ref().is_some_and(|(token, _)| *token == self.token) {
                    slot.take();
                }
            }
        });
        self.root = None;
        self.user_root = None;
        self.save_root = None;
        self.soft_reset = false;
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
            anyhow::ensure!(
                rt.set_geometry(crate::geometry(self.config.internal_resolution)),
                "frontend rejected soft-reset geometry"
            );
        }
        let gl = match live_context {
            Some(context) => graphics_from_context(rt, context)?,
            None => create_graphics(rt)?,
        };
        let exists = SESSION.with(|slot| {
            slot.borrow()
                .as_ref()
                .is_some_and(|(token, _)| *token == self.token)
        });
        if exists && !self.soft_reset {
            self.with_session(|session| session.reset_graphics(gl))?;
        } else {
            let root = self
                .root
                .clone()
                .ok_or_else(|| anyhow::anyhow!("no content loaded"))?;
            let save_root = self.save_root.clone().unwrap_or_else(|| root.clone());
            if exists {
                // Soft reset: the old session must finish writing before the
                // new one loads saved data.
                self.with_session(|session| {
                    session.flush_storage();
                    Ok(())
                })?;
            }
            let session =
                Session::<G>::new(self.config, root, self.user_root.clone(), save_root, gl)?;
            SESSION.with(|slot| *slot.borrow_mut() = Some((self.token, Box::new(session))));
            self.soft_reset = false;
        }
        Ok(())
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
        libretro::system_av_info(
            crate::geometry(self.config.internal_resolution),
            crate::audio::FPS as f64,
            self.config.audio.sample_rate as f64,
        )
    }
    fn on_set_environment(&mut self, env: &mut Environment<'_>) {
        env.set_support_no_game(true);
        crate::logging::install(env.logger());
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
            anyhow::ensure!(rt.environment().set_hw_render_from_candidates(&context_requests()).is_some(),"frontend rejected desktop compatibility GL/GLES2/GLES3; select its compatible GL video driver");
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
        if self.failed {
            return;
        }
        if let Err(error) = self.start_or_reset(rt, true) {
            self.fail(rt, error);
        }
    }
    fn hw_context_destroy(&mut self, rt: &mut Runtime<'_>) {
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
        if self.soft_reset
            && self
                .with_session(|session| Ok(session.has_graphics()))
                .unwrap_or(false)
        {
            if let Err(error) = self.start_or_reset(rt, false) {
                self.fail(rt, error);
                return;
            }
        }
        if let Err(error) = self.with_session(|session| session.tick(rt, &self.devices)) {
            self.fail(rt, error);
        }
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
