//! Which desktop system the browser runs on, for the known-pad tables.
//!
//! A browser hands over a pad without the standard mapping in the order the
//! system's own driver gives its elements, so which table of known pads
//! applies (`known_layouts.rs`) depends on the system. It is read once from
//! `navigator.userAgent`. Mobile systems come first, because their user
//! agents also name Linux (Android) or Mac OS X (iOS). They, and any system
//! not named here, get no table: their pads are read with the standard
//! mapping or the generic layout, as before.
//!
//! iPadOS asking for desktop sites sends the macOS user agent and is taken
//! for macOS. Its pads come through Apple's GameController framework, which
//! WebKit hands over with the standard mapping, so no table is used there.
//! A browser that hides its system (Firefox's fingerprinting resistance
//! reports Windows) gets that system's table.

use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum DesktopSystem {
    /// Linux, and ChromeOS, whose Chrome reads pads the same way.
    Linux,
    Windows,
    MacOs,
}

/// User-agent words of systems that have no table, checked first.
const MOBILE_SYSTEMS: [&str; 4] = ["Android", "iPhone", "iPad", "iPod"];

/// User-agent words of each desktop system, checked in this order.
const DESKTOP_SYSTEMS: [(&str, DesktopSystem); 4] = [
    ("Windows", DesktopSystem::Windows),
    ("Macintosh", DesktopSystem::MacOs),
    ("Linux", DesktopSystem::Linux),
    ("CrOS", DesktopSystem::Linux),
];

impl DesktopSystem {
    pub(super) fn from_user_agent(user_agent: &str) -> Option<Self> {
        if MOBILE_SYSTEMS.iter().any(|word| user_agent.contains(word)) {
            return None;
        }
        DESKTOP_SYSTEMS
            .iter()
            .find(|(word, _)| user_agent.contains(word))
            .map(|&(_, system)| system)
    }
}

/// The browser's desktop system, if it runs on one.
#[cfg(target_arch = "wasm32")]
pub(super) fn browser_desktop_system() -> Option<DesktopSystem> {
    let user_agent = web_sys::window()?.navigator().user_agent().ok()?;
    DesktopSystem::from_user_agent(&user_agent)
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn browser_desktop_system() -> Option<DesktopSystem> {
    None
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
                DesktopSystem::from_user_agent(user_agent),
                Some(system),
                "{user_agent}"
            );
        }
    }

    #[test]
    fn mobile_and_unknown_systems_have_no_table() {
        for user_agent in [
            "Mozilla/5.0 (Linux; Android 14; Pixel 8) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Mobile Safari/537.36",
            "Mozilla/5.0 (iPhone; CPU iPhone OS 18_1 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.1 Mobile/15E148 Safari/604.1",
            "Mozilla/5.0 (iPad; CPU OS 17_7 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.7 Mobile/15E148 Safari/604.1",
            "Mozilla/5.0 (X11; FreeBSD amd64; rv:133.0) Gecko/20100101 Firefox/133.0",
            "",
        ] {
            assert_eq!(DesktopSystem::from_user_agent(user_agent), None, "{user_agent}");
        }
    }
}
