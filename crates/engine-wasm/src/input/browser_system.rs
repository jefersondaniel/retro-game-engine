//! Which system the browser runs on, as far as reading pads goes.
//!
//! How a pad without the standard mapping hands over its buttons and axes
//! depends on the system, so `gamepad.rs` asks here once, from
//! `navigator.userAgent` and `navigator.platform`:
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
//!   pad there (`dom/gamepad/android/AndroidGamepad.cpp`). So a pad Android
//!   gives without the mapping is read in the standard order (ADR 0079),
//!   when it has the shape Chromium gives such a pad there
//!   (`has_android_shape`).
//! - A **desktop** system (`DesktopSystem`) gives such a pad in the order its
//!   own driver has, so each has a table of known pads (`known_layouts.rs`).
//! - **Other** systems (iOS, and any not named here) have no table: their
//!   pads are read with the standard mapping or the generic layout.
//!
//! Mobile systems are looked for first, because their user agents also name
//! Linux (Android) or Mac OS X (iOS).
//!
//! Taking a browser for Android when it is not costs more than missing one:
//! a raw desktop pad read in the standard order loses controls the generic
//! layout read, while an Android pad read with the generic layout is only
//! as it was. A user agent is easy to change (a device emulator, an
//! extension), so Android takes three things that agree:
//!
//! - the user agent's system comment has `Android` as a word of its own
//!   (`(Linux; Android 14; Pixel 8)`), not anywhere in the string;
//! - `navigator.platform` starts with `Linux`, as it does in every Chromium
//!   on Android (`Linux armv81`, or the kernel's own name) and never on
//!   Windows (`Win32`) or macOS (`MacIntel`), where a raw pad's hat is one
//!   axis (`core/execution_context/navigator_base.cc` and
//!   `core/frame/navigator_id.cc` under `third_party/blink/renderer`);
//! - the pad has the shape of Chromium's arrays there (`has_android_shape`).
//!
//! A user agent that names Android without the rest is `Other`: the generic
//! layout, as before ADR 0079. A tool that changes the user agent, the
//! platform and nothing else, in front of a raw pad of that very shape, is
//! still taken for Android.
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

/// What `navigator.platform` starts with on Android, and on Linux.
const LINUX_PLATFORM: &str = "Linux";

/// What opens and closes the user agent's system comment, and what
/// separates its words: `(Linux; Android 14; Pixel 8)`.
const COMMENT_OPEN: char = '(';
const COMMENT_CLOSE: char = ')';
const COMMENT_SEPARATOR: char = ';';

/// How many buttons Chromium on Android gives a pad it has no mapping for:
/// the standard layout's 17, or 16 for a pad without a mode button
/// (`UnknownGamepadMappings.getButtonsLength`).
const ANDROID_BUTTON_COUNTS: std::ops::RangeInclusive<u32> = 16..=17;

/// How many axes it gives at least: the four stick axes. Newer versions put
/// axes they have no place for after them (`getAxesLength`).
const ANDROID_MINIMUM_AXES: u32 = 4;

/// Whether a pad without the standard mapping has the shape Chromium on
/// Android gives every such pad. Its arrays are sized by the standard
/// layout, not by the device, so a raw pad from another system (twelve
/// buttons, a hat on a tenth axis) rarely has it.
pub(super) fn has_android_shape(button_count: u32, axis_count: u32) -> bool {
    ANDROID_BUTTON_COUNTS.contains(&button_count) && axis_count >= ANDROID_MINIMUM_AXES
}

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
    /// The system a browser with this `navigator.userAgent` and
    /// `navigator.platform` runs on.
    pub(super) fn from_navigator(user_agent: &str, platform: &str) -> Self {
        if user_agent.contains(ANDROID) {
            // Any mention keeps the desktop tables away, as it always has.
            let confirmed = names_android(user_agent) && platform.starts_with(LINUX_PLATFORM);
            return if confirmed {
                Self::Android
            } else {
                Self::Other
            };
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
        let Some(navigator) = web_sys::window().map(|window| window.navigator()) else {
            return Self::Other;
        };
        let user_agent = navigator.user_agent().unwrap_or_default();
        let platform = navigator.platform().unwrap_or_default();
        Self::from_navigator(&user_agent, &platform)
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn of_this_browser() -> Self {
        Self::Other
    }
}

/// Whether the user agent's system comment, its first one, has `Android` as
/// a word of its own or followed by a version: `Android`, `Android 14`.
fn names_android(user_agent: &str) -> bool {
    let Some((_, after_open)) = user_agent.split_once(COMMENT_OPEN) else {
        return false;
    };
    let comment = after_open
        .split_once(COMMENT_CLOSE)
        .map_or(after_open, |(comment, _)| comment);
    comment.split(COMMENT_SEPARATOR).map(str::trim).any(|word| {
        word.strip_prefix(ANDROID)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with(' '))
    })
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

    const LINUX_DESKTOP: &str = "Linux x86_64";
    /// What Chromium on Android reports, frozen, and what an older one reads
    /// from the kernel.
    const ANDROID_PLATFORMS: [&str; 3] = ["Linux armv81", "Linux armv8l", "Linux aarch64"];
    const PHONE_CHROME: &str = "Mozilla/5.0 (Linux; Android 14; Pixel 8) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Mobile Safari/537.36";

    #[test]
    fn desktop_user_agents_name_their_system() {
        let cases = [
            (
                "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36",
                LINUX_DESKTOP,
                DesktopSystem::Linux,
            ),
            (
                "Mozilla/5.0 (X11; Ubuntu; Linux x86_64; rv:133.0) Gecko/20100101 Firefox/133.0",
                LINUX_DESKTOP,
                DesktopSystem::Linux,
            ),
            (
                "Mozilla/5.0 (X11; CrOS x86_64 14541.0.0) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36",
                LINUX_DESKTOP,
                DesktopSystem::Linux,
            ),
            (
                "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36 Edg/131.0.0.0",
                "Win32",
                DesktopSystem::Windows,
            ),
            (
                "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.1 Safari/605.1.15",
                "MacIntel",
                DesktopSystem::MacOs,
            ),
            (
                "Mozilla/5.0 (Macintosh; Intel Mac OS X 10.15; rv:133.0) Gecko/20100101 Firefox/133.0",
                "MacIntel",
                DesktopSystem::MacOs,
            ),
        ];
        for (user_agent, platform, system) in cases {
            assert_eq!(
                BrowserSystem::from_navigator(user_agent, platform),
                BrowserSystem::Desktop(system),
                "{user_agent}"
            );
        }
    }

    #[test]
    fn android_user_agents_on_a_linux_platform_are_android() {
        let user_agents = [
            PHONE_CHROME,
            "Mozilla/5.0 (Linux; Android 9; Pixel 3) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/102.0.0.0 Mobile Safari/537.36",
            "Mozilla/5.0 (Linux; Android 10; K) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/142.0.0.0 Safari/537.36",
            "Mozilla/5.0 (Android 14; Mobile; rv:133.0) Gecko/133.0 Firefox/133.0",
            "Mozilla/5.0 (Linux; Android 13; SAMSUNG SM-S918B) AppleWebKit/537.36 (KHTML, like Gecko) SamsungBrowser/23.0 Chrome/115.0.0.0 Mobile Safari/537.36",
            "Mozilla/5.0 (Linux; Android 13; Pixel 7 Build/TQ3A.230901.001; wv) AppleWebKit/537.36 (KHTML, like Gecko) Version/4.0 Chrome/131.0.0.0 Mobile Safari/537.36",
            "Mozilla/5.0 (Linux; Android) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Mobile Safari/537.36",
        ];
        for user_agent in user_agents {
            for platform in ANDROID_PLATFORMS {
                assert_eq!(
                    BrowserSystem::from_navigator(user_agent, platform),
                    BrowserSystem::Android,
                    "{user_agent} on {platform}"
                );
            }
        }
    }

    #[test]
    fn an_android_user_agent_on_another_platform_is_not_android() {
        // A device emulator or an extension changed the user agent of a
        // desktop browser, which still hands pads over its own way.
        for platform in ["Win32", "MacIntel", "", "iPhone"] {
            assert_eq!(
                BrowserSystem::from_navigator(PHONE_CHROME, platform),
                BrowserSystem::Other,
                "{platform:?}"
            );
        }
    }

    #[test]
    fn android_elsewhere_in_the_user_agent_is_not_android() {
        // Not a word of the system comment: no table, and no standard order.
        for user_agent in [
            "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36 AndroidBridge/2.0",
            "Mozilla/5.0 (X11; Linux x86_64; AndroidStudio) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36",
            "Mozilla/5.0 (X11; Linux x86_64; like Android 14) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36",
            "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko; Android 14) Chrome/131.0.0.0 Safari/537.36",
            "Android",
        ] {
            assert_eq!(
                BrowserSystem::from_navigator(user_agent, LINUX_DESKTOP),
                BrowserSystem::Other,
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
                BrowserSystem::from_navigator(user_agent, "iPhone"),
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
            BrowserSystem::from_navigator(user_agent, "Linux armv81"),
            BrowserSystem::Desktop(DesktopSystem::Linux)
        );
    }

    #[test]
    fn the_android_shape_is_the_standard_layouts_arrays() {
        // What a phone was seen to give, and a pad without a mode button.
        assert!(has_android_shape(17, 4));
        assert!(has_android_shape(16, 4));
        // Newer Chromium appends axes it has no place for.
        assert!(has_android_shape(17, 6));
        assert!(has_android_shape(16, 16));

        assert!(!has_android_shape(15, 4));
        assert!(!has_android_shape(18, 4));
        assert!(!has_android_shape(17, 3));
        assert!(!has_android_shape(17, 0));
        // A DirectInput pad with a hat on its tenth axis.
        assert!(!has_android_shape(12, 10));
        assert!(!has_android_shape(0, 0));
    }
}
