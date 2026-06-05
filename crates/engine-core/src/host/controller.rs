//! Host-facing controller mapping for portable player input.
//!
//! Host runners translate platform-specific controller data into
//! `HostControllerFrame` values, then this module maps those physical controls
//! into the framework's portable `PlayerButton` snapshots. This is not a
//! game-facing binding API: browser, libretro, desktop, and mobile adapters may
//! share it, but games should continue to use `InputConfig`, `ActionBinding`,
//! and `ctx.input.players()`.

use crate::{PlayerButton, PlayerId, ValidatedInputConfig};

const PLAYER_BUTTONS: [PlayerButton; PLAYER_BUTTON_COUNT] = [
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
const PLAYER_BUTTON_COUNT: usize = 12;
const HOST_BUTTON_COUNT: usize = 12;
const HOST_AXIS_COUNT: usize = 2;
const LEFT_STICK_DEADZONE: f32 = 0.35;

/// Zero-based host controller slot, port, or browser gamepad index.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct HostControllerSlot(usize);

impl HostControllerSlot {
    pub const fn from_index(index: usize) -> Self {
        Self(index)
    }

    pub const fn index(self) -> usize {
        self.0
    }
}

/// Physical controller buttons before mapping into portable fighter labels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum HostControllerButton {
    South,
    East,
    West,
    North,
    LeftShoulder,
    RightShoulder,
    Select,
    Start,
    DpadUp,
    DpadDown,
    DpadLeft,
    DpadRight,
}

impl HostControllerButton {
    const fn index(self) -> usize {
        self as usize
    }
}

/// Normalized physical controller axes before deadzone processing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum HostControllerAxis {
    LeftX,
    LeftY,
}

impl HostControllerAxis {
    const fn index(self) -> usize {
        self as usize
    }
}

/// One host controller's current physical state for a frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HostControllerFrame {
    buttons: [bool; HOST_BUTTON_COUNT],
    axes: [f32; HOST_AXIS_COUNT],
}

impl HostControllerFrame {
    pub const fn new() -> Self {
        Self {
            buttons: [false; HOST_BUTTON_COUNT],
            axes: [0.0; HOST_AXIS_COUNT],
        }
    }

    pub fn clear(&mut self) {
        *self = Self::new();
    }

    pub fn set_button(&mut self, button: HostControllerButton, down: bool) {
        self.buttons[button.index()] = down;
    }

    pub fn set_normalized_axis(&mut self, axis: HostControllerAxis, value: f32) {
        self.axes[axis.index()] = if value.is_finite() {
            value.clamp(-1.0, 1.0)
        } else {
            0.0
        };
    }

    fn button(self, button: HostControllerButton) -> bool {
        self.buttons[button.index()]
    }

    fn axis(self, axis: HostControllerAxis) -> f32 {
        self.axes[axis.index()]
    }
}

impl Default for HostControllerFrame {
    fn default() -> Self {
        Self::new()
    }
}

/// Retained controller mapper shared by host runners.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostControllerInput {
    player_count: usize,
    current_down: Vec<[bool; PLAYER_BUTTON_COUNT]>,
    previous_down: Vec<[bool; PLAYER_BUTTON_COUNT]>,
    ignore_until_released: Vec<[bool; PLAYER_BUTTON_COUNT]>,
    slot_seen_this_frame: Vec<bool>,
}

impl HostControllerInput {
    pub fn new(input_config: &ValidatedInputConfig) -> Self {
        let player_count = input_config.player_count();
        Self {
            player_count,
            current_down: vec![[false; PLAYER_BUTTON_COUNT]; player_count],
            previous_down: vec![[false; PLAYER_BUTTON_COUNT]; player_count],
            ignore_until_released: vec![[false; PLAYER_BUTTON_COUNT]; player_count],
            slot_seen_this_frame: vec![false; player_count],
        }
    }

    pub fn begin_frame(&mut self) {
        for player in &mut self.current_down {
            *player = [false; PLAYER_BUTTON_COUNT];
        }
        for seen in &mut self.slot_seen_this_frame {
            *seen = false;
        }
    }

    pub fn set_slot_frame(&mut self, slot: HostControllerSlot, frame: HostControllerFrame) {
        let player_index = slot.index();
        if player_index >= self.player_count {
            return;
        }
        self.slot_seen_this_frame[player_index] = true;

        for (button_index, button) in PLAYER_BUTTONS.into_iter().enumerate() {
            let raw_down = mapped_button_down(frame, button);
            let suppressed = &mut self.ignore_until_released[player_index][button_index];
            if *suppressed {
                if !raw_down {
                    *suppressed = false;
                }
                continue;
            }
            self.current_down[player_index][button_index] |= raw_down;
        }
    }

    pub fn current_down(&self, player: PlayerId, button: PlayerButton) -> bool {
        self.player_button_down(&self.current_down, player, button)
    }

    pub fn previous_down(&self, player: PlayerId, button: PlayerButton) -> bool {
        self.player_button_down(&self.previous_down, player, button)
    }

    pub fn invalidate_current(&mut self) {
        for player_index in 0..self.player_count {
            for button_index in 0..PLAYER_BUTTON_COUNT {
                if self.current_down[player_index][button_index] {
                    self.ignore_until_released[player_index][button_index] = true;
                }
                self.current_down[player_index][button_index] = false;
            }
        }
    }

    pub fn advance_frame(&mut self) {
        for player_index in 0..self.player_count {
            if !self.slot_seen_this_frame[player_index] {
                self.ignore_until_released[player_index] = [false; PLAYER_BUTTON_COUNT];
            }
        }
        self.previous_down.copy_from_slice(&self.current_down);
    }

    fn player_button_down(
        &self,
        states: &[[bool; PLAYER_BUTTON_COUNT]],
        player: PlayerId,
        button: PlayerButton,
    ) -> bool {
        states
            .get(player.index())
            .and_then(|buttons| player_button_index(button).map(|index| buttons[index]))
            .unwrap_or(false)
    }
}

fn player_button_index(button: PlayerButton) -> Option<usize> {
    PLAYER_BUTTONS
        .iter()
        .position(|&candidate| candidate == button)
}

fn mapped_button_down(frame: HostControllerFrame, button: PlayerButton) -> bool {
    match button {
        PlayerButton::Up => {
            frame.button(HostControllerButton::DpadUp)
                || frame.axis(HostControllerAxis::LeftY) < -LEFT_STICK_DEADZONE
        }
        PlayerButton::Down => {
            frame.button(HostControllerButton::DpadDown)
                || frame.axis(HostControllerAxis::LeftY) > LEFT_STICK_DEADZONE
        }
        PlayerButton::Left => {
            frame.button(HostControllerButton::DpadLeft)
                || frame.axis(HostControllerAxis::LeftX) < -LEFT_STICK_DEADZONE
        }
        PlayerButton::Right => {
            frame.button(HostControllerButton::DpadRight)
                || frame.axis(HostControllerAxis::LeftX) > LEFT_STICK_DEADZONE
        }
        PlayerButton::A => frame.button(HostControllerButton::South),
        PlayerButton::B => frame.button(HostControllerButton::East),
        PlayerButton::C => frame.button(HostControllerButton::LeftShoulder),
        PlayerButton::X => frame.button(HostControllerButton::West),
        PlayerButton::Y => frame.button(HostControllerButton::North),
        PlayerButton::Z => frame.button(HostControllerButton::RightShoulder),
        PlayerButton::Start => frame.button(HostControllerButton::Start),
        PlayerButton::Select => frame.button(HostControllerButton::Select),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{InputConfig, MAX_PLAYERS};

    fn config(player_count: usize) -> ValidatedInputConfig {
        InputConfig::default()
            .with_player_count(player_count)
            .validate()
            .unwrap()
    }

    fn one_frame(input: &mut HostControllerInput, slot: usize, frame: HostControllerFrame) {
        input.begin_frame();
        input.set_slot_frame(HostControllerSlot::from_index(slot), frame);
    }

    #[test]
    fn default_physical_mapping_covers_fighter_buttons() {
        let cases = [
            (HostControllerButton::South, PlayerButton::A),
            (HostControllerButton::East, PlayerButton::B),
            (HostControllerButton::LeftShoulder, PlayerButton::C),
            (HostControllerButton::West, PlayerButton::X),
            (HostControllerButton::North, PlayerButton::Y),
            (HostControllerButton::RightShoulder, PlayerButton::Z),
            (HostControllerButton::Start, PlayerButton::Start),
            (HostControllerButton::Select, PlayerButton::Select),
            (HostControllerButton::DpadUp, PlayerButton::Up),
            (HostControllerButton::DpadDown, PlayerButton::Down),
            (HostControllerButton::DpadLeft, PlayerButton::Left),
            (HostControllerButton::DpadRight, PlayerButton::Right),
        ];

        for (host_button, player_button) in cases {
            let mut input = HostControllerInput::new(&config(1));
            let mut frame = HostControllerFrame::new();
            frame.set_button(host_button, true);
            one_frame(&mut input, 0, frame);
            assert!(input.current_down(PlayerId::P1, player_button));
        }
    }

    #[test]
    fn left_stick_deadzone_uses_strict_thresholds_and_clamps_axes() {
        let mut input = HostControllerInput::new(&config(1));
        let mut frame = HostControllerFrame::new();
        frame.set_normalized_axis(HostControllerAxis::LeftX, 0.35);
        frame.set_normalized_axis(HostControllerAxis::LeftY, -0.35);
        one_frame(&mut input, 0, frame);
        assert!(!input.current_down(PlayerId::P1, PlayerButton::Right));
        assert!(!input.current_down(PlayerId::P1, PlayerButton::Up));

        frame.set_normalized_axis(HostControllerAxis::LeftX, f32::INFINITY);
        frame.set_normalized_axis(HostControllerAxis::LeftY, -1.4);
        one_frame(&mut input, 0, frame);
        assert!(!input.current_down(PlayerId::P1, PlayerButton::Right));
        assert!(input.current_down(PlayerId::P1, PlayerButton::Up));
    }

    #[test]
    fn dpad_and_left_stick_merge_directions() {
        let mut input = HostControllerInput::new(&config(1));
        let mut frame = HostControllerFrame::new();
        frame.set_button(HostControllerButton::DpadLeft, true);
        frame.set_normalized_axis(HostControllerAxis::LeftY, 0.8);
        one_frame(&mut input, 0, frame);
        assert!(input.current_down(PlayerId::P1, PlayerButton::Left));
        assert!(input.current_down(PlayerId::P1, PlayerButton::Down));
    }

    #[test]
    fn slot_index_maps_to_same_player_without_compaction() {
        let mut input = HostControllerInput::new(&config(3));
        let mut frame = HostControllerFrame::new();
        frame.set_button(HostControllerButton::South, true);
        one_frame(&mut input, 2, frame);
        assert!(!input.current_down(PlayerId::P1, PlayerButton::A));
        assert!(!input.current_down(PlayerId::P2, PlayerButton::A));
        assert!(input.current_down(PlayerId::P3, PlayerButton::A));
    }

    #[test]
    fn out_of_range_slots_and_players_default_up() {
        let mut input = HostControllerInput::new(&config(1));
        let mut frame = HostControllerFrame::new();
        frame.set_button(HostControllerButton::South, true);
        one_frame(&mut input, 1, frame);
        assert!(!input.current_down(PlayerId::P1, PlayerButton::A));
        assert!(!input.current_down(PlayerId::P2, PlayerButton::A));
        assert!(!input.previous_down(PlayerId::P2, PlayerButton::A));
    }

    #[test]
    fn lifecycle_retains_previous_until_advanced() {
        let mut input = HostControllerInput::new(&config(1));
        let mut frame = HostControllerFrame::new();
        frame.set_button(HostControllerButton::South, true);

        input.begin_frame();
        input.set_slot_frame(HostControllerSlot::from_index(0), frame);
        assert!(input.current_down(PlayerId::P1, PlayerButton::A));
        assert!(!input.previous_down(PlayerId::P1, PlayerButton::A));

        input.advance_frame();
        input.begin_frame();
        assert!(!input.current_down(PlayerId::P1, PlayerButton::A));
        assert!(input.previous_down(PlayerId::P1, PlayerButton::A));
    }

    #[test]
    fn missing_slot_releases_once_then_stays_up() {
        let mut input = HostControllerInput::new(&config(1));
        let mut frame = HostControllerFrame::new();
        frame.set_button(HostControllerButton::South, true);
        one_frame(&mut input, 0, frame);
        input.advance_frame();

        input.begin_frame();
        assert!(input.previous_down(PlayerId::P1, PlayerButton::A));
        assert!(!input.current_down(PlayerId::P1, PlayerButton::A));
        input.advance_frame();

        input.begin_frame();
        assert!(!input.previous_down(PlayerId::P1, PlayerButton::A));
        assert!(!input.current_down(PlayerId::P1, PlayerButton::A));
    }

    #[test]
    fn invalidation_suppresses_held_controls_until_released() {
        let mut input = HostControllerInput::new(&config(1));
        let mut frame = HostControllerFrame::new();
        frame.set_button(HostControllerButton::South, true);
        one_frame(&mut input, 0, frame);
        input.advance_frame();

        input.invalidate_current();
        input.begin_frame();
        input.set_slot_frame(HostControllerSlot::from_index(0), frame);
        assert!(input.previous_down(PlayerId::P1, PlayerButton::A));
        assert!(!input.current_down(PlayerId::P1, PlayerButton::A));
        input.advance_frame();

        input.begin_frame();
        input.set_slot_frame(HostControllerSlot::from_index(0), frame);
        assert!(!input.current_down(PlayerId::P1, PlayerButton::A));

        frame.set_button(HostControllerButton::South, false);
        one_frame(&mut input, 0, frame);
        input.advance_frame();
        frame.set_button(HostControllerButton::South, true);
        one_frame(&mut input, 0, frame);
        assert!(input.current_down(PlayerId::P1, PlayerButton::A));
    }

    #[test]
    fn retained_controller_input_reuses_storage_after_warmup() {
        let config = config(MAX_PLAYERS);
        let mut input = HostControllerInput::new(&config);
        let mut frame = HostControllerFrame::new();
        frame.set_button(HostControllerButton::South, true);
        frame.set_normalized_axis(HostControllerAxis::LeftX, 1.0);

        one_frame(&mut input, MAX_PLAYERS - 1, frame);
        input.advance_frame();
        let allocations = crate::allocation_counter::count_allocations(|| {
            for _ in 0..16 {
                one_frame(&mut input, MAX_PLAYERS - 1, frame);
                assert!(input.current_down(PlayerId::from_index(MAX_PLAYERS - 1), PlayerButton::A));
                input.advance_frame();
            }
        });

        assert_eq!(allocations, 0);
    }
}
