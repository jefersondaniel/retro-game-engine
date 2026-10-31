//! Browser fullscreen and cursor state for `HostEffect::SetFullscreen` and
//! `HostEffect::SetCursorVisible`.
//!
//! Browsers grant `requestFullscreen` only during a user gesture, and the
//! game asks from its frame callback, which is never one. Entering waits in
//! `UserGestures` for the next key press or pointer press on the canvas.
//! Leaving needs no gesture and happens at once. The player can always leave
//! with Escape; the browser does that without telling the game.

use wasm_bindgen::JsCast;
use web_sys::{HtmlCanvasElement, HtmlElement};

use super::UserGestures;

const ENTER_FULLSCREEN: &str = "fullscreen";

#[derive(Clone)]
pub(crate) struct CanvasFullscreen {
    canvas: HtmlCanvasElement,
    gestures: UserGestures,
}

impl CanvasFullscreen {
    pub(crate) fn new(canvas: &HtmlCanvasElement, gestures: UserGestures) -> Self {
        Self {
            canvas: canvas.clone(),
            gestures,
        }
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
