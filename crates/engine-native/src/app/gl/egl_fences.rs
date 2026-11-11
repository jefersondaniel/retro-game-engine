//! EGL fences for GL contexts without GL sync objects (ADR 0071).
//!
//! GLES 2 has no sync objects, but most EGL displays that run it, Android's
//! among them, offer `EGL_KHR_fence_sync`. A fence made through it goes into
//! the current context's command stream, and asking for its status doesn't
//! wait. The renderer uses these only when the context itself has no GL
//! sync objects.

use std::ffi::{c_void, CStr};

use engine_glow::HostFences;
use glutin::display::{AsRawDisplay, Display, GetDisplayExtensions, GlDisplay, RawDisplay};

// From the `EGL_KHR_fence_sync` specification.
const EGL_SYNC_FENCE_KHR: u32 = 0x30F9;
const EGL_SYNC_STATUS_KHR: i32 = 0x30F1;
const EGL_SIGNALED_KHR: i32 = 0x30F2;
const EGL_NONE: i32 = 0x3038;
const EGL_TRUE: u32 = 1;

type CreateSync = unsafe extern "system" fn(*const c_void, u32, *const i32) -> *const c_void;
type DestroySync = unsafe extern "system" fn(*const c_void, *const c_void) -> u32;
type GetSyncAttrib = unsafe extern "system" fn(*const c_void, *const c_void, i32, *mut i32) -> u32;

pub(crate) struct EglFences {
    display: *const c_void,
    create: CreateSync,
    destroy: DestroySync,
    get_attribute: GetSyncAttrib,
}

impl EglFences {
    /// Fences for `display`, when it is an EGL display with
    /// `EGL_KHR_fence_sync` and its functions resolve.
    pub(crate) fn new(display: &Display) -> Option<Self> {
        // Android's displays are only EGL, so these can't fail there.
        #[allow(irrefutable_let_patterns)]
        let Display::Egl(display) = display
        else {
            return None;
        };
        #[allow(irrefutable_let_patterns)]
        let RawDisplay::Egl(raw) = display.raw_display() else {
            return None;
        };
        if raw.is_null() || !display.extensions().contains("EGL_KHR_fence_sync") {
            return None;
        }
        let resolve = |name: &CStr| {
            let address = display.get_proc_address(name);
            (!address.is_null()).then_some(address)
        };
        let create = resolve(c"eglCreateSyncKHR")?;
        let destroy = resolve(c"eglDestroySyncKHR")?;
        let get_attribute = resolve(c"eglGetSyncAttribKHR")?;
        // The addresses are these functions, as the extension defines them.
        unsafe {
            Some(Self {
                display: raw,
                create: std::mem::transmute::<*const c_void, CreateSync>(create),
                destroy: std::mem::transmute::<*const c_void, DestroySync>(destroy),
                get_attribute: std::mem::transmute::<*const c_void, GetSyncAttrib>(get_attribute),
            })
        }
    }
}

impl HostFences for EglFences {
    fn insert(&mut self) -> Option<u64> {
        let attributes = [EGL_NONE];
        // The renderer calls this with its context current, as the fence
        // goes into that context's commands.
        let fence = unsafe { (self.create)(self.display, EGL_SYNC_FENCE_KHR, attributes.as_ptr()) };
        (!fence.is_null()).then_some(fence as usize as u64)
    }

    fn is_signalled(&mut self, fence: u64) -> Option<bool> {
        let mut status = 0;
        let read = unsafe {
            (self.get_attribute)(
                self.display,
                fence as usize as *const c_void,
                EGL_SYNC_STATUS_KHR,
                &mut status,
            )
        };
        (read == EGL_TRUE).then_some(status == EGL_SIGNALED_KHR)
    }

    fn delete(&mut self, fence: u64) {
        unsafe { (self.destroy)(self.display, fence as usize as *const c_void) };
    }
}
