//! Pure keyboard mapping and held-key aggregation for the wasm host.
//!
//! DOM listener ownership stays in `input.rs`; this module translates browser
//! `KeyboardEvent.code` strings into configured portable controls, tracks held
//! physical keys, and exposes aggregate button edges without touching web-sys.

use engine_core::{
    ButtonState, KeyboardKey, PlayerButton, PortableControl, SystemButton, ValidatedInputConfig,
};

pub(super) struct KeyboardInput {
    player_key_masks: Vec<[u64; PLAYER_BUTTON_COUNT]>,
    system_back_key_mask: u64,
    system_menu_key_mask: u64,
    configured_keys: [bool; KeyboardKey::COUNT],
    keys_down_mask: u64,
    previous_keys_down_mask: u64,
}

impl KeyboardInput {
    pub(super) fn new(input_config: &ValidatedInputConfig) -> Self {
        let mut player_key_masks = vec![[0; PLAYER_BUTTON_COUNT]; input_config.player_count()];
        let mut system_back_key_mask = 0;
        let mut system_menu_key_mask = 0;
        let mut configured_keys = [false; KeyboardKey::COUNT];
        for binding in input_config.keyboard_bindings() {
            configured_keys[binding.key.index()] = true;
            let key_bit = keyboard_key_bit(binding.key);
            match binding.control {
                PortableControl::System(SystemButton::Back) => system_back_key_mask |= key_bit,
                PortableControl::System(SystemButton::Menu) => system_menu_key_mask |= key_bit,
                PortableControl::Player { player, button } => {
                    if let Some(button_index) = player_button_index(button) {
                        if let Some(masks) = player_key_masks.get_mut(player.index()) {
                            masks[button_index] |= key_bit;
                        }
                    }
                }
                PortableControl::Pointer(_) => {}
            }
        }

        Self {
            player_key_masks,
            system_back_key_mask,
            system_menu_key_mask,
            configured_keys,
            keys_down_mask: 0,
            previous_keys_down_mask: 0,
        }
    }

    pub(super) fn button(&self, control: PortableControl) -> ButtonState {
        let current = self.control_down(control, self.keys_down_mask);
        let previous = self.control_down(control, self.previous_keys_down_mask);
        ButtonState::from_down_transition(previous, current)
    }

    pub(super) fn handle_key_down(&mut self, key: KeyboardKey, repeat: bool) -> bool {
        let consumed = self.configured_keys[key.index()];
        if consumed && !repeat {
            self.keys_down_mask |= keyboard_key_bit(key);
        }
        consumed
    }

    pub(super) fn handle_key_up(&mut self, key: KeyboardKey) -> bool {
        let consumed = self.configured_keys[key.index()];
        if consumed {
            self.keys_down_mask &= !keyboard_key_bit(key);
        }
        consumed
    }

    pub(super) fn advance_frame(&mut self) {
        self.previous_keys_down_mask = self.keys_down_mask;
    }

    pub(super) fn invalidate_held_keys(&mut self) {
        self.keys_down_mask = 0;
    }

    fn control_down(&self, control: PortableControl, keys_down_mask: u64) -> bool {
        let key_mask = match control {
            PortableControl::System(SystemButton::Back) => self.system_back_key_mask,
            PortableControl::System(SystemButton::Menu) => self.system_menu_key_mask,
            PortableControl::Player { player, button } => self
                .player_key_masks
                .get(player.index())
                .and_then(|masks| player_button_index(button).map(|index| masks[index]))
                .unwrap_or(0),
            PortableControl::Pointer(_) => 0,
        };
        key_mask & keys_down_mask != 0
    }
}

pub(super) const PLAYER_BUTTONS: [PlayerButton; 12] = [
    PlayerButton::Up,
    PlayerButton::Down,
    PlayerButton::Left,
    PlayerButton::Right,
    PlayerButton::A,
    PlayerButton::B,
    PlayerButton::C,
    PlayerButton::X,
    PlayerButton::Y,
    PlayerButton::Z,
    PlayerButton::Start,
    PlayerButton::Select,
];

const PLAYER_BUTTON_COUNT: usize = PLAYER_BUTTONS.len();

fn keyboard_key_bit(key: KeyboardKey) -> u64 {
    1 << key.index()
}

fn player_button_index(button: PlayerButton) -> Option<usize> {
    PLAYER_BUTTONS
        .iter()
        .position(|&candidate| candidate == button)
}

pub(super) fn keyboard_key_from_code(code: &str) -> Option<KeyboardKey> {
    Some(match code {
        "ArrowUp" => KeyboardKey::ArrowUp,
        "ArrowDown" => KeyboardKey::ArrowDown,
        "ArrowLeft" => KeyboardKey::ArrowLeft,
        "ArrowRight" => KeyboardKey::ArrowRight,
        "KeyA" => KeyboardKey::KeyA,
        "KeyB" => KeyboardKey::KeyB,
        "KeyC" => KeyboardKey::KeyC,
        "KeyD" => KeyboardKey::KeyD,
        "KeyE" => KeyboardKey::KeyE,
        "KeyF" => KeyboardKey::KeyF,
        "KeyG" => KeyboardKey::KeyG,
        "KeyH" => KeyboardKey::KeyH,
        "KeyI" => KeyboardKey::KeyI,
        "KeyJ" => KeyboardKey::KeyJ,
        "KeyK" => KeyboardKey::KeyK,
        "KeyL" => KeyboardKey::KeyL,
        "KeyM" => KeyboardKey::KeyM,
        "KeyN" => KeyboardKey::KeyN,
        "KeyO" => KeyboardKey::KeyO,
        "KeyP" => KeyboardKey::KeyP,
        "KeyQ" => KeyboardKey::KeyQ,
        "KeyR" => KeyboardKey::KeyR,
        "KeyS" => KeyboardKey::KeyS,
        "KeyT" => KeyboardKey::KeyT,
        "KeyU" => KeyboardKey::KeyU,
        "KeyV" => KeyboardKey::KeyV,
        "KeyW" => KeyboardKey::KeyW,
        "KeyX" => KeyboardKey::KeyX,
        "KeyY" => KeyboardKey::KeyY,
        "KeyZ" => KeyboardKey::KeyZ,
        "Digit0" => KeyboardKey::Digit0,
        "Digit1" => KeyboardKey::Digit1,
        "Digit2" => KeyboardKey::Digit2,
        "Digit3" => KeyboardKey::Digit3,
        "Digit4" => KeyboardKey::Digit4,
        "Digit5" => KeyboardKey::Digit5,
        "Digit6" => KeyboardKey::Digit6,
        "Digit7" => KeyboardKey::Digit7,
        "Digit8" => KeyboardKey::Digit8,
        "Digit9" => KeyboardKey::Digit9,
        "Enter" => KeyboardKey::Enter,
        "Escape" => KeyboardKey::Escape,
        "Space" => KeyboardKey::Space,
        "ShiftLeft" => KeyboardKey::ShiftLeft,
        "ShiftRight" => KeyboardKey::ShiftRight,
        _ => return None,
    })
}
