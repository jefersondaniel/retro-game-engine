//! The page's `Window`, `Performance` and `Navigator`, looked up once.
//!
//! `web_sys::window()` clones the global object and asks JavaScript whether it
//! is a `Window`, and the `performance` and `navigator` getters are one more
//! call into JavaScript each. On the slowest browsers the host runs in (a
//! 1 GHz in-order 32-bit ARM core) such calls cost tens of microseconds
//! (`isContextLost()` was measured at about 38 on a TV stick), and the frame
//! loop needs these objects several times a frame. None of them changes while the page lives, so each is read the
//! first time it is needed and kept for the life of the thread.
//!
//! Per-frame code reaches the window through `with_window` and the clock
//! through `now_ms`; startup code may keep calling `web_sys::window()`. In a
//! Web Worker there is no window: everything here is `None`, as
//! `web_sys::window()` was.

use web_sys::{Navigator, Performance, Window};

struct PageObjects {
    window: Window,
    performance: Option<Performance>,
    navigator: Navigator,
}

impl PageObjects {
    fn find() -> Option<Self> {
        let window = web_sys::window()?;
        Some(Self {
            performance: window.performance(),
            navigator: window.navigator(),
            window,
        })
    }
}

thread_local! {
    static PAGE: Option<PageObjects> = PageObjects::find();
}

/// Runs `action` with the page's window; `None` without one.
pub(crate) fn with_window<R>(action: impl FnOnce(&Window) -> R) -> Option<R> {
    PAGE.with(|page| page.as_ref().map(|page| action(&page.window)))
}

/// Runs `action` with the page's navigator; `None` without a window.
pub(crate) fn with_navigator<R>(action: impl FnOnce(&Navigator) -> R) -> Option<R> {
    PAGE.with(|page| page.as_ref().map(|page| action(&page.navigator)))
}

/// Monotonic milliseconds from `performance.now()`; `0.0` when unavailable.
/// `std::time::Instant` panics on `wasm32-unknown-unknown`.
pub(crate) fn now_ms() -> f64 {
    PAGE.with(|page| {
        page.as_ref()
            .and_then(|page| page.performance.as_ref())
            .map_or(0.0, Performance::now)
    })
}
