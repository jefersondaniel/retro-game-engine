//! iOS: `UIApplication.idleTimerDisabled`.
//!
//! UIKit requires the main thread, which is where the iOS runtime runs the
//! game. The timer only applies while the app is in the foreground, so nothing
//! is held in the background, and iOS apps never return from the event loop,
//! so there is no exit path to clean up.

use objc2::runtime::{AnyObject, Bool};
use objc2::{class, msg_send};

pub(super) struct ScreenIdle;

impl ScreenIdle {
    pub(super) fn new(_game_title: &str) -> Self {
        Self
    }

    pub(super) fn set(&mut self, on: bool) {
        // SAFETY: called on the main thread, while `UIApplicationMain` runs,
        // with the selectors' documented argument and return types.
        unsafe {
            let app: *mut AnyObject = msg_send![class!(UIApplication), sharedApplication];
            let _: () = msg_send![app, setIdleTimerDisabled: Bool::new(on)];
        }
    }
}
