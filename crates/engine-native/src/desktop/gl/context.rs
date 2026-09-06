//! Desktop window and OpenGL context ownership.
//!
//! The runtime owns one current GL context for one winit window. Surface
//! creation and resizing stay here so the frame loop can treat the drawable as
//! the already-current default framebuffer.

use std::ffi::CString;
use std::num::NonZeroU32;
use std::panic::{self, catch_unwind, AssertUnwindSafe, PanicHookInfo};
use std::thread;

use engine_core::UVec2;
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
use winit::dpi::PhysicalSize;
use winit::event_loop::ActiveEventLoop;
use winit::window::{Window, WindowAttributes, WindowId};

use super::super::diagnostics::display_startup_hint;

pub(crate) struct WindowedContext {
    window: Window,
    surface: Surface<WindowSurface>,
    context: PossiblyCurrentContext,
}

impl WindowedContext {
    pub(crate) fn window_id(&self) -> WindowId {
        self.window.id()
    }

    pub(crate) fn physical_size(&self) -> UVec2 {
        physical_size_to_uvec2(self.window.inner_size())
    }

    pub(crate) fn resize(&self) {
        self.window.resize_surface(&self.surface, &self.context);
    }

    pub(crate) fn request_redraw(&self) {
        self.window.request_redraw();
    }

    pub(crate) fn request_inner_size(&self, size: UVec2) -> Option<UVec2> {
        self.window
            .request_inner_size(PhysicalSize::new(size.x.max(1), size.y.max(1)))
            .map(physical_size_to_uvec2)
    }

    pub(crate) fn set_title(&self, title: &str) {
        self.window.set_title(title);
    }

    pub(crate) fn swap_buffers(&self) -> anyhow::Result<()> {
        self.surface
            .swap_buffers(&self.context)
            .map_err(|error| anyhow::anyhow!("native OpenGL swap buffers failed: {error}"))
    }
}

pub(crate) fn create_windowed_context(
    event_loop: &ActiveEventLoop,
    title: &str,
    size: UVec2,
) -> anyhow::Result<(WindowedContext, glow::Context)> {
    let window_attributes = WindowAttributes::default()
        .with_title(title)
        .with_inner_size(PhysicalSize::new(size.x.max(1), size.y.max(1)));
    let template = ConfigTemplateBuilder::new()
        .with_alpha_size(8)
        .with_transparency(false);
    let display_build = with_suppressed_config_picker_panic(|| {
        DisplayBuilder::new()
            .with_window_attributes(Some(window_attributes))
            .build(event_loop, template, choose_config)
    })
    .map_err(|_| {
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
    let context_attributes = ContextAttributesBuilder::new()
        .with_context_api(ContextApi::OpenGl(Some(Version::new(2, 1))))
        .with_profile(GlProfile::Compatibility)
        .build(Some(raw_window_handle));

    let not_current = unsafe {
        display
            .create_context(&config, &context_attributes)
            .map_err(|error| native_display_startup_error("OpenGL context creation", error))?
    };
    let surface_attributes = window
        .build_surface_attributes(SurfaceAttributesBuilder::<WindowSurface>::new())
        .map_err(|error| native_display_startup_error("window surface attributes", error))?;
    let surface = unsafe {
        display
            .create_window_surface(&config, &surface_attributes)
            .map_err(|error| native_display_startup_error("window surface creation", error))?
    };
    let context = not_current
        .make_current(&surface)
        .map_err(|error| native_display_startup_error("OpenGL context activation", error))?;
    if let Some(interval) = NonZeroU32::new(1) {
        if let Err(error) = surface.set_swap_interval(&context, SwapInterval::Wait(interval)) {
            eprintln!("{}", swap_interval_warning(error));
        }
    }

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
            surface,
            context,
        },
        gl,
    ))
}

fn choose_config(configs: Box<dyn Iterator<Item = Config> + '_>) -> Config {
    configs
        .min_by_key(|config| {
            let alpha_bonus = i32::from(config.supports_transparency().unwrap_or(false));
            (config.num_samples() as i32, -alpha_bonus)
        })
        .expect("glutin provided no native OpenGL configurations")
}

fn with_suppressed_config_picker_panic<R>(f: impl FnOnce() -> R) -> thread::Result<R> {
    let guard = PanicHookGuard::replace(Box::new(|_| {}));
    let result = catch_unwind(AssertUnwindSafe(f));
    drop(guard);
    result
}

fn native_display_startup_error(action: &str, detail: impl std::fmt::Display) -> anyhow::Error {
    anyhow::anyhow!(
        "native {action} failed: {detail}. {}",
        display_startup_hint()
    )
}

fn swap_interval_warning(detail: impl std::fmt::Display) -> String {
    format!(
        "native OpenGL swap interval setup failed: {detail}. Rendering will continue, but frame pacing may not be synchronized to display refresh."
    )
}

struct PanicHookGuard {
    previous_hook: Option<Box<dyn Fn(&PanicHookInfo<'_>) + Sync + Send + 'static>>,
}

impl PanicHookGuard {
    fn replace(hook: Box<dyn Fn(&PanicHookInfo<'_>) + Sync + Send + 'static>) -> Self {
        let previous_hook = panic::take_hook();
        panic::set_hook(hook);
        Self {
            previous_hook: Some(previous_hook),
        }
    }
}

impl Drop for PanicHookGuard {
    fn drop(&mut self) {
        if let Some(previous_hook) = self.previous_hook.take() {
            panic::set_hook(previous_hook);
        }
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

    #[test]
    fn suppressed_config_picker_panic_restores_previous_hook_after_catch() {
        let _lock = PANIC_HOOK_TEST_LOCK.lock().unwrap();
        let observed = Arc::new(AtomicUsize::new(0));
        let observed_by_hook = Arc::clone(&observed);
        let _restore = PanicHookGuard::replace(Box::new(move |_| {
            observed_by_hook.fetch_add(1, Ordering::SeqCst);
        }));

        let suppressed = with_suppressed_config_picker_panic(|| -> () {
            panic!("suppressed config picker panic");
        });

        assert!(suppressed.is_err());
        assert_eq!(observed.load(Ordering::SeqCst), 0);

        let visible = catch_unwind(AssertUnwindSafe(|| {
            panic!("visible panic after hook restore");
        }));

        assert!(visible.is_err());
        assert_eq!(observed.load(Ordering::SeqCst), 1);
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
        assert!(warning.contains("frame pacing"));
    }
}
