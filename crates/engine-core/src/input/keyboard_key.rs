//! The physical keyboard keys games can bind.
//!
//! Keys name positions, not characters: `KeyA` is the key left of `KeyS` on
//! any layout. The names and [`KeyboardKey::code`] strings are the W3C
//! `KeyboardEvent.code` values, so the web host maps DOM codes directly, the
//! native host maps winit's physical key codes, and a game can save a binding
//! as a stable string. Indices are stable too; new keys are appended.

macro_rules! keyboard_keys {
    ($($key:ident => $code:literal,)*) => {
        /// A physical keyboard key, named by its W3C `KeyboardEvent.code`.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        #[repr(u8)]
        pub enum KeyboardKey {
            $($key,)*
        }

        impl KeyboardKey {
            pub const ALL: &'static [Self] = &[$(Self::$key,)*];
            pub const COUNT: usize = Self::ALL.len();

            /// The W3C `KeyboardEvent.code` name, such as `"KeyA"` or
            /// `"ArrowLeft"`: stable across layouts and engine versions.
            pub const fn code(self) -> &'static str {
                match self {
                    $(Self::$key => $code,)*
                }
            }

            /// The key with this W3C `KeyboardEvent.code` name, if the engine
            /// supports it.
            pub fn from_code(code: &str) -> Option<Self> {
                match code {
                    $($code => Some(Self::$key),)*
                    _ => None,
                }
            }
        }
    };
}

keyboard_keys! {
    ArrowUp => "ArrowUp",
    ArrowDown => "ArrowDown",
    ArrowLeft => "ArrowLeft",
    ArrowRight => "ArrowRight",
    KeyA => "KeyA",
    KeyB => "KeyB",
    KeyC => "KeyC",
    KeyD => "KeyD",
    KeyE => "KeyE",
    KeyF => "KeyF",
    KeyG => "KeyG",
    KeyH => "KeyH",
    KeyI => "KeyI",
    KeyJ => "KeyJ",
    KeyK => "KeyK",
    KeyL => "KeyL",
    KeyM => "KeyM",
    KeyN => "KeyN",
    KeyO => "KeyO",
    KeyP => "KeyP",
    KeyQ => "KeyQ",
    KeyR => "KeyR",
    KeyS => "KeyS",
    KeyT => "KeyT",
    KeyU => "KeyU",
    KeyV => "KeyV",
    KeyW => "KeyW",
    KeyX => "KeyX",
    KeyY => "KeyY",
    KeyZ => "KeyZ",
    Digit0 => "Digit0",
    Digit1 => "Digit1",
    Digit2 => "Digit2",
    Digit3 => "Digit3",
    Digit4 => "Digit4",
    Digit5 => "Digit5",
    Digit6 => "Digit6",
    Digit7 => "Digit7",
    Digit8 => "Digit8",
    Digit9 => "Digit9",
    Enter => "Enter",
    Escape => "Escape",
    Space => "Space",
    ShiftLeft => "ShiftLeft",
    ShiftRight => "ShiftRight",
    Backquote => "Backquote",
    Minus => "Minus",
    Equal => "Equal",
    BracketLeft => "BracketLeft",
    BracketRight => "BracketRight",
    Backslash => "Backslash",
    Semicolon => "Semicolon",
    Quote => "Quote",
    Comma => "Comma",
    Period => "Period",
    Slash => "Slash",
    IntlBackslash => "IntlBackslash",
    IntlRo => "IntlRo",
    IntlYen => "IntlYen",
    Tab => "Tab",
    CapsLock => "CapsLock",
    Backspace => "Backspace",
    ControlLeft => "ControlLeft",
    ControlRight => "ControlRight",
    AltLeft => "AltLeft",
    AltRight => "AltRight",
    MetaLeft => "MetaLeft",
    MetaRight => "MetaRight",
    ContextMenu => "ContextMenu",
    Insert => "Insert",
    Delete => "Delete",
    Home => "Home",
    End => "End",
    PageUp => "PageUp",
    PageDown => "PageDown",
    NumLock => "NumLock",
    Numpad0 => "Numpad0",
    Numpad1 => "Numpad1",
    Numpad2 => "Numpad2",
    Numpad3 => "Numpad3",
    Numpad4 => "Numpad4",
    Numpad5 => "Numpad5",
    Numpad6 => "Numpad6",
    Numpad7 => "Numpad7",
    Numpad8 => "Numpad8",
    Numpad9 => "Numpad9",
    NumpadAdd => "NumpadAdd",
    NumpadSubtract => "NumpadSubtract",
    NumpadMultiply => "NumpadMultiply",
    NumpadDivide => "NumpadDivide",
    NumpadDecimal => "NumpadDecimal",
    NumpadEnter => "NumpadEnter",
    F1 => "F1",
    F2 => "F2",
    F3 => "F3",
    F4 => "F4",
    F5 => "F5",
    F6 => "F6",
    F7 => "F7",
    F8 => "F8",
    F9 => "F9",
    F10 => "F10",
    F11 => "F11",
    F12 => "F12",
    PrintScreen => "PrintScreen",
    ScrollLock => "ScrollLock",
    Pause => "Pause",
}

impl KeyboardKey {
    pub const fn index(self) -> usize {
        self as usize
    }
}

// Host key sets are 128-bit masks.
const _: () = assert!(KeyboardKey::COUNT <= 128);
