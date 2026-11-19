//! Browser fullscreen and cursor state for `HostEffect::SetFullscreen` and
//! `HostEffect::SetCursorVisible`, and the page's fullscreen on touch.
//!
//! Browsers grant `requestFullscreen` only during a user gesture, and the
//! game asks from its frame callback, which is never one. Entering waits in
//! `UserGestures` for the next key press, mouse press or touch on the canvas.
//! Leaving needs no gesture and happens at once. The player can always leave
//! with Escape; the browser does that without telling the game.
//!
//! A page can ask to be fullscreen on a touchscreen, as an Android or iOS app
//! always is, with `<meta name="rge-fullscreen" content="touch">` (ADR 0080).
//! Then each touch on the canvas while the page is windowed enters
//! fullscreen: the first one, and the first after the player leaves (with
//! Android's back gesture, say). Keys and mouse presses don't, so the same
//! page stays windowed on a desktop. Where the browser has no element
//! fullscreen (Safari on an iPhone) the touch does nothing. A game's
//! `SetFullscreen(false)` leaves it until the next touch.

use wasm_bindgen::JsCast;
use web_sys::{HtmlCanvasElement, HtmlElement};

use super::{page_setting, UserGestures, Waits};

const ENTER_FULLSCREEN: &str = "fullscreen";
/// The page's own request, keyed apart from the game's so neither replaces
/// or cancels the other.
const ENTER_FULLSCREEN_ON_TOUCH: &str = "fullscreen-on-touch";

/// The `<meta>` name of the page's fullscreen setting.
const PAGE_FULLSCREEN_SETTING: &str = "rge-fullscreen";
/// Its value that enters fullscreen at every touch on a windowed page.
const FULLSCREEN_ON_TOUCH: &str = "touch";

#[derive(Clone)]
pub(crate) struct CanvasFullscreen {
    canvas: HtmlCanvasElement,
    gestures: UserGestures,
}

impl CanvasFullscreen {
    pub(crate) fn new(canvas: &HtmlCanvasElement, gestures: UserGestures) -> Self {
        let canvas = canvas.clone();
        match page_setting(PAGE_FULLSCREEN_SETTING).as_deref() {
            None => {}
            Some(FULLSCREEN_ON_TOUCH) => enter_at_every_touch(canvas.clone(), &gestures),
            Some(other) => engine_core::log::warn!(
                "<meta name=\"{PAGE_FULLSCREEN_SETTING}\"> is {other:?}; the only value is \
                 {FULLSCREEN_ON_TOUCH:?}, so the page enters fullscreen only when the game asks"
            ),
        }
        Self { canvas, gestures }
    }

    pub(crate) fn set_fullscreen(&self, fullscreen: bool) {
        let Some(document) = web_sys::window().and_then(|window| window.document()) else {
            return;
        };
        let active = document.fullscreen_element().is_some();
        if fullscreen && !active {
            let canvas = self.canvas.clone();
            // A refusal (for example an iframe without `allowfullscreen`)
            // rejects the browser's promise, which the binding drops; the
            // page stays windowed and there is nothing to retry.
            self.gestures.defer(ENTER_FULLSCREEN, move || {
                let _ = canvas.request_fullscreen();
            });
        } else {
            self.gestures.cancel(ENTER_FULLSCREEN);
        }
        if !fullscreen && active {
            document.exit_fullscreen();
        }
    }

    pub(crate) fn set_cursor_visible(&self, visible: bool) {
        let html: &HtmlElement = self.canvas.unchecked_ref();
        let _ = html
            .style()
            .set_property("cursor", if visible { "" } else { "none" });
    }
}

/// Waits for the next touch, enters fullscreen then if the page is
/// windowed, and waits again: a refused request and the player leaving are
/// both answered at the touch after.
fn enter_at_every_touch(canvas: HtmlCanvasElement, gestures: &UserGestures) {
    let again = gestures.clone();
    gestures.defer_until(ENTER_FULLSCREEN_ON_TOUCH, Waits::Touch, move || {
        let windowed = web_sys::window()
            .and_then(|window| window.document())
            .is_some_and(|document| document.fullscreen_element().is_none());
        if windowed {
            // Safari on an iPhone has no `requestFullscreen` on elements: the
            // call throws, and the page stays as it is.
            let _ = canvas.request_fullscreen();
        }
        enter_at_every_touch(canvas, &again);
    });
}
