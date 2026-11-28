//! The size of the screen the frontend draws on, asked of EGL (ADR 0100).
//!
//! Libretro has no environment call that reports the screen's size, and the
//! frontend's framebuffer is sized from what the core announced, not from
//! the screen. What the core can see is the frontend's own EGL draw surface:
//! while `retro_run` runs, the frontend's context is current on this thread,
//! and its draw surface is the window or screen the frontend shows the game
//! on. `eglQuerySurface` gives its size.
//!
//! Only on Linux and Android, where frontends make their OpenGL ES (and, on
//! Wayland and some X11 builds, desktop OpenGL) contexts with EGL. The four entry points are looked up once, as a set, and only in an
//! EGL the frontend already loaded: `dlopen` with `RTLD_NOLOAD`, which never
//! loads a library, so a GLX frontend never gets EGL in its process. Should
//! that find no library by its usual name, the entry points are looked up
//! in the process's global scope, which loads nothing either. Each sample
//! asks EGL for the current context, display and draw surface again: a
//! frontend may replace them on a context reset.
//!
//! Anything missing (no EGL, no current context or surface, a failed query)
//! reads as unknown, and `Auto` then draws the logical size. Elsewhere
//! (Windows, macOS, iOS) the probe always reads unknown.
//!
//! What belongs elsewhere: how often to sample and when a new size counts
//! (`screen_watch.rs`), and what the size decides (`output_plan.rs`).

use engine_core::UVec2;

/// Asks the frontend's current EGL draw surface for its size.
pub(crate) struct ScreenProbe {
    /// `None` until the first sample; then the entry points, or `None` when
    /// the process has no EGL to ask.
    #[cfg(any(target_os = "linux", target_os = "android"))]
    query: Option<Option<egl::SurfaceQuery>>,
}

impl ScreenProbe {
    pub(crate) fn new() -> Self {
        Self {
            #[cfg(any(target_os = "linux", target_os = "android"))]
            query: None,
        }
    }

    /// The size of the frontend's draw surface, or `None` when it cannot be
    /// known. Call only from `retro_run`, on the frontend's thread, where
    /// its context is current. Makes no allocation.
    #[cfg(any(target_os = "linux", target_os = "android"))]
    pub(crate) fn sample(&mut self) -> Option<UVec2> {
        self.query
            .get_or_insert_with(egl::SurfaceQuery::resolve)
            .as_ref()?
            .draw_surface_size()
    }

    #[cfg(not(any(target_os = "linux", target_os = "android")))]
    pub(crate) fn sample(&mut self) -> Option<UVec2> {
        None
    }
}

#[cfg(any(target_os = "linux", target_os = "android"))]
mod egl {
    use engine_core::{uvec2, UVec2};
    use std::ffi::{c_void, CStr};

    // From `EGL/egl.h`, EGL 1.4.
    const EGL_TRUE: u32 = 1;
    const EGL_HEIGHT: i32 = 0x3056;
    const EGL_WIDTH: i32 = 0x3057;
    const EGL_DRAW: i32 = 0x3059;

    /// Where the frontend's EGL may be, by the names Linux distributions and
    /// Android give it.
    const LIBRARY_NAMES: [&CStr; 2] = [c"libEGL.so.1", c"libEGL.so"];

    type GetCurrentContext = unsafe extern "C" fn() -> *mut c_void;
    type GetCurrentDisplay = unsafe extern "C" fn() -> *mut c_void;
    type GetCurrentSurface = unsafe extern "C" fn(read_or_draw: i32) -> *mut c_void;
    type QuerySurface = unsafe extern "C" fn(
        display: *mut c_void,
        surface: *mut c_void,
        attribute: i32,
        value: *mut i32,
    ) -> u32;

    /// The four EGL entry points a sample needs, all from one library.
    pub(super) struct SurfaceQuery {
        get_current_context: GetCurrentContext,
        get_current_display: GetCurrentDisplay,
        get_current_surface: GetCurrentSurface,
        query_surface: QuerySurface,
    }

    impl SurfaceQuery {
        /// The entry points of an EGL the frontend already loaded, or `None`.
        pub(super) fn resolve() -> Option<Self> {
            for name in LIBRARY_NAMES {
                // SAFETY: `name` is NUL-terminated. `RTLD_NOLOAD` only returns
                // a library already in the process, adding a reference to it
                // that is never dropped: the entry points stay valid for as
                // long as the core runs, whatever the frontend unloads.
                let library =
                    unsafe { libc::dlopen(name.as_ptr(), libc::RTLD_LAZY | libc::RTLD_NOLOAD) };
                if library.is_null() {
                    continue;
                }
                // SAFETY: `library` is a handle `dlopen` just returned.
                if let Some(query) = unsafe { Self::from_library(library) } {
                    return Some(query);
                }
            }
            // A frontend whose EGL has another name, linked into its global
            // scope; `RTLD_DEFAULT` is not null on 32-bit Android.
            // SAFETY: `RTLD_DEFAULT` is the platform's own pseudo-handle.
            unsafe { Self::from_library(libc::RTLD_DEFAULT) }
        }

        /// # Safety
        /// `library` is a handle from `dlopen`, or `RTLD_DEFAULT`.
        unsafe fn from_library(library: *mut c_void) -> Option<Self> {
            // SAFETY: the caller's handle; each name is NUL-terminated. The
            // symbols are cast to their prototypes in `EGL/egl.h`, whose
            // calling convention is the C one on Linux and Android.
            unsafe {
                let symbol = |name: &CStr| {
                    let address = libc::dlsym(library, name.as_ptr());
                    (!address.is_null()).then_some(address)
                };
                Some(Self {
                    get_current_context: std::mem::transmute::<*mut c_void, GetCurrentContext>(
                        symbol(c"eglGetCurrentContext")?,
                    ),
                    get_current_display: std::mem::transmute::<*mut c_void, GetCurrentDisplay>(
                        symbol(c"eglGetCurrentDisplay")?,
                    ),
                    get_current_surface: std::mem::transmute::<*mut c_void, GetCurrentSurface>(
                        symbol(c"eglGetCurrentSurface")?,
                    ),
                    query_surface: std::mem::transmute::<*mut c_void, QuerySurface>(symbol(
                        c"eglQuerySurface",
                    )?),
                })
            }
        }

        /// The size of the current draw surface, when this thread has a
        /// current context with one.
        pub(super) fn draw_surface_size(&self) -> Option<UVec2> {
            // SAFETY: entry points of a loaded EGL, called with the arguments
            // `EGL/egl.h` gives them; the handles come from EGL itself on
            // this thread, and the out-parameters live through the calls.
            unsafe {
                if (self.get_current_context)().is_null() {
                    return None;
                }
                let display = (self.get_current_display)();
                let surface = (self.get_current_surface)(EGL_DRAW);
                if display.is_null() || surface.is_null() {
                    return None;
                }
                let (mut width, mut height) = (0, 0);
                let queried = (self.query_surface)(display, surface, EGL_WIDTH, &mut width)
                    == EGL_TRUE
                    && (self.query_surface)(display, surface, EGL_HEIGHT, &mut height) == EGL_TRUE;
                let width = u32::try_from(width).ok()?;
                let height = u32::try_from(height).ok()?;
                queried.then_some(uvec2(width, height))
            }
        }
    }
}
