//! Whether the browser runs on a television, for a `FullscreenPolicy` that
//! covers televisions: a TV's browser has no desktop to keep a window on, so
//! a game there is fullscreen as an app would be.
//!
//! Browsers don't say what screen they run on, so this reads
//! `navigator.userAgent`, `navigator.maxTouchPoints` and the
//! `(any-pointer: none)` media query once. A television is either:
//!
//! - a browser whose user agent names a TV system: `SmartTV` or `SMART-TV`
//!   in any case (LG webOS's `Web0S; Linux/SmartTV`, Samsung Tizen's
//!   `SMART-TV; Linux; Tizen`), `Web0S` (with a zero) and `NetCast` (LG),
//!   `HbbTV` (the broadcast standard many European sets carry), `BRAVIA`
//!   (Sony), `Android TV`, `GoogleTV`, `Chromecast` and `CrKey` (Google's),
//!   `MIBOX` (Xiaomi), or an Amazon Fire TV model, a word starting `AFT`
//!   (`AFTMM`, `AFTKA`), as its Silk browser names the device; or
//! - an **Android** browser with neither a touchscreen
//!   (`navigator.maxTouchPoints == 0`) nor any pointer (`(any-pointer:
//!   none)`). Many Android TV sets and boxes give the same user agent as a
//!   phone, with only the model to tell them apart; what does is that every
//!   Android phone and tablet has a touchscreen, and a TV's remote is a
//!   D-pad, which points at nothing. Android with a mouse and no touch
//!   (Samsung DeX, an emulator or Android on a PC) is a desktop, and so is a
//!   TV box with an air mouse: it stays windowed.
//!
//! A TV that is neither keeps the desktop behaviour: the game stays windowed
//! until it asks (`SetFullscreen`). A desktop browser is never taken for a
//! TV unless its user agent was changed to say so.

/// Words a TV system puts in its user agent, matched in any case.
const TELEVISION_WORDS: [&str; 10] = [
    "smarttv",
    "smart-tv",
    "web0s",
    "netcast",
    "hbbtv",
    "bravia",
    "android tv",
    "googletv",
    "chromecast",
    "mibox",
];
/// Chromecast's older word, matched as it is written: lowered, it would be
/// found inside other words.
const CHROMECAST: &str = "CrKey";
/// How an Amazon Fire TV model's name starts.
const FIRE_TV_MODEL_PREFIX: &str = "AFT";
/// The word every Android browser's user agent has.
const ANDROID: &str = "Android";
/// What a device with no pointing device at all matches: no touchscreen, no
/// mouse, no pen.
const NO_POINTER: &str = "(any-pointer: none)";

/// Whether this page's browser runs on a television.
pub(crate) fn browser_is_on_a_television() -> bool {
    let Some(window) = web_sys::window() else {
        return false;
    };
    let navigator = window.navigator();
    let user_agent = navigator.user_agent().unwrap_or_default();
    let pointer = !window
        .match_media(NO_POINTER)
        .ok()
        .flatten()
        .is_some_and(|query| query.matches());
    let pointers = Pointers {
        touch_points: navigator.max_touch_points(),
        pointer,
    };
    is_television(&user_agent, pointers)
}

/// The pointing devices a browser reports.
#[derive(Clone, Copy)]
pub(crate) struct Pointers {
    /// `navigator.maxTouchPoints`: 0 without a touchscreen.
    pub(crate) touch_points: i32,
    /// Whether it has any pointing device: a touchscreen, a mouse, a pen.
    pub(crate) pointer: bool,
}

/// Whether a browser with this `navigator.userAgent` and these pointers runs
/// on a television (see the module's list).
pub(crate) fn is_television(user_agent: &str, pointers: Pointers) -> bool {
    names_a_television(user_agent)
        || (user_agent.contains(ANDROID) && pointers.touch_points == 0 && !pointers.pointer)
}

fn names_a_television(user_agent: &str) -> bool {
    let lowered = user_agent.to_ascii_lowercase();
    TELEVISION_WORDS.iter().any(|word| lowered.contains(word))
        || user_agent.contains(CHROMECAST)
        || user_agent
            .split(|character: char| !character.is_ascii_alphanumeric())
            .any(is_fire_tv_model)
}

/// `AFT` followed by at least one more capital letter or digit, the whole
/// word: `AFTMM`, `AFTKA`, `AFTSSS`.
fn is_fire_tv_model(word: &str) -> bool {
    word.strip_prefix(FIRE_TV_MODEL_PREFIX)
        .is_some_and(|model| {
            !model.is_empty()
                && model
                    .chars()
                    .all(|character| character.is_ascii_uppercase() || character.is_ascii_digit())
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A touchscreen, a mouse without one, and a remote's D-pad, which points
    /// at nothing.
    const TOUCHSCREEN: Pointers = Pointers {
        touch_points: 5,
        pointer: true,
    };
    const MOUSE: Pointers = Pointers {
        touch_points: 0,
        pointer: true,
    };
    const D_PAD: Pointers = Pointers {
        touch_points: 0,
        pointer: false,
    };

    #[test]
    fn television_browsers_are_told_apart_by_their_user_agent() {
        for user_agent in [
            // LG webOS.
            "Mozilla/5.0 (Web0S; Linux/SmartTV) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/94.0.4606.128 Safari/537.36 WebAppManager",
            // Samsung Tizen.
            "Mozilla/5.0 (SMART-TV; LINUX; Tizen 6.0) AppleWebKit/537.36 (KHTML, like Gecko) 76.0.3809.146/6.0 TV Safari/537.36",
            // An HbbTV set.
            "Mozilla/5.0 (Linux; U; Android 9; en-us) HbbTV/1.4.1 (+DRM; Philips; 2k19; 1.0; ; ) AppleWebKit/537.36",
            // Sony.
            "Mozilla/5.0 (Linux; Android 10; BRAVIA 4K VH2 Build/QTG3.200305.006.S292) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/99.0 Mobile Safari/537.36",
            // Chromecast with Google TV.
            "Mozilla/5.0 (Linux; Android 12; Chromecast Build/STTE.230319.008) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0 Safari/537.36",
            "Mozilla/5.0 (X11; Linux armv7l) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/114.0 Safari/537.36 CrKey/1.56.500000",
            // A Fire TV's Silk.
            "Mozilla/5.0 (Linux; Android 9; AFTMM Build/PS7633; wv) AppleWebKit/537.36 (KHTML, like Gecko) Version/4.0 Chrome/120.0 Mobile Safari/537.36 Silk/120.3.2",
            // An Android TV box naming itself, and a Xiaomi one.
            "Mozilla/5.0 (Linux; Android 11; SHIELD Android TV Build/RQ1A.210105.003) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0 Safari/537.36",
            "Mozilla/5.0 (Linux; Android 9; MIBOX4 Build/PI) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/110.0 Safari/537.36",
        ] {
            // Whatever the touch points: some sets report a touch input.
            assert!(is_television(user_agent, TOUCHSCREEN), "{user_agent}");
        }
    }

    #[test]
    fn an_android_browser_with_no_pointer_at_all_is_a_television() {
        // An Android TV set that gives a phone's user agent.
        let set = "Mozilla/5.0 (Linux; Android 11; 55C725) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/118.0 Safari/537.36";
        assert!(is_television(set, D_PAD));
        assert!(
            !is_television(set, TOUCHSCREEN),
            "the same user agent on a phone"
        );
        assert!(
            !is_television(set, MOUSE),
            "on Android with a mouse and no touch: DeX, an emulator, a PC"
        );
    }

    #[test]
    fn desktop_and_phone_browsers_are_not_televisions() {
        for (user_agent, pointers) in [
            ("Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/155.0.0.0 Safari/537.36", MOUSE),
            ("Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:140.0) Gecko/20100101 Firefox/140.0", MOUSE),
            ("Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Safari/605.1.15", MOUSE),
            // A Windows laptop with a touchscreen.
            ("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/155.0 Safari/537.36", TOUCHSCREEN),
            ("Mozilla/5.0 (Linux; Android 14; Pixel 8) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/155.0 Mobile Safari/537.36", TOUCHSCREEN),
            ("Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Mobile/15E148 Safari/604.1", TOUCHSCREEN),
            // A word that only starts like a Fire TV model.
            ("Mozilla/5.0 (Linux; Android 13; Aftershock-X) AppleWebKit/537.36 Chrome/150.0 Mobile Safari/537.36", TOUCHSCREEN),
        ] {
            assert!(!is_television(user_agent, pointers), "{user_agent}");
            assert!(!is_television(user_agent, D_PAD) || user_agent.contains(ANDROID), "{user_agent}");
        }
    }
}
