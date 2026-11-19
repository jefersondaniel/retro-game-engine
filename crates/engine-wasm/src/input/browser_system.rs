//! Which system the browser runs on, as far as reading pads goes.
//!
//! How a pad without the standard mapping hands over its buttons and axes
//! depends on the system, so `gamepad.rs` asks here once, from
//! `navigator.userAgent`:
//!
//! - **Android** browsers hand every pad over in the standard order, whether
//!   or not they say `mapping == "standard"`. Chromium builds each pad's
//!   buttons and axes at the standard indices from Android's key codes and
//!   axes, and keeps the word `standard` for the pads it has checked by
//!   hand (`UnknownGamepadMappings` in
//!   `device/gamepad/android/java/src/org/chromium/device/gamepad/GamepadMappings.java`
//!   and `HasStandardMappingOnAndroid` in
//!   `device/gamepad/gamepad_platform_data_fetcher_android.cc`, at Chromium
//!   `1a98f06` and at `102.0.5005.125`). Firefox says `standard` for every
//!   pad there (`dom/gamepad/android/AndroidGamepad.cpp`). So no pad is read
//!   with the generic layout on Android (ADR 0079).
//! - A **desktop** system (`DesktopSystem`) gives such a pad in the order its
//!   own driver has, so each has a table of known pads (`known_layouts.rs`).
//! - **Other** systems (iOS, and any not named here) have no table: their
//!   pads are read with the standard mapping or the generic layout.
//!
//! Mobile systems are looked for first, because their user agents also name
//! Linux (Android) or Mac OS X (iOS).
//!
//! What the user agent can't tell:
//!
//! - Android asking for desktop sites sends a Linux desktop user agent and is
//!   taken for Linux, so a pad Chromium gives no mapping is read there with
//!   the Linux table or the generic layout, in the wrong places.
//! - iPadOS asking for desktop sites sends the macOS user agent and is taken
//!   for macOS. Its pads come through Apple's GameController framework,
//!   which WebKit hands over with the standard mapping, so no table is used
//!   there.
//! - A browser that hides its system (Firefox's fingerprinting resistance
//!   reports Windows) gets that system's table.

use std::fmt;

/// The browser's system, as far as reading pads goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum BrowserSystem {
    /// Android, whose browsers give every pad in the standard order.
    Android,
    /// A desktop system, which has a table of known pads.
    Desktop(DesktopSystem),
    /// iOS, and any system not named in the user agent.
    Other,
}

/// A desktop system with a table of known pads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum DesktopSystem {
    /// Linux, and ChromeOS, whose Chrome reads pads the same way.
    Linux,
    Windows,
    MacOs,
}

const ANDROID: &str = "Android";

/// User-agent words of iOS devices, whose user agents also name Mac OS X.
const IOS_DEVICES: [&str; 3] = ["iPhone", "iPad", "iPod"];

/// User-agent words of each desktop system, checked in this order.
const DESKTOP_SYSTEMS: [(&str, DesktopSystem); 4] = [
    ("Windows", DesktopSystem::Windows),
    ("Macintosh", DesktopSystem::MacOs),
    ("Linux", DesktopSystem::Linux),
    ("CrOS", DesktopSystem::Linux),
];

impl BrowserSystem {
    pub(super) fn from_user_agent(user_agent: &str) -> Self {
        if user_agent.contains(ANDROID) {
            return Self::Android;
        }
        if IOS_DEVICES.iter().any(|word| user_agent.contains(word)) {
            return Self::Other;
        }
        DESKTOP_SYSTEMS
            .iter()
            .find(|(word, _)| user_agent.contains(word))
            .map_or(Self::Other, |&(_, system)| Self::Desktop(system))
    }

    /// The system the page runs on.
    #[cfg(target_arch = "wasm32")]
    pub(super) fn of_this_browser() -> Self {
        web_sys::window()
            .and_then(|window| window.navigator().user_agent().ok())
            .map_or(Self::Other, |user_agent| Self::from_user_agent(&user_agent))
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn of_this_browser() -> Self {
        Self::Other
    }
}

impl fmt::Display for DesktopSystem {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Linux => "Linux",
            Self::Windows => "Windows",
            Self::MacOs => "macOS",
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktop_user_agents_name_their_system() {
        let cases = [
            (
                "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36",
                DesktopSystem::Linux,
            ),
            (
                "Mozilla/5.0 (X11; Ubuntu; Linux x86_64; rv:133.0) Gecko/20100101 Firefox/133.0",
                DesktopSystem::Linux,
            ),
            (
                "Mozilla/5.0 (X11; CrOS x86_64 14541.0.0) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36",
                DesktopSystem::Linux,
            ),
            (
                "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36 Edg/131.0.0.0",
                DesktopSystem::Windows,
            ),
            (
                "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.1 Safari/605.1.15",
                DesktopSystem::MacOs,
            ),
            (
                "Mozilla/5.0 (Macintosh; Intel Mac OS X 10.15; rv:133.0) Gecko/20100101 Firefox/133.0",
                DesktopSystem::MacOs,
            ),
        ];
        for (user_agent, system) in cases {
            assert_eq!(
                BrowserSystem::from_user_agent(user_agent),
                BrowserSystem::Desktop(system),
                "{user_agent}"
            );
        }
    }

    #[test]
    fn android_user_agents_are_android_though_they_name_linux() {
        for user_agent in [
            "Mozilla/5.0 (Linux; Android 14; Pixel 8) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Mobile Safari/537.36",
            "Mozilla/5.0 (Linux; Android 10; K) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/142.0.0.0 Safari/537.36",
            "Mozilla/5.0 (Android 14; Mobile; rv:133.0) Gecko/133.0 Firefox/133.0",
            "Mozilla/5.0 (Linux; Android 13; SAMSUNG SM-S918B) AppleWebKit/537.36 (KHTML, like Gecko) SamsungBrowser/23.0 Chrome/115.0.0.0 Mobile Safari/537.36",
        ] {
            assert_eq!(
                BrowserSystem::from_user_agent(user_agent),
                BrowserSystem::Android,
                "{user_agent}"
            );
        }
    }

    #[test]
    fn ios_and_unknown_systems_are_other() {
        for user_agent in [
            "Mozilla/5.0 (iPhone; CPU iPhone OS 18_1 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.1 Mobile/15E148 Safari/604.1",
            "Mozilla/5.0 (iPad; CPU OS 17_7 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.7 Mobile/15E148 Safari/604.1",
            "Mozilla/5.0 (X11; FreeBSD amd64; rv:133.0) Gecko/20100101 Firefox/133.0",
            "",
        ] {
            assert_eq!(
                BrowserSystem::from_user_agent(user_agent),
                BrowserSystem::Other,
                "{user_agent}"
            );
        }
    }

    #[test]
    fn android_asking_for_desktop_sites_is_taken_for_linux() {
        // What Chrome on Android sends with "Desktop site" on.
        let user_agent = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/142.0.0.0 Safari/537.36";
        assert_eq!(
            BrowserSystem::from_user_agent(user_agent),
            BrowserSystem::Desktop(DesktopSystem::Linux)
        );
    }
}
