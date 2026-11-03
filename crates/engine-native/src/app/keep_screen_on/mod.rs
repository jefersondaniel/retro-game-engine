//! `HostEffect::SetKeepScreenOn` for desktop, Android, and iOS (ADR 0050).
//!
//! The runtime owns one `KeepScreenOn` and hands it the game's requests. This
//! file drops repeats, so a game may push the effect every frame; each
//! platform file holds the one system call or request that does the work:
//!
//! - `android.rs`: the window's `FLAG_KEEP_SCREEN_ON`;
//! - `ios.rs`: `UIApplication.idleTimerDisabled`;
//! - `macos.rs`: an IOKit power assertion;
//! - `windows.rs`: the thread's execution state;
//! - `freedesktop.rs`: the session's `org.freedesktop.ScreenSaver` over D-Bus,
//!   on Linux and the BSDs.
//!
//! Every platform is best effort: a refusal is logged and the game keeps
//! running on the device's normal idle timeout. Browsers and libretro live
//! elsewhere (`engine-wasm`'s `browser/wake_lock.rs`; libretro ignores the
//! effect because the frontend owns the screen).
//!
//! A platform's state is released with the process even when nothing here
//! runs, so a crash cannot leave the display held awake.

#[cfg_attr(target_os = "android", path = "android.rs")]
#[cfg_attr(target_os = "ios", path = "ios.rs")]
#[cfg_attr(target_os = "macos", path = "macos.rs")]
#[cfg_attr(windows, path = "windows.rs")]
#[cfg_attr(
    not(any(target_os = "android", target_os = "ios", target_os = "macos", windows)),
    path = "freedesktop.rs"
)]
mod platform;

pub(super) struct KeepScreenOn {
    on: bool,
    platform: platform::ScreenIdle,
}

impl KeepScreenOn {
    /// Starts off, following the device's idle timeout. `game_title` names
    /// the game where the system lists who is holding the screen on.
    pub(super) fn new(game_title: &str) -> Self {
        Self {
            on: false,
            platform: platform::ScreenIdle::new(game_title),
        }
    }

    pub(super) fn set(&mut self, on: bool) {
        if on != self.on {
            self.on = on;
            self.platform.set(on);
        }
    }
}
