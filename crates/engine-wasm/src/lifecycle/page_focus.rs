//! Whether the page is focused, for `ctx.focused` (ADR 0037), kept from the
//! events that change it.
//!
//! The answer is what it always was: the page is visible and its document
//! has focus (`!document.hidden && document.hasFocus()`, `page_focused`).
//! Asking takes several calls into JavaScript, each of which costs tens of
//! microseconds on the slowest browsers, so it is asked again only:
//!
//! - at the first frame;
//! - at the frame after a window `focus` or `blur`, a `visibilitychange`, a
//!   `pagehide` or a `pageshow`: the events that come with a change of either
//!   part. The answer is asked again rather than taken from the event, since
//!   a window `blur` also comes when focus moves into a frame inside the
//!   page, where the document keeps focus;
//! - at least every `RECHECK_INTERVAL_MS`, for a change no event reports to
//!   this window, such as the browser window losing focus while a frame
//!   inside the page has it.
//!
//! The same events tell the pad polling that the page may have come back
//! (`event_pending`), so it needs no listeners of its own.

use std::cell::Cell;
use std::rc::Rc;

use wasm_bindgen::JsCast;
use web_sys::EventTarget;

use crate::browser::EventListener;

/// The longest the page goes without asking whether it is focused, in
/// page-clock milliseconds.
const RECHECK_INTERVAL_MS: f64 = 500.0;

/// The window events that can come with a change of focus or visibility.
const WINDOW_EVENTS: [&str; 4] = ["focus", "blur", "pagehide", "pageshow"];
/// The document event that comes with a change of visibility.
const DOCUMENT_EVENT: &str = "visibilitychange";

#[derive(Debug)]
pub(crate) struct PageFocus {
    /// An event that may change the answer came since it was last asked.
    changed: Rc<Cell<bool>>,
    focused: bool,
    /// When it was last asked, on the page clock.
    asked_at_ms: Option<f64>,
}

impl PageFocus {
    pub(crate) fn new() -> Self {
        Self {
            changed: Rc::new(Cell::new(false)),
            focused: true,
            asked_at_ms: None,
        }
    }

    /// Whether a focus or visibility event came since the last `focused`,
    /// which it leaves for `focused` to answer.
    pub(crate) fn event_pending(&self) -> bool {
        self.changed.get()
    }

    /// Whether the page is focused at `now_ms` on the page clock.
    pub(crate) fn focused(&mut self, now_ms: f64) -> bool {
        self.focused_asking(now_ms, crate::browser::page_focused)
    }

    fn focused_asking(&mut self, now_ms: f64, ask: impl FnOnce() -> bool) -> bool {
        let due = self.changed.replace(false)
            || self.asked_at_ms.is_none_or(|asked_at| {
                // Also when the clock went back, as an earlier frame's time
                // can be behind a `performance.now()` read before it.
                let since = now_ms - asked_at;
                !(0.0..RECHECK_INTERVAL_MS).contains(&since)
            });
        if due {
            self.focused = ask();
            self.asked_at_ms = Some(now_ms);
        }
        self.focused
    }

    /// Listens for the events after which the answer is asked again; the
    /// listeners stop when the returned value drops.
    pub(crate) fn listen(&self) -> anyhow::Result<Vec<EventListener>> {
        let mut listeners = Vec::new();
        let Some(window) = web_sys::window() else {
            return Ok(listeners);
        };
        let window_target: EventTarget = window.clone().unchecked_into();
        for name in WINDOW_EVENTS {
            listeners.push(self.mark_changed_on(&window_target, name)?);
        }
        if let Some(document) = window.document() {
            let document_target: EventTarget = document.unchecked_into();
            listeners.push(self.mark_changed_on(&document_target, DOCUMENT_EVENT)?);
        }
        Ok(listeners)
    }

    fn mark_changed_on(
        &self,
        target: &EventTarget,
        name: &'static str,
    ) -> anyhow::Result<EventListener> {
        let changed = Rc::clone(&self.changed);
        EventListener::new(target, name, move |_event| changed.set(true))
    }
}

impl Default for PageFocus {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A page whose answer the test sets, counting how often it is asked.
    struct Page {
        focused: Cell<bool>,
        asked: Cell<u32>,
    }

    impl Page {
        fn new(focused: bool) -> Self {
            Self {
                focused: Cell::new(focused),
                asked: Cell::new(0),
            }
        }

        fn ask(&self) -> bool {
            self.asked.set(self.asked.get() + 1);
            self.focused.get()
        }
    }

    #[test]
    fn the_first_frame_asks() {
        let page = Page::new(false);
        let mut focus = PageFocus::new();
        assert!(!focus.focused_asking(100.0, || page.ask()));
        assert_eq!(page.asked.get(), 1);
    }

    #[test]
    fn frames_without_events_keep_the_answer_until_the_recheck() {
        let page = Page::new(true);
        let mut focus = PageFocus::new();
        assert!(focus.focused_asking(0.0, || page.ask()));
        for frame in 1..31 {
            assert!(focus.focused_asking(f64::from(frame) * 16.0, || page.ask()));
        }
        assert_eq!(page.asked.get(), 1);
        // A change no event reported is found by the recheck.
        page.focused.set(false);
        assert!(!focus.focused_asking(RECHECK_INTERVAL_MS, || page.ask()));
        assert_eq!(page.asked.get(), 2);
    }

    #[test]
    fn an_event_asks_again_at_the_next_frame() {
        let page = Page::new(true);
        let mut focus = PageFocus::new();
        focus.focused_asking(0.0, || page.ask());
        // A blur, then a tab switch away and back: the answer each frame
        // after is the one asked then.
        page.focused.set(false);
        focus.changed.set(true);
        assert!(!focus.focused_asking(16.0, || page.ask()));
        assert!(!focus.focused_asking(32.0, || page.ask()));
        page.focused.set(true);
        focus.changed.set(true);
        assert!(focus.focused_asking(48.0, || page.ask()));
        assert_eq!(page.asked.get(), 3);
    }

    #[test]
    fn an_event_stays_pending_until_the_focus_is_asked() {
        let page = Page::new(true);
        let mut focus = PageFocus::new();
        focus.focused_asking(0.0, || page.ask());
        assert!(!focus.event_pending());
        focus.changed.set(true);
        assert!(focus.event_pending());
        assert!(focus.event_pending(), "looking leaves it");
        focus.focused_asking(16.0, || page.ask());
        assert!(!focus.event_pending());
        assert_eq!(page.asked.get(), 2);
    }

    #[test]
    fn a_clock_that_goes_back_asks_again() {
        let page = Page::new(true);
        let mut focus = PageFocus::new();
        focus.focused_asking(100.0, || page.ask());
        focus.focused_asking(99.0, || page.ask());
        assert_eq!(page.asked.get(), 2);
    }
}
