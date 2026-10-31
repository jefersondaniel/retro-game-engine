//! Browser fullscreen and cursor state for `HostEffect::SetFullscreen` and
//! `HostEffect::SetCursorVisible`.
//!
//! Browsers grant `requestFullscreen` only during a user gesture, and the
//! game asks from its frame callback, which is never one. Entering is
//! therefore recorded as pending and performed by the next key press or
//! pointer press on the canvas (see `BrowserInput`). Leaving needs no
//! gesture and happens at once. The player can always leave with Escape;
//! the browser does that without telling the game.

use std::cell::Cell;
use std::rc::Rc;

use wasm_bindgen::JsCast;
use web_sys::{HtmlCanvasElement, HtmlElement};

#[derive(Clone)]
pub(crate) struct CanvasFullscreen {
    canvas: HtmlCanvasElement,
    pending_enter: Rc<Cell<bool>>,
}

impl CanvasFullscreen {
    pub(crate) fn new(canvas: &HtmlCanvasElement) -> Self {
        Self {
            canvas: canvas.clone(),
            pending_enter: Rc::new(Cell::new(false)),
        }
    }

    pub(crate) fn set_fullscreen(&self, fullscreen: bool) {
        let Some(document) = web_sys::window().and_then(|window| window.document()) else {
            return;
        };
        let active = document.fullscreen_element().is_some();
        self.pending_enter.set(fullscreen && !active);
        if !fullscreen && active {
            document.exit_fullscreen();
        }
    }

    /// Called from key and pointer listeners, where the browser allows it.
    pub(crate) fn on_user_gesture(&self) {
        if self.pending_enter.replace(false) {
            // A refusal (for example an iframe without `allowfullscreen`)
            // rejects the browser's promise, which the binding drops; the
            // page stays windowed and there is nothing to retry.
            let _ = self.canvas.request_fullscreen();
        }
    }

    pub(crate) fn set_cursor_visible(&self, visible: bool) {
        let html: &HtmlElement = self.canvas.unchecked_ref();
        let _ = html
            .style()
            .set_property("cursor", if visible { "" } else { "none" });
    }
}
