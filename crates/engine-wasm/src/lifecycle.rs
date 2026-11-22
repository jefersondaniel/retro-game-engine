//! Browser lifecycle listeners and frame-clock helpers for the wasm runtime.
//!
//! The runtime stays browser-owned: RAF continues through normal browser policy,
//! hidden tabs may be throttled by the browser, and this module only releases
//! held inputs plus resets hidden-time `dt` before the next delivered frame.
//! Whether the page is focused is kept in `page_focus.rs`.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use crate::browser::EventListener;
use wasm_bindgen::JsCast;
use web_sys::{Document, Event, EventTarget, HtmlCanvasElement};

use crate::diagnostics::Diagnostics;
use crate::input::BrowserInputLifecycleHandle;

mod page_focus;
pub(crate) use page_focus::PageFocus;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LifecycleEventKind {
    CanvasBlur,
    WindowBlur,
    PageHide,
    DocumentHidden,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct LifecycleAction {
    pub release_inputs: bool,
    pub reset_next_dt: bool,
    pub label: &'static str,
}

pub(crate) fn classify_lifecycle_event(kind: LifecycleEventKind) -> LifecycleAction {
    match kind {
        LifecycleEventKind::CanvasBlur => LifecycleAction {
            release_inputs: true,
            reset_next_dt: false,
            label: "canvas blur",
        },
        LifecycleEventKind::WindowBlur => LifecycleAction {
            release_inputs: true,
            reset_next_dt: false,
            label: "window blur",
        },
        LifecycleEventKind::PageHide => LifecycleAction {
            release_inputs: true,
            reset_next_dt: true,
            label: "pagehide",
        },
        LifecycleEventKind::DocumentHidden => LifecycleAction {
            release_inputs: true,
            reset_next_dt: true,
            label: "document hidden",
        },
    }
}

#[derive(Clone)]
pub(crate) struct FrameClockResetHandle {
    reset_next_dt: Rc<Cell<bool>>,
}

impl FrameClockResetHandle {
    fn reset_next_dt(&self) {
        self.reset_next_dt.set(true);
    }
}

#[derive(Debug)]
pub(crate) struct FrameClock {
    last_timestamp_ms: Option<f64>,
    reset_next_dt: Rc<Cell<bool>>,
    /// Whether the last `advance` was the first frame after the page was
    /// hidden or left (and shown again, or back from the back-forward cache).
    resumed: bool,
}

impl FrameClock {
    pub(crate) fn new() -> Self {
        Self {
            last_timestamp_ms: None,
            reset_next_dt: Rc::new(Cell::new(false)),
            resumed: false,
        }
    }

    pub(crate) fn reset_handle(&self) -> FrameClockResetHandle {
        FrameClockResetHandle {
            reset_next_dt: Rc::clone(&self.reset_next_dt),
        }
    }

    /// Whether this frame is the first since the page was hidden or left.
    pub(crate) fn resumed(&self) -> bool {
        self.resumed
    }

    pub(crate) fn advance(&mut self, timestamp_ms: f64) -> Duration {
        self.resumed = self.reset_next_dt.replace(false);
        if self.resumed {
            self.last_timestamp_ms = Some(timestamp_ms);
            return Duration::ZERO;
        }
        // Capped like every host, so a long main-thread stall does not
        // arrive as one huge step.
        let dt = self
            .last_timestamp_ms
            .map(|last| Duration::from_secs_f64(((timestamp_ms - last) / 1000.0).max(0.0)))
            .unwrap_or(Duration::ZERO)
            .min(engine_core::host::MAX_FRAME_DT);
        self.last_timestamp_ms = Some(timestamp_ms);
        dt
    }
}

impl Default for FrameClock {
    fn default() -> Self {
        Self::new()
    }
}

pub(crate) struct LifecycleListeners {
    _canvas_blur: EventListener,
    _window_blur: Option<EventListener>,
    _pagehide: Option<EventListener>,
    _visibilitychange: Option<EventListener>,
}

pub(crate) fn install_lifecycle_listeners(
    canvas: &HtmlCanvasElement,
    input: BrowserInputLifecycleHandle,
    clock: FrameClockResetHandle,
    diagnostics: Diagnostics,
) -> anyhow::Result<LifecycleListeners> {
    let canvas_target: EventTarget = canvas.clone().unchecked_into();
    let canvas_blur = add_event_listener(
        &canvas_target,
        "blur",
        lifecycle_handler(
            LifecycleEventKind::CanvasBlur,
            input.clone(),
            clock.clone(),
            diagnostics.clone(),
        ),
    )?;

    let mut window_blur = None;
    let mut pagehide = None;
    let mut visibilitychange = None;
    if let Some(window) = web_sys::window() {
        let window_target: EventTarget = window.clone().unchecked_into();
        window_blur = Some(add_event_listener(
            &window_target,
            "blur",
            lifecycle_handler(
                LifecycleEventKind::WindowBlur,
                input.clone(),
                clock.clone(),
                diagnostics.clone(),
            ),
        )?);
        pagehide = Some(add_event_listener(
            &window_target,
            "pagehide",
            lifecycle_handler(
                LifecycleEventKind::PageHide,
                input.clone(),
                clock.clone(),
                diagnostics.clone(),
            ),
        )?);

        if let Some(document) = window.document() {
            visibilitychange = Some(install_visibility_listener(
                document,
                input,
                clock,
                diagnostics,
            )?);
        }
    }

    Ok(LifecycleListeners {
        _canvas_blur: canvas_blur,
        _window_blur: window_blur,
        _pagehide: pagehide,
        _visibilitychange: visibilitychange,
    })
}

fn install_visibility_listener(
    document: Document,
    input: BrowserInputLifecycleHandle,
    clock: FrameClockResetHandle,
    diagnostics: Diagnostics,
) -> anyhow::Result<EventListener> {
    let target: EventTarget = document.clone().unchecked_into();
    add_event_listener(&target, "visibilitychange", move |_event| {
        if document.hidden() {
            apply_lifecycle_action(
                LifecycleEventKind::DocumentHidden,
                &input,
                &clock,
                &diagnostics,
            );
        }
    })
}

fn lifecycle_handler(
    kind: LifecycleEventKind,
    input: BrowserInputLifecycleHandle,
    clock: FrameClockResetHandle,
    diagnostics: Diagnostics,
) -> impl FnMut(Event) {
    move |_event| apply_lifecycle_action(kind, &input, &clock, &diagnostics)
}

fn apply_lifecycle_action(
    kind: LifecycleEventKind,
    input: &BrowserInputLifecycleHandle,
    clock: &FrameClockResetHandle,
    diagnostics: &Diagnostics,
) {
    let action = classify_lifecycle_event(kind);
    if action.release_inputs {
        input.release_held_inputs();
    }
    if action.reset_next_dt {
        clock.reset_next_dt();
    }
    diagnostics.lifecycle_release(action.label, action.reset_next_dt);
}

fn add_event_listener<F>(
    target: &EventTarget,
    event_name: &'static str,
    handler: F,
) -> anyhow::Result<EventListener>
where
    F: 'static + FnMut(Event),
{
    EventListener::new(target, event_name, handler)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_release_only_and_hidden_time_reset_events() {
        assert_eq!(
            classify_lifecycle_event(LifecycleEventKind::CanvasBlur),
            LifecycleAction {
                release_inputs: true,
                reset_next_dt: false,
                label: "canvas blur",
            }
        );
        assert!(classify_lifecycle_event(LifecycleEventKind::WindowBlur).release_inputs);
        assert!(!classify_lifecycle_event(LifecycleEventKind::WindowBlur).reset_next_dt);
        assert!(classify_lifecycle_event(LifecycleEventKind::PageHide).reset_next_dt);
        assert!(classify_lifecycle_event(LifecycleEventKind::DocumentHidden).reset_next_dt);
    }

    #[test]
    fn frame_clock_resets_hidden_time_elapsed_once() {
        let mut clock = FrameClock::new();
        let reset = clock.reset_handle();
        assert_eq!(clock.advance(100.0), Duration::ZERO);
        assert_eq!(clock.advance(250.0), Duration::from_millis(150));

        reset.reset_next_dt();
        assert_eq!(clock.advance(10_000.0), Duration::ZERO);
        assert_eq!(clock.advance(10_016.0), Duration::from_millis(16));
    }

    #[test]
    fn frame_clock_says_which_frame_is_the_first_after_a_hidden_page() {
        let mut clock = FrameClock::new();
        let reset = clock.reset_handle();
        clock.advance(100.0);
        assert!(!clock.resumed());
        reset.reset_next_dt();
        clock.advance(10_000.0);
        assert!(clock.resumed());
        clock.advance(10_016.0);
        assert!(!clock.resumed());
    }

    #[test]
    fn frame_clock_caps_long_stalls() {
        let mut clock = FrameClock::new();
        assert_eq!(clock.advance(100.0), Duration::ZERO);
        assert_eq!(clock.advance(5_100.0), engine_core::host::MAX_FRAME_DT);
    }

    #[test]
    fn frame_clock_clamps_negative_elapsed_to_zero() {
        let mut clock = FrameClock::new();
        assert_eq!(clock.advance(100.0), Duration::ZERO);
        assert_eq!(clock.advance(90.0), Duration::ZERO);
    }
}
