//! Native desktop controller adapter built on gilrs.
//!
//! This module is host-internal. It polls desktop gamepad state through
//! `gilrs`, translates the physical layout into `HostControllerFrame`, and
//! leaves portable player-button mapping and edge suppression to
//! `engine_core::host::controller`.

use engine_core::{
    host::controller::{
        HostControllerAxis, HostControllerButton, HostControllerFrame, HostControllerInput,
        HostControllerSlot,
    },
    PlayerId, ValidatedInputConfig, MAX_PLAYERS,
};
use gilrs::{Axis, Button, Gamepad, GamepadId, Gilrs};

use super::{player_button_index, PLAYER_BUTTONS, PLAYER_BUTTON_COUNT};

const MAX_CONTROLLER_EVENTS_PER_FRAME: usize = 256;

pub(super) struct NativeControllerInput {
    gilrs: Option<Gilrs>,
    mapper: HostControllerInput,
    player_count: usize,
    slot_ids: [Option<NativeGamepadId>; MAX_PLAYERS],
    event_cap_logged: bool,
    synthetic_frames: [Option<HostControllerFrame>; MAX_PLAYERS],
}

impl NativeControllerInput {
    pub(super) fn new(config: &ValidatedInputConfig) -> anyhow::Result<Self> {
        let gilrs = Gilrs::new()
            .map_err(|error| anyhow::anyhow!("{}", controller_backend_error_message(&error)))?;
        Ok(Self::from_parts(config, Some(gilrs)))
    }

    fn from_parts(config: &ValidatedInputConfig, gilrs: Option<Gilrs>) -> Self {
        Self {
            gilrs,
            mapper: HostControllerInput::new(config),
            player_count: config.player_count(),
            slot_ids: [None; MAX_PLAYERS],
            event_cap_logged: false,
            synthetic_frames: [None; MAX_PLAYERS],
        }
    }

    pub(super) fn accumulate(
        &mut self,
        player_previous_down: &mut [[bool; PLAYER_BUTTON_COUNT]],
        player_current_down: &mut [[bool; PLAYER_BUTTON_COUNT]],
    ) {
        self.mapper.begin_frame();
        if self.gilrs.is_some() {
            self.poll_gilrs();
        } else {
            self.poll_synthetic();
        }

        for player_index in 0..self.player_count {
            let player = PlayerId::from_index(player_index);
            for button in PLAYER_BUTTONS {
                let button_index = player_button_index(button);
                player_previous_down[player_index][button_index] |=
                    self.mapper.previous_down(player, button);
                player_current_down[player_index][button_index] |=
                    self.mapper.current_down(player, button);
            }
        }
    }

    pub(super) fn advance_frame(&mut self) {
        self.mapper.advance_frame();
    }

    pub(super) fn invalidate_current(&mut self) {
        self.mapper.invalidate_current();
    }

    fn poll_gilrs(&mut self) {
        self.drain_events();

        let mut connected_ids = [None; MAX_PLAYERS];
        let mut connected_count = 0;
        if let Some(gilrs) = self.gilrs.as_ref() {
            for (id, _) in gilrs.gamepads() {
                if connected_count >= MAX_PLAYERS {
                    break;
                }
                connected_ids[connected_count] = Some(id);
                connected_count += 1;
            }
        }

        for id in connected_ids.into_iter().flatten() {
            let Some(slot) = self.slot_for_gamepad(id) else {
                continue;
            };
            let Some(frame) = self.gilrs.as_ref().and_then(|gilrs| {
                gilrs
                    .connected_gamepad(id)
                    .map(|gamepad| frame_from_gamepad(&gamepad))
            }) else {
                continue;
            };
            self.mapper.set_slot_frame(slot, frame);
        }
    }

    fn drain_events(&mut self) {
        let Some(gilrs) = self.gilrs.as_mut() else {
            return;
        };
        let mut drained = 0;
        while drained < MAX_CONTROLLER_EVENTS_PER_FRAME {
            if gilrs.next_event().is_none() {
                return;
            }
            drained += 1;
        }
        if should_log_controller_event_cap(drained, self.event_cap_logged) {
            self.event_cap_logged = true;
            eprintln!(
                "native controller event drain reached {MAX_CONTROLLER_EVENTS_PER_FRAME} events in one frame; remaining events will be processed next frame"
            );
        }
    }

    fn poll_synthetic(&mut self) {
        for slot_index in 0..self.player_count {
            let Some(frame) = self.synthetic_frames[slot_index] else {
                continue;
            };
            self.mapper
                .set_slot_frame(HostControllerSlot::from_index(slot_index), frame);
        }
    }

    fn slot_for_gamepad(&mut self, id: GamepadId) -> Option<HostControllerSlot> {
        self.slot_for_native_id(NativeGamepadId(usize::from(id)))
    }

    fn slot_for_native_id(&mut self, id: NativeGamepadId) -> Option<HostControllerSlot> {
        if let Some(index) = self
            .slot_ids
            .iter()
            .position(|candidate| *candidate == Some(id))
        {
            return Some(HostControllerSlot::from_index(index));
        }
        let index = self.slot_ids.iter().position(Option::is_none)?;
        self.slot_ids[index] = Some(id);
        Some(HostControllerSlot::from_index(index))
    }

    #[cfg(test)]
    pub(super) fn new_for_test(config: &ValidatedInputConfig) -> Self {
        Self::from_parts(config, None)
    }

    #[cfg(test)]
    pub(super) fn set_button_for_test(
        &mut self,
        player: PlayerId,
        button: HostControllerButton,
        down: bool,
    ) {
        let index = player.index();
        let Some(frame) = self.synthetic_frames.get_mut(index) else {
            return;
        };
        let mut next = frame.unwrap_or_default();
        next.set_button(button, down);
        *frame = Some(next);
    }

    #[cfg(test)]
    fn set_axis_for_test(&mut self, player: PlayerId, axis: HostControllerAxis, value: f32) {
        let index = player.index();
        let Some(frame) = self.synthetic_frames.get_mut(index) else {
            return;
        };
        let mut next = frame.unwrap_or_default();
        next.set_normalized_axis(axis, value);
        *frame = Some(next);
    }

    #[cfg(test)]
    fn disconnect_for_test(&mut self, player: PlayerId) {
        if let Some(frame) = self.synthetic_frames.get_mut(player.index()) {
            *frame = None;
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct NativeGamepadId(usize);

fn controller_backend_error_message(error: &impl std::fmt::Display) -> String {
    format!(
        "native controller backend failed to initialize through gilrs: {error}. \
         Controller input cannot be sampled until the desktop controller service is available; \
         keyboard and pointer input are initialized by separate host adapters."
    )
}

fn should_log_controller_event_cap(drained: usize, already_logged: bool) -> bool {
    drained >= MAX_CONTROLLER_EVENTS_PER_FRAME && !already_logged
}

fn frame_from_gamepad(gamepad: &Gamepad<'_>) -> HostControllerFrame {
    let mut frame = HostControllerFrame::new();
    for (button, host_button) in GILRS_BUTTONS {
        frame.set_button(host_button, gamepad.is_pressed(button));
    }
    frame.set_normalized_axis(HostControllerAxis::LeftX, gamepad.value(Axis::LeftStickX));
    frame.set_normalized_axis(
        HostControllerAxis::LeftY,
        host_left_y(gamepad.value(Axis::LeftStickY)),
    );
    frame
}

/// gilrs reports stick Y up-positive; the shared mapper, like the web and
/// libretro hosts, treats negative Y as up.
fn host_left_y(gilrs_y: f32) -> f32 {
    -gilrs_y
}

const GILRS_BUTTONS: [(Button, HostControllerButton); 12] = [
    (Button::South, HostControllerButton::South),
    (Button::East, HostControllerButton::East),
    (Button::West, HostControllerButton::West),
    (Button::North, HostControllerButton::North),
    (Button::LeftTrigger, HostControllerButton::LeftShoulder),
    (Button::RightTrigger, HostControllerButton::RightShoulder),
    (Button::Select, HostControllerButton::Select),
    (Button::Start, HostControllerButton::Start),
    (Button::DPadUp, HostControllerButton::DpadUp),
    (Button::DPadDown, HostControllerButton::DpadDown),
    (Button::DPadLeft, HostControllerButton::DpadLeft),
    (Button::DPadRight, HostControllerButton::DpadRight),
];

#[cfg(test)]
mod tests {
    use super::*;
    use engine_core::{ButtonState, InputConfig, PlayerButton};

    #[test]
    fn controller_backend_error_message_names_remaining_input_paths() {
        let message = controller_backend_error_message(&"permission denied");
        assert!(message.contains("gilrs"));
        assert!(message.contains("permission denied"));
        assert!(message.contains("keyboard and pointer input"));
    }

    #[test]
    fn controller_event_cap_diagnostic_logs_once_when_cap_is_reached() {
        assert!(!should_log_controller_event_cap(
            MAX_CONTROLLER_EVENTS_PER_FRAME - 1,
            false
        ));
        assert!(should_log_controller_event_cap(
            MAX_CONTROLLER_EVENTS_PER_FRAME,
            false
        ));
        assert!(!should_log_controller_event_cap(
            MAX_CONTROLLER_EVENTS_PER_FRAME,
            true
        ));
    }

    #[test]
    fn pushing_the_left_stick_up_reads_as_up() {
        let config = InputConfig::default().validate().unwrap();
        let mut input = NativeControllerInput::new_for_test(&config);
        // gilrs: +1 is fully up.
        input.set_axis_for_test(PlayerId::P1, HostControllerAxis::LeftY, host_left_y(1.0));
        assert!(sample_button(&mut input, PlayerId::P1, PlayerButton::Up).is_down());
        input.set_axis_for_test(PlayerId::P1, HostControllerAxis::LeftY, host_left_y(-1.0));
        assert!(sample_button(&mut input, PlayerId::P1, PlayerButton::Down).is_down());
    }

    #[test]
    fn slot_policy_reuses_existing_ids_without_compaction() {
        let config = InputConfig::default().validate().unwrap();
        let mut input = NativeControllerInput::new_for_test(&config);

        let first = input
            .slot_for_native_id(NativeGamepadId(10))
            .expect("first gamepad should receive slot");
        let second = input
            .slot_for_native_id(NativeGamepadId(20))
            .expect("second gamepad should receive slot");

        assert_eq!(first, HostControllerSlot::from_index(0));
        assert_eq!(second, HostControllerSlot::from_index(1));
        assert_eq!(
            input.slot_for_native_id(NativeGamepadId(10)),
            Some(HostControllerSlot::from_index(0))
        );
        assert_eq!(
            input.slot_for_native_id(NativeGamepadId(20)),
            Some(HostControllerSlot::from_index(1))
        );
    }

    #[test]
    fn slot_policy_refuses_new_ids_after_slots_are_full() {
        let config = InputConfig::default().validate().unwrap();
        let mut input = NativeControllerInput::new_for_test(&config);

        for id in 0..MAX_PLAYERS {
            assert_eq!(
                input.slot_for_native_id(NativeGamepadId(id)),
                Some(HostControllerSlot::from_index(id))
            );
        }

        assert_eq!(input.slot_for_native_id(NativeGamepadId(usize::MAX)), None);
        assert_eq!(
            input.slot_for_native_id(NativeGamepadId(0)),
            Some(HostControllerSlot::from_index(0))
        );
    }

    fn sample_button(
        input: &mut NativeControllerInput,
        player: PlayerId,
        button: PlayerButton,
    ) -> ButtonState {
        let config = InputConfig::default().validate().unwrap();
        let mut previous = vec![[false; PLAYER_BUTTON_COUNT]; config.player_count()];
        let mut current = vec![[false; PLAYER_BUTTON_COUNT]; config.player_count()];
        input.accumulate(&mut previous, &mut current);
        let button_index = player_button_index(button);
        let state = ButtonState::from_down_transition(
            previous[player.index()][button_index],
            current[player.index()][button_index],
        );
        input.advance_frame();
        state
    }

    #[test]
    fn maps_standard_face_and_shoulder_buttons() {
        let config = InputConfig::default().validate().unwrap();
        let mut input = NativeControllerInput::new_for_test(&config);
        input.set_button_for_test(PlayerId::P1, HostControllerButton::South, true);
        input.set_button_for_test(PlayerId::P1, HostControllerButton::East, true);
        input.set_button_for_test(PlayerId::P1, HostControllerButton::LeftShoulder, true);

        assert!(sample_button(&mut input, PlayerId::P1, PlayerButton::A).pressed());
        assert!(sample_button(&mut input, PlayerId::P1, PlayerButton::B).is_down());
        assert!(sample_button(&mut input, PlayerId::P1, PlayerButton::C).is_down());
    }

    #[test]
    fn left_stick_and_dpad_drive_directions() {
        let config = InputConfig::default().validate().unwrap();
        let mut input = NativeControllerInput::new_for_test(&config);
        input.set_axis_for_test(PlayerId::P1, HostControllerAxis::LeftX, -0.8);
        input.set_button_for_test(PlayerId::P1, HostControllerButton::DpadUp, true);

        assert!(sample_button(&mut input, PlayerId::P1, PlayerButton::Left).pressed());
        assert!(sample_button(&mut input, PlayerId::P1, PlayerButton::Up).is_down());
    }

    #[test]
    fn disconnect_emits_one_release_edge_without_compaction() {
        let config = InputConfig::default().validate().unwrap();
        let mut input = NativeControllerInput::new_for_test(&config);
        input.set_button_for_test(PlayerId::P1, HostControllerButton::South, true);
        assert!(sample_button(&mut input, PlayerId::P1, PlayerButton::A).pressed());

        input.disconnect_for_test(PlayerId::P1);
        assert!(sample_button(&mut input, PlayerId::P1, PlayerButton::A).released());
        assert!(!sample_button(&mut input, PlayerId::P1, PlayerButton::A).is_down());
    }

    #[test]
    fn focus_invalidation_suppresses_until_raw_release() {
        let config = InputConfig::default().validate().unwrap();
        let mut input = NativeControllerInput::new_for_test(&config);
        input.set_button_for_test(PlayerId::P1, HostControllerButton::South, true);
        assert!(sample_button(&mut input, PlayerId::P1, PlayerButton::A).pressed());

        input.invalidate_current();
        assert!(sample_button(&mut input, PlayerId::P1, PlayerButton::A).released());
        assert!(!sample_button(&mut input, PlayerId::P1, PlayerButton::A).is_down());

        input.set_button_for_test(PlayerId::P1, HostControllerButton::South, false);
        assert!(!sample_button(&mut input, PlayerId::P1, PlayerButton::A).is_down());
        input.set_button_for_test(PlayerId::P1, HostControllerButton::South, true);
        assert!(sample_button(&mut input, PlayerId::P1, PlayerButton::A).pressed());
    }
}
