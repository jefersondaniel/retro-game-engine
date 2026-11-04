//! Host-facing controller frames and the default mapping into player buttons.
//!
//! Host runners translate platform pads (gilrs, the browser Gamepad API,
//! Android input events, the RetroPad) into `HostControllerFrame` values and
//! hand them to `host::input::HostInput`. This module owns the one default
//! mapping from physical buttons to the portable fighter labels; games that
//! want another layout read `ctx.input.controllers()` and map it themselves.

use crate::{ControllerAxis, ControllerButton, PlayerButton};

/// Stick travel past which the left stick reads as a direction.
pub const LEFT_STICK_DEADZONE: f32 = 0.35;

/// One controller's physical state at one moment.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HostControllerFrame {
    buttons: u32,
    axes: [f32; ControllerAxis::COUNT],
}

impl HostControllerFrame {
    pub const fn new() -> Self {
        Self {
            buttons: 0,
            axes: [0.0; ControllerAxis::COUNT],
        }
    }

    pub fn clear(&mut self) {
        *self = Self::new();
    }

    pub fn set_button(&mut self, button: ControllerButton, down: bool) {
        if down {
            self.buttons |= button.bit();
        } else {
            self.buttons &= !button.bit();
        }
    }

    /// Store a stick axis; Y must already grow downward. Non-finite values
    /// read as centered and the rest are clamped to `-1.0..=1.0`.
    pub fn set_normalized_axis(&mut self, axis: ControllerAxis, value: f32) {
        self.axes[axis.index()] = if value.is_finite() {
            value.clamp(-1.0, 1.0)
        } else {
            0.0
        };
    }

    pub fn button(&self, button: ControllerButton) -> bool {
        self.buttons & button.bit() != 0
    }

    pub fn axis(&self, axis: ControllerAxis) -> f32 {
        self.axes[axis.index()]
    }

    pub(crate) const fn buttons(&self) -> u32 {
        self.buttons
    }

    pub(crate) const fn axes(&self) -> [f32; ControllerAxis::COUNT] {
        self.axes
    }

    pub(crate) fn with_buttons_masked(mut self, mask: u32) -> Self {
        self.buttons &= !mask;
        self
    }

    /// Player buttons this frame holds under the default mapping, as a mask
    /// over `PlayerButton::index`.
    pub(crate) fn default_player_buttons(&self) -> u16 {
        PlayerButton::ALL
            .iter()
            .filter(|&&button| self.maps_to(button))
            .fold(0, |mask, button| mask | (1 << button.index()))
    }

    /// The default mapping: South→A, East→B, West→X, North→Y, L1→C, R1→Z,
    /// Start, Select, and the d-pad merged with the left stick past
    /// [`LEFT_STICK_DEADZONE`].
    fn maps_to(&self, button: PlayerButton) -> bool {
        let x = self.axis(ControllerAxis::LeftX);
        let y = self.axis(ControllerAxis::LeftY);
        match button {
            PlayerButton::Up => self.button(ControllerButton::DpadUp) || y < -LEFT_STICK_DEADZONE,
            PlayerButton::Down => {
                self.button(ControllerButton::DpadDown) || y > LEFT_STICK_DEADZONE
            }
            PlayerButton::Left => {
                self.button(ControllerButton::DpadLeft) || x < -LEFT_STICK_DEADZONE
            }
            PlayerButton::Right => {
                self.button(ControllerButton::DpadRight) || x > LEFT_STICK_DEADZONE
            }
            PlayerButton::A => self.button(ControllerButton::South),
            PlayerButton::B => self.button(ControllerButton::East),
            PlayerButton::C => self.button(ControllerButton::LeftShoulder),
            PlayerButton::X => self.button(ControllerButton::West),
            PlayerButton::Y => self.button(ControllerButton::North),
            PlayerButton::Z => self.button(ControllerButton::RightShoulder),
            PlayerButton::Start => self.button(ControllerButton::Start),
            PlayerButton::Select => self.button(ControllerButton::Select),
        }
    }

    /// True when no button is held and both sticks rest inside the deadzone.
    pub(crate) fn is_neutral(&self) -> bool {
        self.buttons == 0
            && self
                .axes
                .iter()
                .all(|value| value.abs() <= LEFT_STICK_DEADZONE)
    }
}

impl Default for HostControllerFrame {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mapped(frame: HostControllerFrame, button: PlayerButton) -> bool {
        frame.default_player_buttons() & (1 << button.index()) != 0
    }

    #[test]
    fn default_physical_mapping_covers_fighter_buttons() {
        let cases = [
            (ControllerButton::South, PlayerButton::A),
            (ControllerButton::East, PlayerButton::B),
            (ControllerButton::LeftShoulder, PlayerButton::C),
            (ControllerButton::West, PlayerButton::X),
            (ControllerButton::North, PlayerButton::Y),
            (ControllerButton::RightShoulder, PlayerButton::Z),
            (ControllerButton::Start, PlayerButton::Start),
            (ControllerButton::Select, PlayerButton::Select),
            (ControllerButton::DpadUp, PlayerButton::Up),
            (ControllerButton::DpadDown, PlayerButton::Down),
            (ControllerButton::DpadLeft, PlayerButton::Left),
            (ControllerButton::DpadRight, PlayerButton::Right),
        ];
        for (host_button, player_button) in cases {
            let mut frame = HostControllerFrame::new();
            frame.set_button(host_button, true);
            assert!(mapped(frame, player_button), "{host_button:?}");
            assert_eq!(frame.default_player_buttons().count_ones(), 1);
        }
        for unmapped in [
            ControllerButton::LeftTrigger,
            ControllerButton::RightTrigger,
            ControllerButton::LeftStick,
            ControllerButton::RightStick,
        ] {
            let mut frame = HostControllerFrame::new();
            frame.set_button(unmapped, true);
            assert_eq!(frame.default_player_buttons(), 0, "{unmapped:?}");
        }
    }

    #[test]
    fn left_stick_deadzone_uses_strict_thresholds_and_clamps_axes() {
        let mut frame = HostControllerFrame::new();
        frame.set_normalized_axis(ControllerAxis::LeftX, 0.35);
        frame.set_normalized_axis(ControllerAxis::LeftY, -0.35);
        assert!(!mapped(frame, PlayerButton::Right));
        assert!(!mapped(frame, PlayerButton::Up));

        frame.set_normalized_axis(ControllerAxis::LeftX, f32::INFINITY);
        frame.set_normalized_axis(ControllerAxis::LeftY, -1.4);
        assert_eq!(frame.axis(ControllerAxis::LeftX), 0.0);
        assert_eq!(frame.axis(ControllerAxis::LeftY), -1.0);
        assert!(!mapped(frame, PlayerButton::Right));
        assert!(mapped(frame, PlayerButton::Up));
    }

    #[test]
    fn right_stick_does_not_move_the_player() {
        let mut frame = HostControllerFrame::new();
        frame.set_normalized_axis(ControllerAxis::RightX, 1.0);
        frame.set_normalized_axis(ControllerAxis::RightY, 1.0);
        assert_eq!(frame.default_player_buttons(), 0);
        assert!(!frame.is_neutral());
    }

    #[test]
    fn dpad_and_left_stick_merge_directions() {
        let mut frame = HostControllerFrame::new();
        frame.set_button(ControllerButton::DpadLeft, true);
        frame.set_normalized_axis(ControllerAxis::LeftY, 0.8);
        assert!(mapped(frame, PlayerButton::Left));
        assert!(mapped(frame, PlayerButton::Down));
    }
}
