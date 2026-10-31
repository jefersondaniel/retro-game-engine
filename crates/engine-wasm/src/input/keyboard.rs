//! Browser keyboard translation and the page-default policy.
//!
//! DOM listener ownership stays in `input.rs`. This module maps
//! `KeyboardEvent.code` strings to `KeyboardKey` and decides which key events
//! the engine keeps from the browser (`preventDefault`). Key levels,
//! bindings, and events live in `engine_core::host::input`.

use engine_core::KeyboardKey;

/// DOM `KeyboardEvent.code` values are the engine's key names.
pub(super) fn keyboard_key_from_code(code: &str) -> Option<KeyboardKey> {
    KeyboardKey::from_code(code)
}

/// Whether to keep this key event from the browser while the canvas has
/// focus. A bound key is always kept. Other keys are kept too, so arrows and
/// Space do not scroll the page under a game reading raw keys, except while
/// Ctrl, Alt, or Meta is held (browser and system shortcuts), and except Tab
/// (leaving the canvas) and F1 to F12 (help, reload, fullscreen, developer
/// tools).
pub(super) fn keeps_key_from_browser(key: KeyboardKey, bound: bool, modified: bool) -> bool {
    bound || (!modified && !left_to_browser(key))
}

fn left_to_browser(key: KeyboardKey) -> bool {
    use KeyboardKey::*;
    matches!(
        key,
        Tab | F1 | F2 | F3 | F4 | F5 | F6 | F7 | F8 | F9 | F10 | F11 | F12
    )
}
