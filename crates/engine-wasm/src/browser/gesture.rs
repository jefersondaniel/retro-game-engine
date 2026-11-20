//! Actions that browsers allow only during a user gesture.
//!
//! Entering fullscreen and opening a file picker need transient user
//! activation, and games ask from their frame callback, which never has it.
//! Such requests wait here, keyed so a repeated request replaces the earlier
//! one, and `BrowserInput` runs them from its key and pointer listeners.
//!
//! Only some events grant activation (the HTML standard's "activation
//! triggering input event"): a key press other than Escape, a mouse button
//! going down, and a touch or pen lifting. A finger touching down does not,
//! so on a phone the actions run when the finger lifts. `BrowserInput` calls
//! [`UserGestures::run`] from exactly those events and says which kind it was.

use std::cell::RefCell;
use std::rc::{Rc, Weak};

type Action = Box<dyn FnOnce()>;

/// The kind of event that granted activation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Activation {
    /// A key press, or a mouse button going down.
    KeyOrMouse,
    /// A finger or pen lifting from the screen.
    Touch,
}

/// Which activations an action waits for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Waits {
    /// The next one of any kind.
    AnyGesture,
    /// The next touch; key presses and mouse buttons leave it waiting.
    Touch,
}

struct Pending {
    key: &'static str,
    waits: Waits,
    /// Asked once for every gesture to come rather than for the next one:
    /// runs after the others of the same gesture.
    standing: bool,
    action: Action,
}

#[derive(Clone, Default)]
pub(crate) struct UserGestures {
    pending: Rc<RefCell<Vec<Pending>>>,
}

/// A handle that doesn't keep the queue alive, for an action that defers
/// itself again: one holding the queue would keep the queue, and what the
/// action holds, alive after the runtime is gone.
#[derive(Clone)]
pub(crate) struct WeakUserGestures {
    pending: Weak<RefCell<Vec<Pending>>>,
}

impl WeakUserGestures {
    pub(crate) fn upgrade(&self) -> Option<UserGestures> {
        self.pending
            .upgrade()
            .map(|pending| UserGestures { pending })
    }
}

impl UserGestures {
    /// Run `action` during the next key or pointer press, replacing a
    /// pending action with the same `key`.
    pub(crate) fn defer(&self, key: &'static str, action: impl FnOnce() + 'static) {
        self.defer_until(key, Waits::AnyGesture, action);
    }

    /// Run `action` during the next activation that `waits` accepts,
    /// replacing a pending action with the same `key`.
    pub(crate) fn defer_until(
        &self,
        key: &'static str,
        waits: Waits,
        action: impl FnOnce() + 'static,
    ) {
        self.push(key, waits, false, action);
    }

    /// As `defer_until`, for an action that defers itself again each time
    /// it runs, a wish standing for every gesture: it runs after what the
    /// game asked of the same gesture.
    pub(crate) fn defer_standing(
        &self,
        key: &'static str,
        waits: Waits,
        action: impl FnOnce() + 'static,
    ) {
        self.push(key, waits, true, action);
    }

    fn push(
        &self,
        key: &'static str,
        waits: Waits,
        standing: bool,
        action: impl FnOnce() + 'static,
    ) {
        let mut pending = self.pending.borrow_mut();
        pending.retain(|pending| pending.key != key);
        pending.push(Pending {
            key,
            waits,
            standing,
            action: Box::new(action),
        });
    }

    pub(crate) fn downgrade(&self) -> WeakUserGestures {
        WeakUserGestures {
            pending: Rc::downgrade(&self.pending),
        }
    }

    pub(crate) fn cancel(&self, key: &'static str) {
        self.pending
            .borrow_mut()
            .retain(|pending| pending.key != key);
    }

    /// Called from the listeners of events that grant activation, where the
    /// browser allows these actions. An action may defer another; that one
    /// waits for the next activation.
    ///
    /// What the game asked of this gesture runs first, in the order it was
    /// asked, then the standing wishes: a gesture's activation can be
    /// consumed once (entering fullscreen does), and a file picker the game
    /// asked for comes before a policy's fullscreen.
    pub(crate) fn run(&self, activation: Activation) {
        let due = {
            let mut pending = self.pending.borrow_mut();
            if pending.is_empty() {
                return;
            }
            let (mut due, waiting): (Vec<_>, Vec<_>) = std::mem::take(&mut *pending)
                .into_iter()
                .partition(|pending| accepts(pending.waits, activation));
            *pending = waiting;
            // Stable: the order of asking holds within each kind.
            due.sort_by_key(|pending| pending.standing);
            due
        };
        for pending in due {
            (pending.action)();
        }
    }
}

fn accepts(waits: Waits, activation: Activation) -> bool {
    match waits {
        Waits::AnyGesture => true,
        Waits::Touch => activation == Activation::Touch,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    fn counter() -> (Rc<Cell<u32>>, impl Fn() -> Action) {
        let count = Rc::new(Cell::new(0));
        let make = {
            let count = Rc::clone(&count);
            move || {
                let count = Rc::clone(&count);
                Box::new(move || count.set(count.get() + 1)) as Action
            }
        };
        (count, make)
    }

    #[test]
    fn an_action_runs_once_at_the_next_gesture_of_any_kind() {
        let gestures = UserGestures::default();
        let (count, action) = counter();
        gestures.defer("fullscreen", action());
        gestures.run(Activation::KeyOrMouse);
        gestures.run(Activation::Touch);
        assert_eq!(count.get(), 1);
    }

    #[test]
    fn a_touch_action_waits_through_keys_and_mouse_buttons() {
        let gestures = UserGestures::default();
        let (count, action) = counter();
        gestures.defer_until("fullscreen", Waits::Touch, action());
        gestures.run(Activation::KeyOrMouse);
        assert_eq!(count.get(), 0);
        gestures.run(Activation::Touch);
        assert_eq!(count.get(), 1);
    }

    #[test]
    fn a_request_replaces_the_pending_one_with_its_key() {
        let gestures = UserGestures::default();
        let (count, action) = counter();
        gestures.defer_until("fullscreen", Waits::Touch, action());
        gestures.defer("fullscreen", action());
        gestures.run(Activation::KeyOrMouse);
        gestures.run(Activation::Touch);
        assert_eq!(count.get(), 1);
    }

    #[test]
    fn what_the_game_asked_runs_before_a_standing_wish_of_the_same_gesture() {
        let gestures = UserGestures::default();
        let order = Rc::new(RefCell::new(Vec::new()));
        let record = |name: &'static str| {
            let order = Rc::clone(&order);
            move || order.borrow_mut().push(name)
        };
        gestures.defer_standing("policy fullscreen", Waits::AnyGesture, record("policy"));
        gestures.defer("picker", record("picker"));
        gestures.run(Activation::KeyOrMouse);
        assert_eq!(*order.borrow(), ["picker", "policy"]);
    }

    #[test]
    fn a_weak_handle_does_not_keep_the_queue_alive() {
        let gestures = UserGestures::default();
        let weak = gestures.downgrade();
        let held = Rc::new(());
        let inside = Rc::clone(&held);
        let again = gestures.downgrade();
        gestures.defer("again", move || {
            let _ = (&inside, again.upgrade());
        });
        assert!(weak.upgrade().is_some());
        drop(gestures);
        assert!(weak.upgrade().is_none());
        assert_eq!(
            Rc::strong_count(&held),
            1,
            "the action and what it held are gone"
        );
    }

    #[test]
    fn a_cancelled_standing_action_lets_go_of_what_it_held_while_the_queue_lives_on() {
        let gestures = UserGestures::default();
        let held = Rc::new(());
        let inside = Rc::clone(&held);
        let weak = gestures.downgrade();
        gestures.defer_until("standing", Waits::Touch, move || {
            let _ = (&inside, weak.upgrade());
        });
        gestures.defer("picker", || {});
        gestures.cancel("standing");
        assert_eq!(Rc::strong_count(&held), 1);
        gestures.run(Activation::Touch);
    }

    #[test]
    fn an_action_deferred_while_running_waits_for_the_next_gesture() {
        let gestures = UserGestures::default();
        let (count, action) = counter();
        let inner = action();
        let again = gestures.clone();
        gestures.defer("first", move || again.defer("second", inner));
        gestures.run(Activation::Touch);
        assert_eq!(count.get(), 0);
        gestures.run(Activation::Touch);
        assert_eq!(count.get(), 1);
    }
}
