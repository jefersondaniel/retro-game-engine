//! Native desktop keyboard state and configured binding aggregation.
//!
//! This module translates winit physical key codes into the engine's portable
//! `KeyboardKey` vocabulary. It is host-internal: game code declares bindings
//! through `InputConfig`, then reads portable snapshots from `FrameContext`.

use engine_core::{KeyboardBinding, KeyboardKey, PortableControl, ValidatedInputConfig};
use winit::event::{ElementState, WindowEvent};
use winit::keyboard::{KeyCode, PhysicalKey};

use super::{player_button_index, system_button_index, PLAYER_BUTTON_COUNT};

pub(super) struct NativeKeyboardInput {
    bindings: &'static [KeyboardBinding],
    player_count: usize,
    current_keys: [bool; KeyboardKey::COUNT],
    previous_keys: [bool; KeyboardKey::COUNT],
}

impl NativeKeyboardInput {
    pub(super) fn new(config: &ValidatedInputConfig) -> Self {
        Self {
            bindings: config.keyboard_bindings(),
            player_count: config.player_count(),
            current_keys: [false; KeyboardKey::COUNT],
            previous_keys: [false; KeyboardKey::COUNT],
        }
    }

    pub(super) fn handle_window_event(&mut self, event: &WindowEvent) {
        match event {
            WindowEvent::KeyboardInput {
                event,
                is_synthetic: false,
                ..
            } => {
                if let PhysicalKey::Code(code) = event.physical_key {
                    if let Some(key) = map_key_code(code) {
                        self.current_keys[key.index()] = event.state == ElementState::Pressed;
                    }
                }
            }
            WindowEvent::Focused(false) => {
                self.current_keys = [false; KeyboardKey::COUNT];
            }
            _ => {}
        }
    }

    pub(super) fn accumulate(
        &self,
        system_previous_down: &mut [bool; 2],
        system_current_down: &mut [bool; 2],
        player_previous_down: &mut [[bool; PLAYER_BUTTON_COUNT]],
        player_current_down: &mut [[bool; PLAYER_BUTTON_COUNT]],
    ) {
        for binding in self.bindings {
            let current = self.current_keys[binding.key.index()];
            let previous = self.previous_keys[binding.key.index()];
            match binding.control {
                PortableControl::System(button) => {
                    let index = system_button_index(button);
                    system_previous_down[index] |= previous;
                    system_current_down[index] |= current;
                }
                PortableControl::Player { player, button } => {
                    if player.index() < self.player_count {
                        let button_index = player_button_index(button);
                        player_previous_down[player.index()][button_index] |= previous;
                        player_current_down[player.index()][button_index] |= current;
                    }
                }
                PortableControl::Pointer(_) => {}
            }
        }
    }

    pub(super) fn advance_frame(&mut self) {
        self.previous_keys = self.current_keys;
    }

    #[cfg(test)]
    pub(super) fn set_key_for_test(&mut self, key: KeyboardKey, down: bool) {
        self.current_keys[key.index()] = down;
    }
}

fn map_key_code(code: KeyCode) -> Option<KeyboardKey> {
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
        assert_eq!(map_key_code(KeyCode::F1), None);
    }

    #[test]
    fn focus_loss_clears_current_keys_without_erasing_previous_state() {
        let config = engine_core::InputConfig::default().validate().unwrap();
        let mut input = NativeKeyboardInput::new(&config);
        input.set_key_for_test(KeyboardKey::Space, true);
        input.advance_frame();
        input.handle_window_event(&WindowEvent::Focused(false));

        assert!(input.previous_keys[KeyboardKey::Space.index()]);
        assert!(!input.current_keys[KeyboardKey::Space.index()]);
    }
}
