//! Native keyboard translation from winit physical keys.
//!
//! winit names physical keys after W3C `KeyboardEvent.code`, so each maps to
//! the engine's `KeyboardKey` of the same name (winit calls Meta "Super").
//! Key levels, bindings, and events live in `engine_core::host::input`.

use engine_core::KeyboardKey;
use winit::event::{ElementState, KeyEvent};
use winit::keyboard::{KeyCode, PhysicalKey};

/// The key and whether it is now down; `None` for auto-repeat and keys the
/// engine does not name.
pub(super) fn key_transition(event: &KeyEvent) -> Option<(KeyboardKey, bool)> {
    if event.repeat {
        return None;
    }
    let PhysicalKey::Code(code) = event.physical_key else {
        return None;
    };
    map_key_code(code).map(|key| (key, event.state == ElementState::Pressed))
}

pub(super) fn map_key_code(code: KeyCode) -> Option<KeyboardKey> {
    Some(match code {
        KeyCode::ArrowUp => KeyboardKey::ArrowUp,
        KeyCode::ArrowDown => KeyboardKey::ArrowDown,
        KeyCode::ArrowLeft => KeyboardKey::ArrowLeft,
        KeyCode::ArrowRight => KeyboardKey::ArrowRight,
        KeyCode::KeyA => KeyboardKey::KeyA,
        KeyCode::KeyB => KeyboardKey::KeyB,
        KeyCode::KeyC => KeyboardKey::KeyC,
        KeyCode::KeyD => KeyboardKey::KeyD,
        KeyCode::KeyE => KeyboardKey::KeyE,
        KeyCode::KeyF => KeyboardKey::KeyF,
        KeyCode::KeyG => KeyboardKey::KeyG,
        KeyCode::KeyH => KeyboardKey::KeyH,
        KeyCode::KeyI => KeyboardKey::KeyI,
        KeyCode::KeyJ => KeyboardKey::KeyJ,
        KeyCode::KeyK => KeyboardKey::KeyK,
        KeyCode::KeyL => KeyboardKey::KeyL,
        KeyCode::KeyM => KeyboardKey::KeyM,
        KeyCode::KeyN => KeyboardKey::KeyN,
        KeyCode::KeyO => KeyboardKey::KeyO,
        KeyCode::KeyP => KeyboardKey::KeyP,
        KeyCode::KeyQ => KeyboardKey::KeyQ,
        KeyCode::KeyR => KeyboardKey::KeyR,
        KeyCode::KeyS => KeyboardKey::KeyS,
        KeyCode::KeyT => KeyboardKey::KeyT,
        KeyCode::KeyU => KeyboardKey::KeyU,
        KeyCode::KeyV => KeyboardKey::KeyV,
        KeyCode::KeyW => KeyboardKey::KeyW,
        KeyCode::KeyX => KeyboardKey::KeyX,
        KeyCode::KeyY => KeyboardKey::KeyY,
        KeyCode::KeyZ => KeyboardKey::KeyZ,
        KeyCode::Digit0 => KeyboardKey::Digit0,
        KeyCode::Digit1 => KeyboardKey::Digit1,
        KeyCode::Digit2 => KeyboardKey::Digit2,
        KeyCode::Digit3 => KeyboardKey::Digit3,
        KeyCode::Digit4 => KeyboardKey::Digit4,
        KeyCode::Digit5 => KeyboardKey::Digit5,
        KeyCode::Digit6 => KeyboardKey::Digit6,
        KeyCode::Digit7 => KeyboardKey::Digit7,
        KeyCode::Digit8 => KeyboardKey::Digit8,
        KeyCode::Digit9 => KeyboardKey::Digit9,
        KeyCode::Enter => KeyboardKey::Enter,
        KeyCode::Escape => KeyboardKey::Escape,
        KeyCode::Space => KeyboardKey::Space,
        KeyCode::ShiftLeft => KeyboardKey::ShiftLeft,
        KeyCode::ShiftRight => KeyboardKey::ShiftRight,
        KeyCode::Backquote => KeyboardKey::Backquote,
        KeyCode::Minus => KeyboardKey::Minus,
        KeyCode::Equal => KeyboardKey::Equal,
        KeyCode::BracketLeft => KeyboardKey::BracketLeft,
        KeyCode::BracketRight => KeyboardKey::BracketRight,
        KeyCode::Backslash => KeyboardKey::Backslash,
        KeyCode::Semicolon => KeyboardKey::Semicolon,
        KeyCode::Quote => KeyboardKey::Quote,
        KeyCode::Comma => KeyboardKey::Comma,
        KeyCode::Period => KeyboardKey::Period,
        KeyCode::Slash => KeyboardKey::Slash,
        KeyCode::IntlBackslash => KeyboardKey::IntlBackslash,
        KeyCode::IntlRo => KeyboardKey::IntlRo,
        KeyCode::IntlYen => KeyboardKey::IntlYen,
        KeyCode::Tab => KeyboardKey::Tab,
        KeyCode::CapsLock => KeyboardKey::CapsLock,
        KeyCode::Backspace => KeyboardKey::Backspace,
        KeyCode::ControlLeft => KeyboardKey::ControlLeft,
        KeyCode::ControlRight => KeyboardKey::ControlRight,
        KeyCode::AltLeft => KeyboardKey::AltLeft,
        KeyCode::AltRight => KeyboardKey::AltRight,
        KeyCode::SuperLeft => KeyboardKey::MetaLeft,
        KeyCode::SuperRight => KeyboardKey::MetaRight,
        KeyCode::ContextMenu => KeyboardKey::ContextMenu,
        KeyCode::Insert => KeyboardKey::Insert,
        KeyCode::Delete => KeyboardKey::Delete,
        KeyCode::Home => KeyboardKey::Home,
        KeyCode::End => KeyboardKey::End,
        KeyCode::PageUp => KeyboardKey::PageUp,
        KeyCode::PageDown => KeyboardKey::PageDown,
        KeyCode::NumLock => KeyboardKey::NumLock,
        KeyCode::Numpad0 => KeyboardKey::Numpad0,
        KeyCode::Numpad1 => KeyboardKey::Numpad1,
        KeyCode::Numpad2 => KeyboardKey::Numpad2,
        KeyCode::Numpad3 => KeyboardKey::Numpad3,
        KeyCode::Numpad4 => KeyboardKey::Numpad4,
        KeyCode::Numpad5 => KeyboardKey::Numpad5,
        KeyCode::Numpad6 => KeyboardKey::Numpad6,
        KeyCode::Numpad7 => KeyboardKey::Numpad7,
        KeyCode::Numpad8 => KeyboardKey::Numpad8,
        KeyCode::Numpad9 => KeyboardKey::Numpad9,
        KeyCode::NumpadAdd => KeyboardKey::NumpadAdd,
        KeyCode::NumpadSubtract => KeyboardKey::NumpadSubtract,
        KeyCode::NumpadMultiply => KeyboardKey::NumpadMultiply,
        KeyCode::NumpadDivide => KeyboardKey::NumpadDivide,
        KeyCode::NumpadDecimal => KeyboardKey::NumpadDecimal,
        KeyCode::NumpadEnter => KeyboardKey::NumpadEnter,
        KeyCode::F1 => KeyboardKey::F1,
        KeyCode::F2 => KeyboardKey::F2,
        KeyCode::F3 => KeyboardKey::F3,
        KeyCode::F4 => KeyboardKey::F4,
        KeyCode::F5 => KeyboardKey::F5,
        KeyCode::F6 => KeyboardKey::F6,
        KeyCode::F7 => KeyboardKey::F7,
        KeyCode::F8 => KeyboardKey::F8,
        KeyCode::F9 => KeyboardKey::F9,
        KeyCode::F10 => KeyboardKey::F10,
        KeyCode::F11 => KeyboardKey::F11,
        KeyCode::F12 => KeyboardKey::F12,
        KeyCode::PrintScreen => KeyboardKey::PrintScreen,
        KeyCode::ScrollLock => KeyboardKey::ScrollLock,
        KeyCode::Pause => KeyboardKey::Pause,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_common_physical_keys() {
        assert_eq!(
            map_key_code(KeyCode::ArrowLeft),
            Some(KeyboardKey::ArrowLeft)
        );
        assert_eq!(map_key_code(KeyCode::KeyZ), Some(KeyboardKey::KeyZ));
        assert_eq!(map_key_code(KeyCode::F1), Some(KeyboardKey::F1));
        assert_eq!(
            map_key_code(KeyCode::SuperLeft),
            Some(KeyboardKey::MetaLeft)
        );
        assert_eq!(map_key_code(KeyCode::F13), None);
    }

    /// The winit codes the engine maps, plus one it does not.
    const ALL_WINIT_CODES: &[KeyCode] = &[
        KeyCode::ArrowUp,
        KeyCode::ArrowDown,
        KeyCode::ArrowLeft,
        KeyCode::ArrowRight,
        KeyCode::KeyA,
        KeyCode::KeyB,
        KeyCode::KeyC,
        KeyCode::KeyD,
        KeyCode::KeyE,
        KeyCode::KeyF,
        KeyCode::KeyG,
        KeyCode::KeyH,
        KeyCode::KeyI,
        KeyCode::KeyJ,
        KeyCode::KeyK,
        KeyCode::KeyL,
        KeyCode::KeyM,
        KeyCode::KeyN,
        KeyCode::KeyO,
        KeyCode::KeyP,
        KeyCode::KeyQ,
        KeyCode::KeyR,
        KeyCode::KeyS,
        KeyCode::KeyT,
        KeyCode::KeyU,
        KeyCode::KeyV,
        KeyCode::KeyW,
        KeyCode::KeyX,
        KeyCode::KeyY,
        KeyCode::KeyZ,
        KeyCode::Digit0,
        KeyCode::Digit1,
        KeyCode::Digit2,
        KeyCode::Digit3,
        KeyCode::Digit4,
        KeyCode::Digit5,
        KeyCode::Digit6,
        KeyCode::Digit7,
        KeyCode::Digit8,
        KeyCode::Digit9,
        KeyCode::Enter,
        KeyCode::Escape,
        KeyCode::Space,
        KeyCode::ShiftLeft,
        KeyCode::ShiftRight,
        KeyCode::Backquote,
        KeyCode::Minus,
        KeyCode::Equal,
        KeyCode::BracketLeft,
        KeyCode::BracketRight,
        KeyCode::Backslash,
        KeyCode::Semicolon,
        KeyCode::Quote,
        KeyCode::Comma,
        KeyCode::Period,
        KeyCode::Slash,
        KeyCode::IntlBackslash,
        KeyCode::IntlRo,
        KeyCode::IntlYen,
        KeyCode::Tab,
        KeyCode::CapsLock,
        KeyCode::Backspace,
        KeyCode::ControlLeft,
        KeyCode::ControlRight,
        KeyCode::AltLeft,
        KeyCode::AltRight,
        KeyCode::SuperLeft,
        KeyCode::SuperRight,
        KeyCode::ContextMenu,
        KeyCode::Insert,
        KeyCode::Delete,
        KeyCode::Home,
        KeyCode::End,
        KeyCode::PageUp,
        KeyCode::PageDown,
        KeyCode::NumLock,
        KeyCode::Numpad0,
        KeyCode::Numpad1,
        KeyCode::Numpad2,
        KeyCode::Numpad3,
        KeyCode::Numpad4,
        KeyCode::Numpad5,
        KeyCode::Numpad6,
        KeyCode::Numpad7,
        KeyCode::Numpad8,
        KeyCode::Numpad9,
        KeyCode::NumpadAdd,
        KeyCode::NumpadSubtract,
        KeyCode::NumpadMultiply,
        KeyCode::NumpadDivide,
        KeyCode::NumpadDecimal,
        KeyCode::NumpadEnter,
        KeyCode::F1,
        KeyCode::F2,
        KeyCode::F3,
        KeyCode::F4,
        KeyCode::F5,
        KeyCode::F6,
        KeyCode::F7,
        KeyCode::F8,
        KeyCode::F9,
        KeyCode::F10,
        KeyCode::F11,
        KeyCode::F12,
        KeyCode::PrintScreen,
        KeyCode::ScrollLock,
        KeyCode::Pause,
        KeyCode::F13,
    ];

    #[test]
    fn every_engine_key_has_a_winit_code_with_the_same_w3c_name() {
        // winit names keys after W3C `KeyboardEvent.code`, except Meta,
        // which it calls Super.
        let mut mapped = 0;
        for code in ALL_WINIT_CODES {
            if let Some(key) = map_key_code(*code) {
                let winit_name = format!("{code:?}").replace("Super", "Meta");
                assert_eq!(key.code(), winit_name);
                mapped += 1;
            }
        }
        assert_eq!(mapped, KeyboardKey::COUNT);
    }
}
