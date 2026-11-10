//! iOS controller rules: which slot a GameController pad gets, and how its
//! extended gamepad profile becomes one `HostControllerFrame`.
//!
//! This file holds only decisions, over plain values, so its tests run on
//! every host. Reading Apple's GameController framework lives in
//! `controller_ios.rs`.
//!
//! Apple facts these rules rest on (GameController framework documentation):
//! - `GCExtendedGamepad` names its buttons by position on an Xbox-style pad:
//!   `buttonA` is the bottom face button, `buttonB` the right one, `buttonX`
//!   the left one and `buttonY` the top one, whatever the pad prints on them.
//! - Thumbstick axes run from -1 to 1 with up positive; the engine's Y grows
//!   downward.
//! - `buttonMenu` is the pad's Start-like button and `buttonOptions` its
//!   Select-like one; `buttonOptions` and the stick buttons may be absent.

#![cfg_attr(not(target_os = "ios"), allow(dead_code))]

use engine_core::{
    host::controller::HostControllerFrame, ControllerAxis, ControllerButton, ControllerSlot,
    MAX_CONTROLLERS,
};

/// One frame of a pad's `GCExtendedGamepad` profile, as plain values.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) struct ExtendedGamepadState {
    pub button_a: bool,
    pub button_b: bool,
    pub button_x: bool,
    pub button_y: bool,
    pub left_shoulder: bool,
    pub right_shoulder: bool,
    pub left_trigger: bool,
    pub right_trigger: bool,
    pub button_options: bool,
    pub button_menu: bool,
    pub left_thumbstick_button: bool,
    pub right_thumbstick_button: bool,
    pub dpad_up: bool,
    pub dpad_down: bool,
    pub dpad_left: bool,
    pub dpad_right: bool,
    /// Thumbstick values as the framework gives them, up positive.
    pub left_thumbstick: StickValue,
    pub right_thumbstick: StickValue,
}

/// One thumbstick, as the framework gives it.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) struct StickValue {
    pub x: f32,
    /// Up is positive.
    pub y: f32,
}

impl ExtendedGamepadState {
    pub(super) fn frame(&self) -> HostControllerFrame {
        let mut frame = HostControllerFrame::new();
        for (down, button) in [
            (self.button_a, ControllerButton::South),
            (self.button_b, ControllerButton::East),
            (self.button_x, ControllerButton::West),
            (self.button_y, ControllerButton::North),
            (self.left_shoulder, ControllerButton::LeftShoulder),
            (self.right_shoulder, ControllerButton::RightShoulder),
            (self.left_trigger, ControllerButton::LeftTrigger),
            (self.right_trigger, ControllerButton::RightTrigger),
            (self.button_options, ControllerButton::Select),
            (self.button_menu, ControllerButton::Start),
            (self.left_thumbstick_button, ControllerButton::LeftStick),
            (self.right_thumbstick_button, ControllerButton::RightStick),
            (self.dpad_up, ControllerButton::DpadUp),
            (self.dpad_down, ControllerButton::DpadDown),
            (self.dpad_left, ControllerButton::DpadLeft),
            (self.dpad_right, ControllerButton::DpadRight),
        ] {
            frame.set_button(button, down);
        }
        let sticks = [
            (
                self.left_thumbstick,
                ControllerAxis::LeftX,
                ControllerAxis::LeftY,
            ),
            (
                self.right_thumbstick,
                ControllerAxis::RightX,
                ControllerAxis::RightY,
            ),
        ];
        for (stick, x, y) in sticks {
            frame.set_normalized_axis(x, stick.x);
            frame.set_normalized_axis(y, -stick.y);
        }
        frame
    }
}

/// Which pad is in which slot, by an identity the framework keeps for as
/// long as the pad is connected (the controller object). A new pad takes the
/// first free slot, reusing freed ones, as on Android.
#[derive(Debug)]
pub(super) struct PadSlots<Id> {
    slots: [Option<Id>; MAX_CONTROLLERS],
}

impl<Id: Copy + PartialEq> Default for PadSlots<Id> {
    fn default() -> Self {
        Self {
            slots: [None; MAX_CONTROLLERS],
        }
    }
}

impl<Id: Copy + PartialEq> PadSlots<Id> {
    /// The slot `id` is in, if any.
    pub(super) fn slot_of(&self, id: Id) -> Option<ControllerSlot> {
        self.slots
            .iter()
            .position(|slot| *slot == Some(id))
            .map(ControllerSlot::from_index)
    }

    /// Puts `id` in the first free slot. `None` when every slot is taken; the
    /// pad is then left out until one frees.
    pub(super) fn assign(&mut self, id: Id) -> Option<ControllerSlot> {
        if let Some(slot) = self.slot_of(id) {
            return Some(slot);
        }
        let index = self.slots.iter().position(Option::is_none)?;
        self.slots[index] = Some(id);
        Some(ControllerSlot::from_index(index))
    }

    /// Frees every slot whose pad `is_present` no longer lists, calling
    /// `released` for each.
    pub(super) fn release_missing(
        &mut self,
        mut is_present: impl FnMut(Id) -> bool,
        mut released: impl FnMut(ControllerSlot),
    ) {
        for (index, slot) in self.slots.iter_mut().enumerate() {
            if slot.is_some_and(|id| !is_present(id)) {
                *slot = None;
                released(ControllerSlot::from_index(index));
            }
        }
    }

    /// The pads in their slots, in slot order.
    pub(super) fn occupied(&self) -> impl Iterator<Item = (ControllerSlot, Id)> + '_ {
        self.slots
            .iter()
            .enumerate()
            .filter_map(|(index, slot)| slot.map(|id| (ControllerSlot::from_index(index), id)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn face_buttons_follow_their_position() {
        let state = ExtendedGamepadState {
            button_a: true,
            button_y: true,
            ..ExtendedGamepadState::default()
        };
        let frame = state.frame();
        assert!(frame.button(ControllerButton::South), "A is the bottom one");
        assert!(frame.button(ControllerButton::North));
        assert!(!frame.button(ControllerButton::East));
        assert!(!frame.button(ControllerButton::West));

        let menu = ExtendedGamepadState {
            button_menu: true,
            button_options: true,
            ..ExtendedGamepadState::default()
        }
        .frame();
        assert!(menu.button(ControllerButton::Start));
        assert!(menu.button(ControllerButton::Select));
    }

    #[test]
    fn stick_up_reads_negative_as_the_engine_counts() {
        let state = ExtendedGamepadState {
            left_thumbstick: StickValue { x: 0.5, y: 1.0 },
            right_thumbstick: StickValue { x: -1.0, y: -0.25 },
            ..ExtendedGamepadState::default()
        };
        let frame = state.frame();
        assert_eq!(frame.axis(ControllerAxis::LeftX), 0.5);
        assert_eq!(frame.axis(ControllerAxis::LeftY), -1.0);
        assert_eq!(frame.axis(ControllerAxis::RightX), -1.0);
        assert_eq!(frame.axis(ControllerAxis::RightY), 0.25);
    }

    #[test]
    fn new_pads_take_the_first_free_slot_and_leaving_frees_it() {
        let mut slots = PadSlots::<u32>::default();
        assert_eq!(slots.assign(7), Some(ControllerSlot::from_index(0)));
        assert_eq!(slots.assign(9), Some(ControllerSlot::from_index(1)));
        assert_eq!(slots.assign(7), Some(ControllerSlot::from_index(0)), "kept");

        let mut released = Vec::new();
        slots.release_missing(|id| id == 9, |slot| released.push(slot));
        assert_eq!(released, [ControllerSlot::from_index(0)]);
        assert_eq!(slots.slot_of(7), None);
        assert_eq!(
            slots.assign(11),
            Some(ControllerSlot::from_index(0)),
            "reused"
        );
        assert_eq!(
            slots.occupied().collect::<Vec<_>>(),
            [
                (ControllerSlot::from_index(0), 11),
                (ControllerSlot::from_index(1), 9)
            ]
        );
    }

    #[test]
    fn a_pad_past_the_last_slot_waits() {
        let mut slots = PadSlots::<usize>::default();
        for id in 0..MAX_CONTROLLERS {
            assert!(slots.assign(id).is_some());
        }
        assert_eq!(slots.assign(MAX_CONTROLLERS), None);
    }
}
