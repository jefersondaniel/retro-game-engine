//! Actions that browsers allow only during a user gesture.
//!
//! Entering fullscreen and opening a file picker need transient user
//! activation, and games ask from their frame callback, which never has it.
//! Such requests wait here, keyed so a repeated request replaces the earlier
//! one, and `BrowserInput` runs them from its key and pointer listeners.

use std::cell::RefCell;
use std::rc::Rc;

type Action = Box<dyn FnOnce()>;

#[derive(Clone, Default)]
pub(crate) struct UserGestures {
    pending: Rc<RefCell<Vec<(&'static str, Action)>>>,
}

impl UserGestures {
    /// Run `action` during the next key or pointer press, replacing a
    /// pending action with the same `key`.
    pub(crate) fn defer(&self, key: &'static str, action: impl FnOnce() + 'static) {
        let mut pending = self.pending.borrow_mut();
        pending.retain(|(pending_key, _)| *pending_key != key);
        pending.push((key, Box::new(action)));
    }

    pub(crate) fn cancel(&self, key: &'static str) {
        self.pending
            .borrow_mut()
            .retain(|(pending_key, _)| *pending_key != key);
    }

    /// Called from key and pointer listeners, where the browser allows it.
    pub(crate) fn run(&self) {
        let actions = std::mem::take(&mut *self.pending.borrow_mut());
        for (_, action) in actions {
            action();
        }
    }
}
