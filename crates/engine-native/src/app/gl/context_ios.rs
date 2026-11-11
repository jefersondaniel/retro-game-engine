//! iOS window and OpenGL ES context ownership (EAGL).
//!
//! glutin has no iOS backend, so this module provides the same
//! `WindowedContext` surface as `context.rs` on top of Apple's EAGL API: an
//! `EAGLContext` (GLES 3.0, falling back to 2.0) renders into a framebuffer
//! whose color renderbuffer is backed by a `CAEAGLLayer` added on top of
//! winit's `UIView`. `swap_buffers` presents that renderbuffer. OpenGL ES is
//! deprecated on iOS but still supported, which keeps one renderer and the
//! iPhone 8 (A11, iOS 16) in reach.
//!
//! Size: the layer covers the whole view, so the drawable size comes from the
//! renderbuffer, not from winit's `inner_size` (the safe area). Touch positions
//! from winit are full-screen physical pixels too, so pointer projection lines
//! up with the drawable.
//!
//! Lifecycle: iOS terminates apps that issue GL commands in the background.
//! `suspend_surface` finishes pending GL work and stops drawing; the context,
//! layer, and every texture stay alive, and `resume_surface` only re-arms
//! drawing. Everything here runs on the main thread, where winit drives the
//! runtime on iOS. Objective-C calls go through `objc2` messages to classes
//! looked up at runtime, so no framework binding crates are needed.

use std::ffi::{c_void, CString};

use engine_core::UVec2;
use engine_gl::LibretroGlContext;
use glow::HasContext;
use objc2::encode::{Encode, Encoding};
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Bool};
use objc2::{class, msg_send, msg_send_id};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::event_loop::ActiveEventLoop;
use winit::platform::ios::WindowAttributesExtIOS;
use winit::window::{Window, WindowAttributes, WindowId};

#[link(name = "OpenGLES", kind = "framework")]
extern "C" {}
#[link(name = "QuartzCore", kind = "framework")]
extern "C" {}

// EAGLRenderingAPI values.
const EAGL_RENDERING_API_GLES3: usize = 3;
const EAGL_RENDERING_API_GLES2: usize = 2;

#[repr(C)]
#[derive(Clone, Copy)]
struct CGPoint {
    x: f64,
    y: f64,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct CGSize {
    width: f64,
    height: f64,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct CGRect {
    origin: CGPoint,
    size: CGSize,
}

// SAFETY: layouts match CoreGraphics' 64-bit CGPoint/CGSize/CGRect.
unsafe impl Encode for CGPoint {
    const ENCODING: Encoding = Encoding::Struct("CGPoint", &[f64::ENCODING, f64::ENCODING]);
}
unsafe impl Encode for CGSize {
    const ENCODING: Encoding = Encoding::Struct("CGSize", &[f64::ENCODING, f64::ENCODING]);
}
unsafe impl Encode for CGRect {
    const ENCODING: Encoding = Encoding::Struct("CGRect", &[CGPoint::ENCODING, CGSize::ENCODING]);
}

pub(crate) struct WindowedContext {
    window: Window,
    view: Retained<AnyObject>,
    layer: Retained<AnyObject>,
    context: Retained<AnyObject>,
    // Second handle on the same GL functions for the framebuffer this module
    // owns; the renderer gets its own `glow::Context`.
    gl: glow::Context,
    framebuffer: glow::NativeFramebuffer,
    color: glow::NativeRenderbuffer,
    size: UVec2,
    active: bool,
}

impl WindowedContext {
    pub(crate) fn window_id(&self) -> WindowId {
        self.window.id()
    }

    pub(crate) fn physical_size(&self) -> UVec2 {
        self.size
    }

    /// Match the layer to the view and reallocate the renderbuffer storage.
    pub(crate) fn resize(&mut self) {
        if let Err(error) = unsafe { self.attach_layer_storage() } {
            eprintln!("native iOS drawable resize failed: {error}");
        }
    }

    /// iOS contexts are EAGL, so there are no EGL fences; GLES 3 contexts
    /// have GL sync objects (ADR 0071).
    pub(crate) fn host_fences(&self) -> Option<Box<dyn engine_glow::HostFences>> {
        None
    }

    pub(crate) fn has_surface(&self) -> bool {
        self.active
    }

    /// Stop drawing before the app goes to the background. Idempotent.
    pub(crate) fn suspend_surface(&mut self) -> anyhow::Result<()> {
        if self.active {
            unsafe { self.gl.finish() };
            self.active = false;
        }
        Ok(())
    }

    /// Re-arm drawing after the app becomes active again. Idempotent.
    pub(crate) fn resume_surface(&mut self) -> anyhow::Result<()> {
        if !self.active {
            make_current(&self.context)?;
            unsafe { self.attach_layer_storage()? };
            self.active = true;
        }
        Ok(())
    }

    pub(crate) fn request_redraw(&self) {
        self.window.request_redraw();
    }

    /// iOS windows always fill the screen.
    pub(crate) fn request_inner_size(&self, _size: UVec2) -> Option<UVec2> {
        Some(self.size)
    }

    /// iOS apps have no window title.
    pub(crate) fn set_title(&self, _title: &str) {}

    /// iOS apps are always fullscreen; the request is ignored.
    pub(crate) fn set_fullscreen(&self, _fullscreen: bool) {}

    /// Touchscreens have no cursor; the request is ignored.
    pub(crate) fn set_cursor_visible(&self, _visible: bool) {}

    /// No software frame limit: the loop draws again once a frame is
    /// presented, and Core Animation paces presentation to the display.
    pub(crate) fn frame_limit(&self) -> Option<std::time::Duration> {
        None
    }

    pub(crate) fn swap_buffers(&self) -> anyhow::Result<()> {
        if !self.active {
            return Ok(());
        }
        unsafe {
            self.gl
                .bind_renderbuffer(glow::RENDERBUFFER, Some(self.color));
            let presented: Bool = msg_send![
                &*self.context,
                presentRenderbuffer: glow::RENDERBUFFER as usize
            ];
            // The renderer draws to whatever framebuffer is bound; keep ours.
            self.gl
                .bind_framebuffer(glow::FRAMEBUFFER, Some(self.framebuffer));
            if !presented.as_bool() {
                anyhow::bail!("native iOS presentRenderbuffer failed");
            }
        }
        Ok(())
    }

    /// Size the layer to the view at the view's scale, back the color
    /// renderbuffer with it, and leave the framebuffer bound for drawing.
    unsafe fn attach_layer_storage(&mut self) -> anyhow::Result<()> {
        let bounds: CGRect = msg_send![&*self.view, bounds];
        let scale: f64 = msg_send![&*self.view, contentScaleFactor];
        let _: () = msg_send![&*self.layer, setContentsScale: scale];
        let _: () = msg_send![&*self.layer, setFrame: bounds];

        self.gl
            .bind_renderbuffer(glow::RENDERBUFFER, Some(self.color));
        let stored: Bool = msg_send![
            &*self.context,
            renderbufferStorage: glow::RENDERBUFFER as usize,
            fromDrawable: &*self.layer
        ];
        if !stored.as_bool() {
            anyhow::bail!("EAGL could not allocate renderbuffer storage from the layer");
        }
        self.gl
            .bind_framebuffer(glow::FRAMEBUFFER, Some(self.framebuffer));
        self.gl.framebuffer_renderbuffer(
            glow::FRAMEBUFFER,
            glow::COLOR_ATTACHMENT0,
            glow::RENDERBUFFER,
            Some(self.color),
        );
        let status = self.gl.check_framebuffer_status(glow::FRAMEBUFFER);
        if status != glow::FRAMEBUFFER_COMPLETE {
            anyhow::bail!("iOS layer framebuffer is incomplete (status 0x{status:x})");
        }
        let width = self
            .gl
            .get_renderbuffer_parameter_i32(glow::RENDERBUFFER, glow::RENDERBUFFER_WIDTH);
        let height = self
            .gl
            .get_renderbuffer_parameter_i32(glow::RENDERBUFFER, glow::RENDERBUFFER_HEIGHT);
        self.size = UVec2::new(width.max(1) as u32, height.max(1) as u32);
        Ok(())
    }
}

impl Drop for WindowedContext {
    fn drop(&mut self) {
        // The renderer's own GL objects are deleted before this runs
        // (`NativeRuntime` field order); release ours, then the context.
        unsafe {
            if make_current(&self.context).is_ok() {
                self.gl.delete_framebuffer(self.framebuffer);
                self.gl.delete_renderbuffer(self.color);
            }
            let _: () = msg_send![&*self.layer, removeFromSuperlayer];
            let _: Bool =
                msg_send![class!(EAGLContext), setCurrentContext: std::ptr::null::<AnyObject>()];
        }
    }
}

pub(crate) fn create_windowed_context(
    event_loop: &ActiveEventLoop,
    title: &str,
    _size: UVec2,
) -> anyhow::Result<(WindowedContext, glow::Context, LibretroGlContext)> {
    let attributes = WindowAttributes::default()
        .with_title(title)
        .with_prefers_status_bar_hidden(true)
        .with_prefers_home_indicator_hidden(true);
    let window = event_loop
        .create_window(attributes)
        .map_err(|error| anyhow::anyhow!("native iOS window creation failed: {error}"))?;
    let view = ui_view(&window)?;
    let (context, context_kind) = create_eagl_context()?;
    make_current(&context)?;

    let layer: Retained<AnyObject> = unsafe { msg_send_id![class!(CAEAGLLayer), layer] };
    unsafe {
        let _: () = msg_send![&*layer, setOpaque: Bool::YES];
        let view_layer: *mut AnyObject = msg_send![&*view, layer];
        let _: () = msg_send![view_layer, addSublayer: &*layer];
    }

    let gl = unsafe { glow::Context::from_loader_function(gl_proc_address) };
    let renderer_gl = unsafe { glow::Context::from_loader_function(gl_proc_address) };
    let (framebuffer, color) = unsafe {
        let framebuffer = gl.create_framebuffer().map_err(anyhow::Error::msg)?;
        let color = gl.create_renderbuffer().map_err(anyhow::Error::msg)?;
        (framebuffer, color)
    };
    let mut windowed = WindowedContext {
        window,
        view,
        layer,
        context,
        gl,
        framebuffer,
        color,
        size: UVec2::ONE,
        active: true,
    };
    unsafe {
        windowed.attach_layer_storage()?;
        renderer_gl.disable(glow::DEPTH_TEST);
        renderer_gl.disable(glow::CULL_FACE);
    }
    Ok((windowed, renderer_gl, context_kind))
}

fn ui_view(window: &Window) -> anyhow::Result<Retained<AnyObject>> {
    let handle = window
        .window_handle()
        .map_err(|error| anyhow::anyhow!("native iOS window handle unavailable: {error}"))?;
    let RawWindowHandle::UiKit(handle) = handle.as_raw() else {
        anyhow::bail!("native iOS window handle is not a UIKit view");
    };
    // SAFETY: winit's view outlives this retain; we hold our own reference.
    unsafe { Retained::retain(handle.ui_view.as_ptr().cast::<AnyObject>()) }
        .ok_or_else(|| anyhow::anyhow!("native iOS window has no UIView"))
}

fn create_eagl_context() -> anyhow::Result<(Retained<AnyObject>, LibretroGlContext)> {
    for (api, kind) in [
        (EAGL_RENDERING_API_GLES3, LibretroGlContext::OpenGlEs3),
        (EAGL_RENDERING_API_GLES2, LibretroGlContext::OpenGlEs2),
    ] {
        let context: Option<Retained<AnyObject>> =
            unsafe { msg_send_id![msg_send_id![class!(EAGLContext), alloc], initWithAPI: api] };
        if let Some(context) = context {
            return Ok((context, kind));
        }
    }
    anyhow::bail!("native iOS OpenGL ES context creation failed for GLES 3.0 and 2.0")
}

fn make_current(context: &Retained<AnyObject>) -> anyhow::Result<()> {
    let ok: Bool = unsafe { msg_send![class!(EAGLContext), setCurrentContext: &**context] };
    if ok.as_bool() {
        Ok(())
    } else {
        anyhow::bail!("native iOS EAGLContext could not be made current")
    }
}

/// OpenGL ES entry points are plain exported symbols of the linked OpenGLES
/// framework.
fn gl_proc_address(name: &str) -> *const c_void {
    let Ok(symbol) = CString::new(name) else {
        return std::ptr::null();
    };
    unsafe { libc::dlsym(libc::RTLD_DEFAULT, symbol.as_ptr()) as *const c_void }
}
