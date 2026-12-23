//! What the native runtime draws with and shows a frame on: OpenGL in a
//! window made for it (`gl/`), or, on desktop, the engine's CPU renderer in a
//! plain window (`soft.rs`). The frame loop calls one set of methods and does
//! not know which it has.
//!
//! Which one is decided once, when the window opens (ADR 0095):
//!
//! - `--renderer <auto|opengl|software>` on the command line, or the
//!   `RGE_RENDERER` environment variable when the flag is absent, is the
//!   choice of the person running the game. `opengl` and `software` are
//!   strict: one that cannot start is an error.
//! - `auto`, the default, is OpenGL, and the CPU renderer when OpenGL is not
//!   there to use: no display configuration, no context, no surface, or a
//!   context too old for the renderer. An OpenGL renderer that fails on a
//!   context that passed those checks is an error, not a fallback: it is a
//!   defect to see, and the CPU renderer would hide it.
//! - A fallback is said on standard error and in the window's first title,
//!   since the CPU renderer is slower and filters nothing.
//!
//! Android and iOS always have OpenGL ES and only that path is built there.

#[cfg(feature = "smoke")]
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

#[cfg(not(any(target_os = "android", target_os = "ios")))]
use anyhow::Context as _;
use engine_core::{RenderStats, Renderer, RendererBackendCaps, UVec2};
use winit::event_loop::ActiveEventLoop;
use winit::window::WindowId;

use super::gl::{create_windowed_context, NativeGl, NativeGlDiagnostics, WindowedContext};
#[cfg(not(any(target_os = "android", target_os = "ios")))]
use super::soft::SoftWindow;
use super::window_init::WindowInit;

/// The flag that names the renderer on desktop.
#[cfg(not(any(target_os = "android", target_os = "ios")))]
const RENDERER_FLAG: &str = "--renderer";
/// The environment variable that names it when the flag is absent.
#[cfg(not(any(target_os = "android", target_os = "ios")))]
const RENDERER_VARIABLE: &str = "RGE_RENDERER";

/// What the person running the game asked it to draw with.
#[cfg(not(any(target_os = "android", target_os = "ios")))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RendererChoice {
    Auto,
    OpenGl,
    Software,
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
impl RendererChoice {
    /// From the program's arguments, then the environment variable's value.
    /// A flag without a value and a name that is not a renderer are errors:
    /// a mistyped choice must not quietly become another one.
    fn from_launch(
        mut arguments: impl Iterator<Item = std::ffi::OsString>,
        variable: Option<std::ffi::OsString>,
    ) -> anyhow::Result<Self> {
        while let Some(argument) = arguments.next() {
            let argument = argument.to_string_lossy();
            if argument == RENDERER_FLAG {
                let value = arguments
                    .next()
                    .with_context(|| format!("{RENDERER_FLAG} needs a value: {}", Self::NAMES))?;
                return Self::named(&value.to_string_lossy(), RENDERER_FLAG);
            }
            let value = argument
                .strip_prefix(RENDERER_FLAG)
                .and_then(|rest| rest.strip_prefix('='));
            if let Some(value) = value {
                return Self::named(value, RENDERER_FLAG);
            }
        }
        match variable {
            Some(value) => Self::named(&value.to_string_lossy(), RENDERER_VARIABLE),
            None => Ok(Self::Auto),
        }
    }

    const NAMES: &'static str = "auto, opengl or software";

    fn named(name: &str, from: &str) -> anyhow::Result<Self> {
        match name {
            "auto" => Ok(Self::Auto),
            "opengl" => Ok(Self::OpenGl),
            "software" => Ok(Self::Software),
            other => anyhow::bail!("{from} is {other:?}; it takes {}", Self::NAMES),
        }
    }
}

/// Whether this process's window is drawn on the CPU, for the smoke
/// harness: its examples check counts that only the OpenGL renderer has.
#[cfg(feature = "smoke")]
static ON_THE_CPU: AtomicBool = AtomicBool::new(false);

/// Whether the window opened by this process is drawn on the CPU. False
/// before a window opens.
#[cfg(feature = "smoke")]
pub(crate) fn draws_on_the_cpu() -> bool {
    ON_THE_CPU.load(Ordering::Relaxed)
}

/// Why OpenGL did not start.
struct OpenGlStartError {
    error: anyhow::Error,
    /// OpenGL is not there to use on this machine, as opposed to there and
    /// failing: only the first is a reason to draw another way. Not read
    /// where there is no other way.
    #[cfg_attr(any(target_os = "android", target_os = "ios"), allow(dead_code))]
    unavailable: bool,
}

// One a process, never copied about: the larger variant costs nothing worth
// a box and its indirection on every frame's calls.
#[allow(clippy::large_enum_variant)]
pub(crate) enum Graphics {
    Gl {
        // Before the window: the renderer deletes its GL objects while the
        // context that made them is alive.
        gl: NativeGl,
        windowed: WindowedContext,
    },
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    Soft(SoftWindow),
}

impl Graphics {
    /// Open the game's window, with what will draw in it.
    pub(crate) fn start(
        event_loop: &ActiveEventLoop,
        init: WindowInit<'_>,
    ) -> anyhow::Result<Self> {
        #[cfg(any(target_os = "android", target_os = "ios"))]
        return Self::opengl(event_loop, init).map_err(|failed| failed.error);
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        {
            let choice = RendererChoice::from_launch(
                std::env::args_os().skip(1),
                std::env::var_os(RENDERER_VARIABLE),
            )?;
            let failed = match choice {
                RendererChoice::Software => return Self::software(event_loop, init),
                RendererChoice::OpenGl | RendererChoice::Auto => {
                    match Self::opengl(event_loop, init) {
                        Ok(graphics) => return Ok(graphics),
                        Err(failed) => failed,
                    }
                }
            };
            if choice == RendererChoice::OpenGl || !failed.unavailable {
                return Err(failed.error);
            }
            let reason = failed.error;
            eprintln!(
                "OpenGL could not start, so the game is drawn on the CPU, which is slower \
                 and does not filter textures. Start with {RENDERER_FLAG} opengl to make this \
                 an error, or {RENDERER_FLAG} software to choose the CPU renderer. The reason \
                 was: {reason:#}"
            );
            let title = format!("{} (CPU renderer)", init.title);
            let init = WindowInit {
                title: &title,
                ..init
            };
            Self::software(event_loop, init).map_err(|software| {
                anyhow::anyhow!(
                    "OpenGL could not start ({reason:#}), and neither could the CPU renderer \
                     ({software:#})"
                )
            })
        }
    }

    fn opengl(
        event_loop: &ActiveEventLoop,
        init: WindowInit<'_>,
    ) -> Result<Self, OpenGlStartError> {
        // No display configuration, context or surface: whatever the cause,
        // there is no OpenGL to draw with.
        let (windowed, context, kind) =
            create_windowed_context(event_loop, init).map_err(|error| OpenGlStartError {
                error: error.context("native window/OpenGL startup failed"),
                unavailable: true,
            })?;
        match NativeGl::new(context, kind) {
            Ok(gl) => Ok(Self::Gl { gl, windowed }),
            // `windowed` is dropped here, and its window with it: a window
            // made for a GL configuration is not reused for anything else.
            Err(error) => Err(OpenGlStartError {
                unavailable: error
                    .downcast_ref::<engine_glow::ContextUnsupported>()
                    .is_some(),
                error: error.context("native OpenGL renderer initialization failed"),
            }),
        }
    }

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    fn software(event_loop: &ActiveEventLoop, init: WindowInit<'_>) -> anyhow::Result<Self> {
        let window =
            SoftWindow::new(event_loop, init).context("native CPU renderer startup failed")?;
        #[cfg(feature = "smoke")]
        ON_THE_CPU.store(true, Ordering::Relaxed);
        Ok(Self::Soft(window))
    }

    pub(crate) fn backend_caps(&self) -> RendererBackendCaps {
        match self {
            Self::Gl { gl, .. } => gl.backend_caps(),
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            Self::Soft(soft) => soft.backend_caps(),
        }
    }

    pub(crate) fn window_id(&self) -> WindowId {
        match self {
            Self::Gl { windowed, .. } => windowed.window_id(),
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            Self::Soft(soft) => soft.window_id(),
        }
    }

    pub(crate) fn physical_size(&self) -> UVec2 {
        match self {
            Self::Gl { windowed, .. } => windowed.physical_size(),
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            Self::Soft(soft) => soft.physical_size(),
        }
    }

    /// The window's size or scale changed.
    pub(crate) fn resize(&mut self) {
        match self {
            Self::Gl { windowed, .. } => windowed.resize(),
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            Self::Soft(soft) => soft.resize(),
        }
    }

    /// Whether there is a window surface to draw frames for. Only Android
    /// takes it away, and only OpenGL runs there.
    pub(crate) fn has_surface(&self) -> bool {
        match self {
            Self::Gl { windowed, .. } => windowed.has_surface(),
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            Self::Soft(_) => true,
        }
    }

    pub(crate) fn suspend_surface(&mut self) -> anyhow::Result<()> {
        match self {
            Self::Gl { windowed, .. } => windowed.suspend_surface(),
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            Self::Soft(_) => Ok(()),
        }
    }

    pub(crate) fn resume_surface(&mut self) -> anyhow::Result<()> {
        match self {
            Self::Gl { windowed, .. } => windowed.resume_surface(),
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            Self::Soft(_) => Ok(()),
        }
    }

    /// How long to hold each frame when nothing else paces them.
    pub(crate) fn frame_limit(&self) -> Option<Duration> {
        match self {
            Self::Gl { windowed, .. } => windowed.frame_limit(),
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            Self::Soft(soft) => soft.frame_limit(),
        }
    }

    pub(crate) fn request_redraw(&self) {
        match self {
            Self::Gl { windowed, .. } => windowed.request_redraw(),
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            Self::Soft(soft) => soft.request_redraw(),
        }
    }

    pub(crate) fn request_inner_size(&self, size: UVec2) -> Option<UVec2> {
        match self {
            Self::Gl { windowed, .. } => windowed.request_inner_size(size),
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            Self::Soft(soft) => soft.request_inner_size(size),
        }
    }

    pub(crate) fn set_title(&self, title: &str) {
        match self {
            Self::Gl { windowed, .. } => windowed.set_title(title),
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            Self::Soft(soft) => soft.set_title(title),
        }
    }

    pub(crate) fn set_fullscreen(&self, fullscreen: bool) {
        match self {
            Self::Gl { windowed, .. } => windowed.set_fullscreen(fullscreen),
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            Self::Soft(soft) => soft.set_fullscreen(fullscreen),
        }
    }

    pub(crate) fn set_cursor_visible(&self, visible: bool) {
        match self {
            Self::Gl { windowed, .. } => windowed.set_cursor_visible(visible),
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            Self::Soft(soft) => soft.set_cursor_visible(visible),
        }
    }

    /// Tell engine-core which frames the GPU finished (ADR 0071). The CPU
    /// renderer reads textures as it draws and keeps nothing to wait for.
    pub(crate) fn poll_gpu_completion(&mut self, renderer: &mut Renderer) {
        match self {
            Self::Gl { gl, .. } => gl.poll_gpu_completion(renderer),
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            Self::Soft(_) => {}
        }
    }

    /// Draw the scene for an output of `size` pixels.
    pub(crate) fn render(
        &mut self,
        renderer: &mut Renderer,
        size: UVec2,
    ) -> anyhow::Result<RenderStats> {
        match self {
            Self::Gl { gl, .. } => gl.render(renderer, size),
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            Self::Soft(soft) => soft.render(renderer, size),
        }
    }

    /// Put the frame just drawn on the window.
    pub(crate) fn present(&mut self) -> anyhow::Result<()> {
        match self {
            Self::Gl { windowed, .. } => windowed.swap_buffers(),
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            Self::Soft(soft) => soft.present(),
        }
    }

    /// The frame just drawn, as the window shows it: RGBA8 rows from the top.
    pub(crate) fn capture_rgba8(&mut self, size: UVec2) -> anyhow::Result<Vec<u8>> {
        match self {
            Self::Gl { gl, .. } => gl.capture_rgba8(size),
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            Self::Soft(soft) => soft.capture_rgba8(size),
        }
    }

    /// What the GL renderer counted; nothing on the CPU, which has no GL
    /// calls to count (`RenderStats` holds what both report).
    pub(crate) fn diagnostics(&self) -> NativeGlDiagnostics {
        match self {
            Self::Gl { gl, .. } => gl.diagnostics(),
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            Self::Soft(_) => NativeGlDiagnostics::default(),
        }
    }

    /// What the last render spent in each of the GL renderer's stages;
    /// empty on the CPU, whose stages are not these.
    #[cfg(feature = "frame-stages")]
    pub(crate) fn renderer_stages(&self) -> engine_glow::frame_stages::RendererStages {
        match self {
            Self::Gl { gl, .. } => gl.renderer_stages(),
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            Self::Soft(_) => Default::default(),
        }
    }

    /// The game asked for a graphics reset: drop what is cached about the
    /// GPU's state, or the kept picture.
    pub(crate) fn reset(&mut self) {
        match self {
            Self::Gl { gl, .. } => gl.reset_cached_gpu_state(),
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            Self::Soft(soft) => soft.reset(),
        }
    }
}

#[cfg(all(test, not(any(target_os = "android", target_os = "ios"))))]
mod tests {
    use super::*;

    fn choice(arguments: &[&str], variable: Option<&str>) -> anyhow::Result<RendererChoice> {
        RendererChoice::from_launch(
            arguments.iter().map(std::ffi::OsString::from),
            variable.map(std::ffi::OsString::from),
        )
    }

    #[test]
    fn the_flag_is_read_in_both_forms_among_other_arguments() {
        let software = RendererChoice::Software;
        assert_eq!(choice(&["--renderer", "software"], None).unwrap(), software);
        assert_eq!(choice(&["--renderer=software"], None).unwrap(), software);
        let among = ["--app-dir", "assets", "--renderer=opengl", "extra"];
        assert_eq!(choice(&among, None).unwrap(), RendererChoice::OpenGl);
        assert_eq!(
            choice(&["--app-dir", "x"], None).unwrap(),
            RendererChoice::Auto
        );
    }

    #[test]
    fn the_flag_wins_over_the_variable() {
        let auto = choice(&["--renderer", "auto"], Some("software")).unwrap();
        assert_eq!(auto, RendererChoice::Auto);
        assert_eq!(
            choice(&[], Some("software")).unwrap(),
            RendererChoice::Software
        );
    }

    #[test]
    fn a_mistyped_choice_is_an_error_that_names_the_choices() {
        for (arguments, variable) in [
            (&["--renderer"][..], None),
            (&["--renderer", "gl"][..], None),
            (&["--renderer="][..], None),
            (&[][..], Some("Software")),
        ] {
            let error = choice(arguments, variable).unwrap_err().to_string();
            assert!(error.contains("auto, opengl or software"), "{error}");
        }
    }
}
