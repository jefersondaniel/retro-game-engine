//! Real browser WebGL context loss and restoration.
//!
//! `ContextLossListeners` subscribe to the canvas `webglcontextlost` and
//! `webglcontextrestored` events. The lost handler calls `preventDefault()`,
//! which browsers require before they will ever restore the context. Handlers
//! only set flags; `ContextLossTracker` turns those flags plus
//! `isContextLost()` into one transition per runtime tick, so all GPU work
//! happens on the runtime's own schedule rather than inside DOM callbacks.
//!
//! `BrowserGl` acts on the transitions: it abandons every WebGL handle on
//! loss without calling the API, and rebuilds program and buffers on restore.
//! Texture re-uploads then follow the shared residency budget (ADR 0020).

use std::cell::Cell;
use std::rc::Rc;

use wasm_bindgen::JsCast;
use web_sys::{EventTarget, HtmlCanvasElement};

use crate::browser::EventListener;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ContextTransition {
    None,
    /// The context became unusable; no WebGL calls until it is restored.
    Lost,
    /// The browser restored the context; GPU objects must be recreated.
    Restored,
}

#[derive(Debug, Default)]
struct ContextEventFlags {
    lost: Cell<bool>,
    restored: Cell<bool>,
}

pub(super) struct ContextLossListeners {
    flags: Rc<ContextEventFlags>,
    _lost: EventListener,
    _restored: EventListener,
}

impl ContextLossListeners {
    pub(super) fn install(canvas: &HtmlCanvasElement) -> anyhow::Result<Self> {
        let target: EventTarget = canvas.clone().unchecked_into();
        let flags = Rc::new(ContextEventFlags::default());
        let lost_flags = Rc::clone(&flags);
        let lost = EventListener::new(&target, "webglcontextlost", move |event| {
            event.prevent_default();
            lost_flags.lost.set(true);
        })?;
        let restored_flags = Rc::clone(&flags);
        let restored = EventListener::new(&target, "webglcontextrestored", move |_| {
            restored_flags.restored.set(true);
        })?;
        Ok(Self {
            flags,
            _lost: lost,
            _restored: restored,
        })
    }

    pub(super) fn take_events(&self) -> ContextEvents {
        ContextEvents {
            lost: self.flags.lost.replace(false),
            restored: self.flags.restored.replace(false),
        }
    }
}

/// Events delivered since the previous poll.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct ContextEvents {
    pub(super) lost: bool,
    pub(super) restored: bool,
}

#[derive(Debug, Default)]
pub(super) struct ContextLossTracker {
    lost: bool,
}

impl ContextLossTracker {
    pub(super) fn is_lost(&self) -> bool {
        self.lost
    }

    /// Record that a rebuild failed because the context was lost again.
    pub(super) fn mark_lost(&mut self) {
        self.lost = true;
    }

    /// `context_reports_lost` is `isContextLost()` at poll time. It catches a
    /// loss before its event is dispatched and keeps a stale `restored` event
    /// from reviving a context that was lost again.
    pub(super) fn observe(
        &mut self,
        events: ContextEvents,
        context_reports_lost: bool,
    ) -> ContextTransition {
        if context_reports_lost {
            return if self.lost {
                ContextTransition::None
            } else {
                self.lost = true;
                ContextTransition::Lost
            };
        }
        // Lost and restored between two polls still invalidated every handle.
        if self.lost || events.lost {
            if events.restored {
                self.lost = false;
                return ContextTransition::Restored;
            }
            if !self.lost {
                self.lost = true;
                return ContextTransition::Lost;
            }
        }
        ContextTransition::None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NO_EVENTS: ContextEvents = ContextEvents {
        lost: false,
        restored: false,
    };
    const LOST: ContextEvents = ContextEvents {
        lost: true,
        restored: false,
    };
    const RESTORED: ContextEvents = ContextEvents {
        lost: false,
        restored: true,
    };

    #[test]
    fn live_context_without_events_stays_live() {
        let mut tracker = ContextLossTracker::default();
        assert_eq!(tracker.observe(NO_EVENTS, false), ContextTransition::None);
        assert!(!tracker.is_lost());
    }

    #[test]
    fn loss_then_restore_reports_each_transition_once() {
        let mut tracker = ContextLossTracker::default();
        assert_eq!(tracker.observe(LOST, true), ContextTransition::Lost);
        assert_eq!(tracker.observe(NO_EVENTS, true), ContextTransition::None);
        assert!(tracker.is_lost());
        assert_eq!(
            tracker.observe(RESTORED, false),
            ContextTransition::Restored
        );
        assert!(!tracker.is_lost());
        assert_eq!(tracker.observe(NO_EVENTS, false), ContextTransition::None);
    }

    #[test]
    fn loss_is_detected_before_its_event_arrives() {
        let mut tracker = ContextLossTracker::default();
        assert_eq!(tracker.observe(NO_EVENTS, true), ContextTransition::Lost);
        assert_eq!(tracker.observe(LOST, true), ContextTransition::None);
    }

    #[test]
    fn loss_and_restore_between_polls_still_rebuilds() {
        let mut tracker = ContextLossTracker::default();
        let both = ContextEvents {
            lost: true,
            restored: true,
        };
        assert_eq!(tracker.observe(both, false), ContextTransition::Restored);
        assert!(!tracker.is_lost());
    }

    #[test]
    fn stale_restore_does_not_revive_a_context_that_is_lost_again() {
        let mut tracker = ContextLossTracker::default();
        tracker.observe(LOST, true);
        let both = ContextEvents {
            lost: true,
            restored: true,
        };
        assert_eq!(tracker.observe(both, true), ContextTransition::None);
        assert!(tracker.is_lost());
    }

    #[test]
    fn spurious_restore_on_a_live_context_is_ignored() {
        let mut tracker = ContextLossTracker::default();
        assert_eq!(tracker.observe(RESTORED, false), ContextTransition::None);
    }

    #[test]
    fn failed_rebuild_can_return_to_lost() {
        let mut tracker = ContextLossTracker::default();
        tracker.observe(LOST, true);
        tracker.observe(RESTORED, false);
        tracker.mark_lost();
        assert!(tracker.is_lost());
        assert_eq!(
            tracker.observe(RESTORED, false),
            ContextTransition::Restored
        );
    }
}
