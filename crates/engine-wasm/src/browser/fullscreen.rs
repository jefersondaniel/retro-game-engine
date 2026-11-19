//! Browser fullscreen and cursor state for `HostEffect::SetFullscreen` and
//! `HostEffect::SetCursorVisible`, and the page's fullscreen on touch.
//!
//! Browsers grant `requestFullscreen` only during a user gesture, and the
//! game asks from its frame callback, which is never one. Entering waits in
//! `UserGestures` for the next key press, mouse press or touch on the canvas.
//! Leaving needs no gesture and happens at once. The player can always leave
//! with Escape; the browser does that without telling the game.
//!
//! A game can ask to be fullscreen on a touchscreen, as an Android or iOS app
//! always is, with `GameConfig::fullscreen = FullscreenPolicy::OnTouchscreens`
//! (ADR 0080). Then each touch on the canvas while the page is windowed
//! enters fullscreen: the first one, and the first after the player leaves
//! (with Android's back gesture, say). Keys and mouse presses don't, so the
//! same game stays windowed on a desktop. Where the browser has no element
//! fullscreen (Safari on an iPhone) the touch does nothing. A game's
//! `SetFullscreen(false)` leaves it until the next touch.

use wasm_bindgen::JsCast;
use web_sys::{HtmlCanvasElement, HtmlElement};

use js_sys::Reflect;

use engine_core::FullscreenPolicy;

use super::{UserGestures, Waits, WeakUserGestures};

const ENTER_FULLSCREEN: &str = "fullscreen";
/// The standing request of `FullscreenPolicy::OnTouchscreens`, keyed apart
/// from `SetFullscreen`'s so neither replaces or cancels the other.
const ENTER_FULLSCREEN_ON_TOUCH: &str = "fullscreen-on-touch";

/// One per runtime: dropping it takes back its requests from the gesture
/// queue, which something else may still hold (a file picker that waits,
/// say), so the canvas they hold goes with the runtime.
pub(crate) struct CanvasFullscreen {
    canvas: HtmlCanvasElement,
    gestures: UserGestures,
}

impl CanvasFullscreen {
    pub(crate) fn new(
        canvas: &HtmlCanvasElement,
        gestures: UserGestures,
        policy: FullscreenPolicy,
    ) -> Self {
        let canvas = canvas.clone();
        match policy {
            FullscreenPolicy::WhenAsked => {}
            FullscreenPolicy::OnTouchscreens => {
                enter_at_every_touch(canvas.clone(), gestures.downgrade())
            }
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

impl Drop for CanvasFullscreen {
    fn drop(&mut self) {
        self.gestures.cancel(ENTER_FULLSCREEN);
        self.gestures.cancel(ENTER_FULLSCREEN_ON_TOUCH);
    }
}

/// Waits for the next touch, enters fullscreen then if the page is
/// windowed, and waits again: a refused request and the player leaving are
/// both answered at the touch after. It runs after what the game asked of the
/// same touch (`UserGestures::run`), and leaves the touch alone when that
/// consumed its activation, a file picker opening say, so as not to take its
/// place. The queue is held weakly: the action lives in it.
fn enter_at_every_touch(canvas: HtmlCanvasElement, gestures: WeakUserGestures) {
    let Some(queue) = gestures.upgrade() else {
        return;
    };
    queue.defer_until(ENTER_FULLSCREEN_ON_TOUCH, Waits::Touch, move || {
        let windowed = web_sys::window()
            .and_then(|window| window.document())
            .is_some_and(|document| document.fullscreen_element().is_none());
        if windowed && activation_unused() {
            // Safari on an iPhone has no `requestFullscreen` on elements: the
            // call throws, and the page stays as it is.
            let _ = canvas.request_fullscreen();
        }
        enter_at_every_touch(canvas, gestures);
    });
}

/// `navigator.userActivation.isActive`: whether this gesture's activation is
/// still there to be used. True in a browser without the API (before Chrome
/// 72, Firefox 120, Safari 16.4), where the request is simply made.
fn activation_unused() -> bool {
    let Some(window) = web_sys::window() else {
        return false;
    };
    let navigator = window.navigator();
    let Ok(user_activation) = Reflect::get(&navigator, &"userActivation".into()) else {
        return true;
    };
    if user_activation.is_undefined() {
        return true;
    }
    Reflect::get(&user_activation, &"isActive".into())
        .map(|active| active.as_bool().unwrap_or(true))
        .unwrap_or(true)
}
