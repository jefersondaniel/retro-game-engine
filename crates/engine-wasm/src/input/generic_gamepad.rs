//! The layout a browser pad without the standard mapping is read with.
//!
//! When a browser knows a pad it remaps it to the W3C standard layout and
//! says `mapping == "standard"`; any other pad (many arcade sticks, generic
//! USB pads, adapters) reports its elements in the device's own order, with
//! an empty `mapping`. Reading those as disconnected left them unusable, so
//! they are read with the order most such devices share instead: the button
//! order of DirectInput-style pads and arcade sticks, which community SDL
//! mappings for those pads give as `a:b1,b:b2,x:b0,y:b3`.
//!
//! - Buttons 0-3 are West, South, East, North (Square, Cross, Circle,
//!   Triangle; X, A, B, Y), then 4-5 the shoulders, 6-7 the triggers, 8-9
//!   Select and Start, 10-11 the stick buttons. Past 3 this matches the
//!   standard layout. Later buttons (often Home) are left out, as the
//!   standard layout's center button is.
//! - Axes 0 and 1 are the left stick. Pads disagree on where a right stick
//!   is (Z and Rz, or Rx and Ry), so it reads centered.
//! - A hat switch becomes the D-pad. Chromium reports a hat as one axis
//!   whose value runs from -1 (up) clockwise to 1 (up and left) in eight
//!   steps of 2/7, and above 1 while it is released. A plain axis never goes
//!   past 1, so an axis is taken for a hat once it has read the released
//!   value, and only values on a step press directions; a resting plain
//!   axis, at 0, is between steps. Browsers that report a hat as two plain
//!   axes give it as a stick when those are axes 0 and 1.
//!
//! A pad the known-pad tables have a layout for is read with that instead
//! (`known_gamepad.rs`), which on Windows and macOS still finds its hat axis
//! here. A game that knows a pad better reads `ctx.input.controllers()` and
//! maps it itself, as on every host.

use super::hat_directions::HatDirections;
use engine_core::{host::controller::HostControllerFrame, ControllerAxis, ControllerButton};

/// The buttons of a pad without the standard mapping, by index.
const GENERIC_BUTTONS: [(u32, ControllerButton); 12] = [
    (0, ControllerButton::West),
    (1, ControllerButton::South),
    (2, ControllerButton::East),
    (3, ControllerButton::North),
    (4, ControllerButton::LeftShoulder),
    (5, ControllerButton::RightShoulder),
    (6, ControllerButton::LeftTrigger),
    (7, ControllerButton::RightTrigger),
    (8, ControllerButton::Select),
    (9, ControllerButton::Start),
    (10, ControllerButton::LeftStick),
    (11, ControllerButton::RightStick),
];

/// Axes past this index are never taken for hats; masks are one bit per
/// axis.
const MAX_HAT_AXES: u32 = u32::BITS;

/// Steps of a hat axis, from -1 to 1: up, then clockwise to up and left.
const HAT_STEPS: f32 = 7.0;

/// How far from a step a hat value may be and still press it: a quarter
/// step, well clear of a resting plain axis (half a step from the nearest).
const HAT_STEP_TOLERANCE: f32 = 0.25 * 2.0 / HAT_STEPS;

/// The directions each hat step presses, from up clockwise.
const HAT_DIRECTIONS: [HatDirections; 8] = [
    HatDirections::UP,
    HatDirections::UP.union(HatDirections::RIGHT),
    HatDirections::RIGHT,
    HatDirections::DOWN.union(HatDirections::RIGHT),
    HatDirections::DOWN,
    HatDirections::DOWN.union(HatDirections::LEFT),
    HatDirections::LEFT,
    HatDirections::UP.union(HatDirections::LEFT),
];

/// What one slot has learned about its pad: which axes are hats. Cleared
/// when the slot's pad leaves.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct GenericGamepad {
    hat_axes: u32,
}

impl GenericGamepad {
    pub(super) fn forget(&mut self) {
        *self = Self::default();
    }

    /// Whether axis `index` has been taken for a hat.
    pub(super) fn is_hat(&self, index: u32) -> bool {
        index < MAX_HAT_AXES && self.hat_axes & (1 << index) != 0
    }

    /// Takes `index` for a hat once it reads the released value.
    fn learn(&mut self, index: u32, value: f32) {
        if index < MAX_HAT_AXES && is_released_hat(value) {
            self.hat_axes |= 1 << index;
        }
    }

    /// One frame of the pad, from its button and axis readers and its axis
    /// count.
    pub(super) fn frame(
        &mut self,
        mut button_pressed: impl FnMut(u32) -> bool,
        mut axis_value: impl FnMut(u32) -> f32,
        axis_count: u32,
    ) -> HostControllerFrame {
        let mut frame = HostControllerFrame::new();
        for (index, button) in GENERIC_BUTTONS {
            frame.set_button(button, button_pressed(index));
        }
        self.hat_directions(&mut axis_value, axis_count)
            .press_dpad(&mut frame);
        for (index, axis) in [(0, ControllerAxis::LeftX), (1, ControllerAxis::LeftY)] {
            if index < axis_count && !self.is_hat(index) {
                frame.set_normalized_axis(axis, axis_value(index));
            }
        }
        frame
    }

    /// Learns which axes are hats, from one frame of the pad's axes, and
    /// gives the directions all of its hat axes press.
    pub(super) fn hat_directions(
        &mut self,
        mut axis_value: impl FnMut(u32) -> f32,
        axis_count: u32,
    ) -> HatDirections {
        let mut directions = HatDirections::NONE;
        for index in 0..axis_count.min(MAX_HAT_AXES) {
            let value = axis_value(index);
            self.learn(index, value);
            if self.is_hat(index) {
                if let Some(step) = hat_step(value) {
                    directions = directions.union(HAT_DIRECTIONS[step]);
                }
            }
        }
        directions
    }
}

fn is_released_hat(value: f32) -> bool {
    value.is_finite() && value > 1.0 + HAT_STEP_TOLERANCE
}

/// The step a hat value is on, from 0 (up) clockwise, or `None` between
/// steps or released.
fn hat_step(value: f32) -> Option<usize> {
    if !value.is_finite() {
        return None;
    }
    let position = (value + 1.0) * HAT_STEPS / 2.0;
    let step = position.round();
    let on_step = (position - step).abs() * 2.0 / HAT_STEPS <= HAT_STEP_TOLERANCE;
    (on_step && (0.0..=HAT_STEPS).contains(&step)).then_some(step as usize)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A hat's value at `step`, as Chromium reports it.
    fn hat(step: u32) -> f32 {
        -1.0 + 2.0 * step as f32 / HAT_STEPS
    }

    const RELEASED_HAT: f32 = 1.0 + 2.0 / HAT_STEPS;

    fn read(pad: &mut GenericGamepad, buttons: &[u32], axes: &[f32]) -> HostControllerFrame {
        pad.frame(
            |index| buttons.contains(&index),
            |index| axes.get(index as usize).copied().unwrap_or(0.0),
            axes.len() as u32,
        )
    }

    #[test]
    fn buttons_follow_the_directinput_order() {
        let mut pad = GenericGamepad::default();
        for (index, button) in GENERIC_BUTTONS {
            let frame = read(&mut pad, &[index], &[]);
            assert!(frame.button(button), "{index}: {button:?}");
        }
        let frame = read(&mut pad, &[1], &[]);
        assert!(frame.button(ControllerButton::South), "Cross confirms");
        assert!(!frame.button(ControllerButton::East));
        let frame = read(&mut pad, &[12, 15], &[]);
        assert_eq!(frame, HostControllerFrame::new(), "past the layout");
    }

    #[test]
    fn the_first_two_axes_are_the_left_stick() {
        let mut pad = GenericGamepad::default();
        let frame = read(&mut pad, &[], &[-0.75, 0.5, 0.9, 0.9]);
        assert_eq!(frame.axis(ControllerAxis::LeftX), -0.75);
        assert_eq!(frame.axis(ControllerAxis::LeftY), 0.5);
        assert_eq!(frame.axis(ControllerAxis::RightX), 0.0, "no right stick");
    }

    #[test]
    fn a_hat_axis_presses_the_dpad_once_it_has_read_released() {
        let mut axes = [0.0; 10];
        let mut pad = GenericGamepad::default();
        axes[9] = hat(4);
        let frame = read(&mut pad, &[], &axes);
        assert!(
            !frame.button(ControllerButton::DpadDown),
            "not known as a hat yet"
        );

        axes[9] = RELEASED_HAT;
        assert_eq!(read(&mut pad, &[], &axes), HostControllerFrame::new());
        let expected = [
            (0, vec![ControllerButton::DpadUp]),
            (
                1,
                vec![ControllerButton::DpadUp, ControllerButton::DpadRight],
            ),
            (2, vec![ControllerButton::DpadRight]),
            (
                3,
                vec![ControllerButton::DpadDown, ControllerButton::DpadRight],
            ),
            (4, vec![ControllerButton::DpadDown]),
            (
                5,
                vec![ControllerButton::DpadDown, ControllerButton::DpadLeft],
            ),
            (6, vec![ControllerButton::DpadLeft]),
            (
                7,
                vec![ControllerButton::DpadUp, ControllerButton::DpadLeft],
            ),
        ];
        for (step, buttons) in expected {
            axes[9] = hat(step);
            let frame = read(&mut pad, &[], &axes);
            let mut alone = HostControllerFrame::new();
            for button in buttons {
                alone.set_button(button, true);
            }
            assert_eq!(frame, alone, "step {step}");
        }
        axes[9] = RELEASED_HAT;
        assert_eq!(read(&mut pad, &[], &axes), HostControllerFrame::new());
    }

    #[test]
    fn a_hat_at_the_stick_axes_is_not_a_stick() {
        let mut pad = GenericGamepad::default();
        read(&mut pad, &[], &[RELEASED_HAT, 0.0]);
        let frame = read(&mut pad, &[], &[hat(6), 0.0]);
        assert!(frame.button(ControllerButton::DpadLeft));
        assert_eq!(frame.axis(ControllerAxis::LeftX), 0.0);
    }

    #[test]
    fn plain_axes_never_become_hats() {
        let mut pad = GenericGamepad::default();
        for value in [0.0, 1.0, -1.0, 0.5, f32::NAN, f32::INFINITY] {
            read(&mut pad, &[], &[0.0, 0.0, value]);
        }
        let frame = read(&mut pad, &[], &[0.0, 0.0, hat(4)]);
        assert_eq!(frame, HostControllerFrame::new());
    }

    #[test]
    fn values_between_steps_press_nothing() {
        assert_eq!(hat_step(0.0), None, "a resting plain axis");
        assert_eq!(hat_step(hat(4)), Some(4));
        assert_eq!(hat_step(hat(4) + 0.03), Some(4));
        assert_eq!(hat_step(hat(4) + 1.0 / HAT_STEPS), None);
        assert_eq!(hat_step(RELEASED_HAT), None);
        assert_eq!(hat_step(-1.5), None);
    }

    #[test]
    fn a_new_pad_starts_with_nothing_learned() {
        let mut pad = GenericGamepad::default();
        read(&mut pad, &[], &[0.0, 0.0, RELEASED_HAT]);
        pad.forget();
        assert_eq!(pad, GenericGamepad::default());
    }
}
