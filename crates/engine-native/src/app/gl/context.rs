//! Native window and OpenGL context ownership for desktop and Android, through
//! glutin. iOS has no glutin backend and uses `context_ios.rs` instead.
//!
//! The runtime owns one GL context for one winit window. Surface creation and
//! resizing stay here so the frame loop can treat the drawable as the
//! already-current default framebuffer. Windows and Linux ask for an OpenGL
//! 2.1 compatibility context. macOS asks for a 3.2 core context: its CGL
//! backend only offers legacy 2.1 or core profiles, and glutin always picks the
//! newest one (4.1 core), so the renderer runs its core dialect there. Android
//! asks for GLES 3.0 and falls back to GLES 2.0.
//!
//! Android destroys the native window whenever the activity pauses. The
//! runtime then calls `suspend_surface`, which releases the context and drops
//! the EGL surface, and `resume_surface`, which builds a surface for the new
//! native window and makes the same context current again. The context (and
//! every texture and buffer in it) survives the pause; a driver that loses it
//! anyway makes `resume_surface` fail with an error rather than draw garbage.

use std::ffi::CString;
use std::num::NonZeroU32;
use std::panic::{self, catch_unwind, AssertUnwindSafe, PanicHookInfo};
use std::sync::Arc;
use std::time::Duration;

use engine_core::UVec2;
use engine_gl::LibretroGlContext;
use glow::HasContext;
use glutin::config::{Config, ConfigTemplateBuilder};
use glutin::context::{
    ContextApi, ContextAttributesBuilder, GlProfile, PossiblyCurrentContext, Version,
};
use glutin::display::{GetGlDisplay, GlDisplay};
use glutin::prelude::*;
use glutin::surface::{Surface, SurfaceAttributesBuilder, SwapInterval, WindowSurface};
use glutin_winit::{DisplayBuilder, GlWindow};
use raw_window_handle::HasWindowHandle;
use winit::dpi::{LogicalSize, PhysicalSize};
use winit::event_loop::ActiveEventLoop;
use winit::window::{Window, WindowAttributes, WindowId};

use super::super::diagnostics::display_startup_hint;

pub(crate) struct WindowedContext {
    window: Window,
    config: Config,
    /// `None` while Android has no native window (between suspend and resume).
    surface: Option<Surface<WindowSurface>>,
    context: PossiblyCurrentContext,
    /// The display interval to hold frames to, when the swap interval
    /// (vsync) could not be set; `None` while vsync paces frames.
    frame_limit: Option<Duration>,
}

impl WindowedContext {
    pub(crate) fn window_id(&self) -> WindowId {
        self.window.id()
    }

    pub(crate) fn physical_size(&self) -> UVec2 {
        physical_size_to_uvec2(self.window.inner_size())
    }

    pub(crate) fn resize(&self) {
        if let Some(surface) = &self.surface {
            self.window.resize_surface(surface, &self.context);
        }
    }

    pub(crate) fn has_surface(&self) -> bool {
        self.surface.is_some()
    }

    /// Release the context and drop the surface before the native window goes
    /// away. Idempotent.
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    pub(crate) fn suspend_surface(&mut self) -> anyhow::Result<()> {
        if self.surface.is_none() {
            return Ok(());
        }
        let released = self.context.make_not_current_in_place();
        self.surface = None;
        released.map_err(|error| anyhow::anyhow!("native OpenGL context release failed: {error}"))
    }

    /// Build a surface for the current native window and make the context
    /// current on it. Idempotent.
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    pub(crate) fn resume_surface(&mut self) -> anyhow::Result<()> {
        if self.surface.is_some() {
            return Ok(());
        }
        let surface = create_surface(&self.window, &self.config)?;
        self.context.make_current(&surface).map_err(|error| {
            anyhow::anyhow!(
                "native OpenGL context could not be made current on the resumed surface: {error}"
            )
        })?;
        self.frame_limit = frame_limit(&self.window, set_swap_interval(&surface, &self.context));
        self.surface = Some(surface);
        Ok(())
    }

    /// How long to hold each frame when vsync is unavailable.
    pub(crate) fn frame_limit(&self) -> Option<Duration> {
        self.frame_limit
    }

    pub(crate) fn request_redraw(&self) {
        self.window.request_redraw();
    }

    pub(crate) fn request_inner_size(&self, size: UVec2) -> Option<UVec2> {
        let applied = self
            .window
            .request_inner_size(PhysicalSize::new(size.x.max(1), size.y.max(1)))
            .map(physical_size_to_uvec2);
        // A size applied at once may come without a `Resized` event (Wayland
        // sends none), and the surface would keep its old size. The compositor
        // then stretches that smaller buffer over the window, and the frame,
        // drawn for the new size, shows only its lower-left part.
        if applied.is_some() {
            self.resize();
        }
        applied
    }

    pub(crate) fn set_title(&self, title: &str) {
        self.window.set_title(title);
    }

    /// Borderless fullscreen on the window's current monitor. Android and
    /// iOS windows are always fullscreen, so this does nothing there.
    pub(crate) fn set_fullscreen(&self, fullscreen: bool) {
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        self.window
            .set_fullscreen(fullscreen.then_some(winit::window::Fullscreen::Borderless(None)));
        #[cfg(any(target_os = "android", target_os = "ios"))]
        let _ = fullscreen;
    }

    pub(crate) fn set_cursor_visible(&self, visible: bool) {
        self.window.set_cursor_visible(visible);
    }

    pub(crate) fn swap_buffers(&self) -> anyhow::Result<()> {
        let Some(surface) = &self.surface else {
            return Ok(());
        };
        surface
            .swap_buffers(&self.context)
            .map_err(|error| anyhow::anyhow!("native OpenGL swap buffers failed: {error}"))
    }
}

/// Context APIs to try in order, with the matching renderer context kind.
#[cfg(target_os = "macos")]
fn context_requests() -> [(ContextApi, Option<GlProfile>, LibretroGlContext); 1] {
    [(
        ContextApi::OpenGl(Some(Version::new(3, 2))),
        Some(GlProfile::Core),
        LibretroGlContext::OpenGlCore,
    )]
}

#[cfg(not(any(target_os = "android", target_os = "macos")))]
fn context_requests() -> [(ContextApi, Option<GlProfile>, LibretroGlContext); 1] {
    [(
        ContextApi::OpenGl(Some(Version::new(2, 1))),
        Some(GlProfile::Compatibility),
        LibretroGlContext::OpenGL,
    )]
}

#[cfg(target_os = "android")]
fn context_requests() -> [(ContextApi, Option<GlProfile>, LibretroGlContext); 2] {
    [
        (
            ContextApi::Gles(Some(Version::new(3, 0))),
            None,
            LibretroGlContext::OpenGlEs3,
        ),
        (
            ContextApi::Gles(Some(Version::new(2, 0))),
            None,
            LibretroGlContext::OpenGlEs2,
        ),
    ]
}

fn create_surface(window: &Window, config: &Config) -> anyhow::Result<Surface<WindowSurface>> {
    let surface_attributes = window
        .build_surface_attributes(SurfaceAttributesBuilder::<WindowSurface>::new())
        .map_err(|error| native_display_startup_error("window surface attributes", error))?;
    unsafe {
        config
            .display()
            .create_window_surface(config, &surface_attributes)
            .map_err(|error| native_display_startup_error("window surface creation", error))
    }
}

/// Ask for vsync; true when the platform accepted it.
fn set_swap_interval(surface: &Surface<WindowSurface>, context: &PossiblyCurrentContext) -> bool {
    let Some(interval) = NonZeroU32::new(1) else {
        return false;
    };
    match surface.set_swap_interval(context, SwapInterval::Wait(interval)) {
        Ok(()) => true,
        Err(error) => {
            eprintln!("{}", swap_interval_warning(error));
            false
        }
    }
}

/// Without vsync, hold frames to the window's display refresh rate.
fn frame_limit(window: &Window, vsync: bool) -> Option<Duration> {
    if vsync {
        return None;
    }
    let refresh = window
        .current_monitor()
        .and_then(|monitor| monitor.refresh_rate_millihertz());
    Some(super::super::frame_pacing::refresh_interval(refresh))
}

pub(crate) fn create_windowed_context(
    event_loop: &ActiveEventLoop,
    title: &str,
    size: UVec2,
) -> anyhow::Result<(WindowedContext, glow::Context, LibretroGlContext)> {
    // Open at the game's internal resolution in logical points, not pixels:
    // on a 2x (Retina) display a 640x360 game gets a 640x360-point window
    // backed by 1280x720 pixels, the same on-screen size as on a 1x display.
    // The surface stays physical, so the renderer uses every pixel.
    let window_attributes = WindowAttributes::default()
        .with_title(title)
        .with_inner_size(LogicalSize::new(size.x.max(1), size.y.max(1)));
    let template = ConfigTemplateBuilder::new()
        .with_alpha_size(8)
        .with_transparency(false);
    let display_build = unless_no_configuration(|| {
        DisplayBuilder::new()
            .with_window_attributes(Some(window_attributes))
            .build(event_loop, template, choose_config)
    })
    .map_err(|NoConfiguration| {
        native_display_startup_error(
            "OpenGL display configuration selection",
            "no compatible OpenGL configurations were reported",
        )
    })?;
    let (window, config) = display_build
        .map_err(|error| native_display_startup_error("OpenGL display creation", error))?;
    let window = window
        .ok_or_else(|| native_display_startup_error("window creation", "no window was created"))?;

    let raw_window_handle = window
        .window_handle()
        .map_err(|error| native_display_startup_error("window handle acquisition", error))?
        .as_raw();
    let display = config.display();
    let mut not_current = None;
    let mut last_error = None;
    for (api, profile, kind) in context_requests() {
        let mut attributes = ContextAttributesBuilder::new().with_context_api(api);
        if let Some(profile) = profile {
            attributes = attributes.with_profile(profile);
        }
        let attributes = attributes.build(Some(raw_window_handle));
        match unsafe { display.create_context(&config, &attributes) } {
            Ok(context) => {
                not_current = Some((context, kind));
                break;
            }
            Err(error) => last_error = Some(error),
        }
    }
    let Some((not_current, context_kind)) = not_current else {
        return Err(native_display_startup_error(
            "OpenGL context creation",
            last_error.map_or_else(
                || "no context API was requested".to_owned(),
                |e| e.to_string(),
            ),
        ));
    };
    let surface = create_surface(&window, &config)?;
    let context = not_current
        .make_current(&surface)
        .map_err(|error| native_display_startup_error("OpenGL context activation", error))?;
    let frame_limit = frame_limit(&window, set_swap_interval(&surface, &context));

    let gl = unsafe {
        glow::Context::from_loader_function(|symbol| {
            let symbol = CString::new(symbol).expect("OpenGL symbol names do not contain NUL");
            display.get_proc_address(&symbol).cast()
        })
    };
    unsafe {
        gl.disable(glow::DEPTH_TEST);
        gl.disable(glow::CULL_FACE);
    }

    Ok((
        WindowedContext {
            window,
            config,
            surface: Some(surface),
            context,
            frame_limit,
        },
        gl,
        context_kind,
    ))
}

fn choose_config(configs: Box<dyn Iterator<Item = Config> + '_>) -> Config {
    configs
        .min_by_key(|config| {
            let alpha_bonus = i32::from(config.supports_transparency().unwrap_or(false));
            (config.num_samples() as i32, -alpha_bonus)
        })
        // The picker must return a configuration and there is none. This
        // is the one way out, and `unless_no_configuration` knows it by its
        // payload from every other panic.
        .unwrap_or_else(|| panic::panic_any(NoConfiguration))
}

/// What `choose_config` unwinds with when the display offers no OpenGL
/// configuration: a machine without usable OpenGL, not a defect.
struct NoConfiguration;

/// Run `f`, turning the unwind of `choose_config` finding no configuration
/// into an error, silently.
///
/// Every other panic is left exactly as it was: the hook that was installed
/// reports it and it goes on unwinding. That matters since a start-up error
/// from here can mean the game is drawn on the CPU instead (ADR 0095): a
/// defect in window creation relabelled "no configuration" would be hidden
/// behind a game that seems to work.
///
/// In a program built with `panic = "abort"` nothing unwinds: a display
/// with no configuration ends the process here, as it always has.
fn unless_no_configuration<R>(f: impl FnOnce() -> R) -> Result<R, NoConfiguration> {
    let guard = PanicHookGuard::silencing::<NoConfiguration>();
    let result = catch_unwind(AssertUnwindSafe(f));
    drop(guard);
    result.map_err(|payload| match payload.downcast::<NoConfiguration>() {
        Ok(_) => NoConfiguration,
        Err(other) => panic::resume_unwind(other),
    })
}

fn native_display_startup_error(action: &str, detail: impl std::fmt::Display) -> anyhow::Error {
    anyhow::anyhow!(
        "native {action} failed: {detail}. {}",
        display_startup_hint()
    )
}

fn swap_interval_warning(detail: impl std::fmt::Display) -> String {
    format!(
        "native OpenGL swap interval setup failed: {detail}. Rendering will continue at the display refresh rate without vsync, so frames may tear."
    )
}

type PanicHook = dyn Fn(&PanicHookInfo<'_>) + Sync + Send + 'static;

/// While alive, panics with one type of payload are not reported; every
/// other goes to the hook that was installed, which is put back on drop.
struct PanicHookGuard {
    previous_hook: Arc<PanicHook>,
}

impl PanicHookGuard {
    fn silencing<Payload: 'static>() -> Self {
        let previous_hook: Arc<PanicHook> = Arc::from(panic::take_hook());
        let reported = Arc::clone(&previous_hook);
        panic::set_hook(Box::new(move |info| {
            if !info.payload().is::<Payload>() {
                reported(info);
            }
        }));
        Self { previous_hook }
    }
}

impl Drop for PanicHookGuard {
    fn drop(&mut self) {
        let previous_hook = Arc::clone(&self.previous_hook);
        panic::set_hook(Box::new(move |info| previous_hook(info)));
    }
}

fn physical_size_to_uvec2(size: PhysicalSize<u32>) -> UVec2 {
    UVec2::new(size.width.max(1), size.height.max(1))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};

    static PANIC_HOOK_TEST_LOCK: Mutex<()> = Mutex::new(());

    /// A hook that counts the panics reported to it, until dropped.
    struct CountingHook {
        reported: Arc<AtomicUsize>,
        previous: Option<Box<PanicHook>>,
    }

    impl CountingHook {
        fn install() -> Self {
            let reported = Arc::new(AtomicUsize::new(0));
            let counted = Arc::clone(&reported);
            let previous = panic::take_hook();
            panic::set_hook(Box::new(move |_| {
                counted.fetch_add(1, Ordering::SeqCst);
            }));
            Self {
                reported,
                previous: Some(previous),
            }
        }

        fn reported(&self) -> usize {
            self.reported.load(Ordering::SeqCst)
        }
    }

    impl Drop for CountingHook {
        fn drop(&mut self) {
            if let Some(previous) = self.previous.take() {
                panic::set_hook(previous);
            }
        }
    }

    #[test]
    fn a_display_with_no_configuration_is_an_error_and_is_not_reported() {
        let _lock = PANIC_HOOK_TEST_LOCK.lock().unwrap();
        let hook = CountingHook::install();

        let none = unless_no_configuration(|| -> () { panic::panic_any(NoConfiguration) });
        assert!(none.is_err());
        assert_eq!(hook.reported(), 0);
        assert!(unless_no_configuration(|| 7).is_ok_and(|value| value == 7));

        // The hook that was there is back, and hears the next panic.
        let visible = catch_unwind(AssertUnwindSafe(|| {
            panic!("visible panic after hook restore");
        }));
        assert!(visible.is_err());
        assert_eq!(hook.reported(), 1);
    }

    /// Any other panic is a defect: it is reported as it would have been
    /// and goes on unwinding with what it carried, so that it cannot be
    /// mistaken for a machine without OpenGL.
    #[test]
    fn another_panic_is_reported_and_goes_on_unwinding() {
        let _lock = PANIC_HOOK_TEST_LOCK.lock().unwrap();
        let hook = CountingHook::install();

        let unwound = catch_unwind(AssertUnwindSafe(|| {
            let _ = unless_no_configuration(|| -> () { panic!("a defect in window creation") });
        }));
        let payload = unwound.expect_err("the panic goes on unwinding");
        assert_eq!(
            payload.downcast_ref::<&str>().copied(),
            Some("a defect in window creation")
        );
        assert_eq!(hook.reported(), 1);
    }

    #[test]
    fn native_display_startup_error_includes_graphical_session_hint() {
        let error = native_display_startup_error("OpenGL context creation", "mock context failure");
        let message = error.to_string();

        assert!(message.contains("native OpenGL context creation failed: mock context failure"));
        assert!(message.contains("graphical desktop session"));
        assert!(message.contains("WAYLAND_DISPLAY="));
        assert!(message.contains("DISPLAY="));
    }

    #[test]
    fn swap_interval_warning_names_frame_pacing_risk() {
        let warning = swap_interval_warning("mock vsync failure");

        assert!(warning.contains("native OpenGL swap interval setup failed: mock vsync failure"));
        assert!(warning.contains("Rendering will continue"));
        assert!(warning.contains("display refresh rate"));
    }
}
