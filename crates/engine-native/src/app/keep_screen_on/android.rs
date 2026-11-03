//! Android: `FLAG_KEEP_SCREEN_ON` on the activity's window.
//!
//! The flag needs no permission, stays on the window across pause and resume,
//! and only counts while the window is visible, so the app holds nothing in
//! the background. `set_window_flags` posts to the activity's main thread and
//! may be called from the game thread. Nothing clears it on exit: the window
//! goes away with the activity.

use winit::platform::android::activity::WindowManagerFlags;

pub(super) struct ScreenIdle;

impl ScreenIdle {
    pub(super) fn new(_game_title: &str) -> Self {
        Self
    }

    pub(super) fn set(&mut self, on: bool) {
        let flag = WindowManagerFlags::KEEP_SCREEN_ON;
        let none = WindowManagerFlags::empty();
        let app = crate::app::android::android_app();
        if on {
            app.set_window_flags(flag, none);
        } else {
            app.set_window_flags(none, flag);
        }
    }
}
