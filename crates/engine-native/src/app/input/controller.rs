//! Native desktop controller adapter built on gilrs.
//!
//! This module is host-internal. It drains gilrs events in order, reads the
//! pad's state after each one into a `HostControllerFrame`, and hands frames,
//! connections, and gilrs timestamps to `engine_core::host::input`, which owns
//! mapping, edges, and events. A per-frame pass afterwards catches pads that
//! were connected before startup or events past the drain cap.
//!
//! Slots: a new pad takes the first free slot and keeps it while connected;
//! a disconnect frees the slot for the next pad, and drops its rumble effects
//! (`gilrs_rumble.rs`).

use engine_core::{
    host::{
        controller::HostControllerFrame,
        input::HostInput,
        rumble::{take_requests, RumbleRequest},
    },
    log, ControllerAxis, ControllerButton, ControllerSlot, Rumble, MAX_CONTROLLERS,
};
use gilrs::{Axis, Button, EventType, Gamepad, GamepadId, Gilrs};

use super::gilrs_rumble::PadMotors;
use super::NativeClock;

const MAX_CONTROLLER_EVENTS_PER_FRAME: usize = 256;

pub(super) struct NativeControllerInput {
    gilrs: Option<Gilrs>,
    slot_ids: [Option<NativeGamepadId>; MAX_CONTROLLERS],
    /// Each slot's rumble effects, made the first time it rumbles.
    motors: [Option<PadMotors>; MAX_CONTROLLERS],
    event_cap_logged: bool,
    #[cfg(test)]
    synthetic_frames: [Option<HostControllerFrame>; MAX_CONTROLLERS],
}

impl NativeControllerInput {
    pub(super) fn new() -> anyhow::Result<Self> {
        let gilrs = Gilrs::new()
            .map_err(|error| anyhow::anyhow!("{}", controller_backend_error_message(&error)))?;
        Ok(Self::from_parts(Some(gilrs)))
    }

    fn from_parts(gilrs: Option<Gilrs>) -> Self {
        Self {
            gilrs,
            slot_ids: [None; MAX_CONTROLLERS],
            motors: std::array::from_fn(|_| None),
            event_cap_logged: false,
            #[cfg(test)]
            synthetic_frames: [None; MAX_CONTROLLERS],
        }
    }

    pub(super) fn poll(&mut self, host: &mut HostInput, clock: &NativeClock) {
        if self.gilrs.is_some() {
            self.drain_events(host, clock);
            self.sync_connected(host, clock);
        } else {
            #[cfg(test)]
            self.poll_synthetic(host, clock);
        }
    }

    /// Forward each gilrs event, in order, as the pad's state after it.
    fn drain_events(&mut self, host: &mut HostInput, clock: &NativeClock) {
        let mut drained = 0;
        while drained < MAX_CONTROLLER_EVENTS_PER_FRAME {
            let Some(event) = self.gilrs.as_mut().and_then(Gilrs::next_event) else {
                return;
            };
            drained += 1;
            let time = clock.from_wall(event.time);
            match event.event {
                EventType::Disconnected => {
                    if let Some(slot) = self.release_slot(event.id) {
                        host.disconnect_controller(slot, time);
                    }
                }
                EventType::Connected
                | EventType::ButtonPressed(..)
                | EventType::ButtonReleased(..)
                | EventType::ButtonChanged(..)
                | EventType::AxisChanged(..) => self.forward(event.id, host, time),
                _ => {}
            }
        }
        if should_log_controller_event_cap(drained, self.event_cap_logged) {
            self.event_cap_logged = true;
            eprintln!(
                "native controller event drain reached {MAX_CONTROLLER_EVENTS_PER_FRAME} events in one frame; remaining events will be processed next frame"
            );
        }
    }

    /// Bring every connected pad's latest state in, and drop slots whose pad
    /// went away without an event.
    fn sync_connected(&mut self, host: &mut HostInput, clock: &NativeClock) {
        let now = clock.now();
        let mut connected = [None; MAX_CONTROLLERS];
        let mut count = 0;
        if let Some(gilrs) = self.gilrs.as_ref() {
            for (id, _) in gilrs.gamepads() {
                if count == MAX_CONTROLLERS {
                    break;
                }
                connected[count] = Some(id);
                count += 1;
            }
        }
        for index in 0..MAX_CONTROLLERS {
            let Some(id) = self.slot_ids[index] else {
                continue;
            };
            if !connected
                .iter()
                .flatten()
                .any(|&pad| NativeGamepadId::from(pad) == id)
            {
                self.slot_ids[index] = None;
                self.motors[index] = None;
                host.disconnect_controller(ControllerSlot::from_index(index), now);
            }
        }
        for id in connected.into_iter().flatten() {
            self.forward(id, host, now);
        }
    }

    fn forward(&mut self, id: GamepadId, host: &mut HostInput, time: std::time::Duration) {
        let Some(slot) = self.slot_for_native_id(NativeGamepadId::from(id)) else {
            return;
        };
        let Some(gamepad) = self
            .gilrs
            .as_ref()
            .and_then(|gilrs| gilrs.connected_gamepad(id))
        else {
            return;
        };
        if !host.is_controller_connected(slot) {
            host.connect_controller(slot, gamepad.name(), time);
            host.set_controller_rumble(slot, gamepad.is_ff_supported());
        }
        host.controller(slot, frame_from_gamepad(&gamepad), time);
    }

    fn slot_for_native_id(&mut self, id: NativeGamepadId) -> Option<ControllerSlot> {
        if let Some(index) = self
            .slot_ids
            .iter()
            .position(|candidate| *candidate == Some(id))
        {
            return Some(ControllerSlot::from_index(index));
        }
        let index = self.slot_ids.iter().position(Option::is_none)?;
        self.slot_ids[index] = Some(id);
        Some(ControllerSlot::from_index(index))
    }

    fn release_slot(&mut self, id: GamepadId) -> Option<ControllerSlot> {
        let id = NativeGamepadId::from(id);
        let index = self
            .slot_ids
            .iter()
            .position(|candidate| *candidate == Some(id))?;
        self.slot_ids[index] = None;
        self.motors[index] = None;
        Some(ControllerSlot::from_index(index))
    }

    /// Apply the frame's rumble requests, after the game's frame.
    pub(super) fn apply_rumble(&mut self, rumble: &mut Rumble) {
        for (slot, request) in take_requests(rumble) {
            let index = slot.index();
            let Some(id) = self.slot_ids[index] else {
                continue;
            };
            match request {
                RumbleRequest::Stop => {
                    if let Some(motors) = &self.motors[index] {
                        motors.stop();
                    }
                }
                RumbleRequest::Play(effect) => {
                    if self.motors[index].is_none() {
                        self.motors[index] = self.make_motors(id);
                    }
                    if let Some(motors) = &self.motors[index] {
                        motors.play(effect);
                    }
                }
            }
        }
    }

    /// The pad's rumble effects, or `None` if it has no force feedback.
    fn make_motors(&mut self, id: NativeGamepadId) -> Option<PadMotors> {
        let gilrs = self.gilrs.as_mut()?;
        let pad = gilrs
            .gamepads()
            .find(|(pad, gamepad)| NativeGamepadId::from(*pad) == id && gamepad.is_ff_supported())
            .map(|(pad, _)| pad)?;
        PadMotors::new(gilrs, pad)
            .inspect_err(|error| log::warn!("controller rumble unavailable: {error}"))
            .ok()
    }

    #[cfg(test)]
    fn poll_synthetic(&mut self, host: &mut HostInput, clock: &NativeClock) {
        let now = clock.now();
        for (index, frame) in self.synthetic_frames.iter().enumerate() {
            let slot = ControllerSlot::from_index(index);
            match frame {
                Some(frame) => host.controller(slot, *frame, now),
                None => host.disconnect_controller(slot, now),
            }
        }
    }

    #[cfg(test)]
    pub(super) fn new_for_test() -> Self {
        Self::from_parts(None)
    }

    #[cfg(test)]
    pub(super) fn set_button_for_test(
        &mut self,
        slot: ControllerSlot,
        button: ControllerButton,
        down: bool,
    ) {
        let frame = &mut self.synthetic_frames[slot.index()];
        let mut next = frame.unwrap_or_default();
        next.set_button(button, down);
        *frame = Some(next);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct NativeGamepadId(usize);

impl From<GamepadId> for NativeGamepadId {
    fn from(id: GamepadId) -> Self {
        Self(usize::from(id))
    }
}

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
    frame.set_normalized_axis(ControllerAxis::LeftX, gamepad.value(Axis::LeftStickX));
    frame.set_normalized_axis(
        ControllerAxis::LeftY,
        host_stick_y(gamepad.value(Axis::LeftStickY)),
    );
    frame.set_normalized_axis(ControllerAxis::RightX, gamepad.value(Axis::RightStickX));
    frame.set_normalized_axis(
        ControllerAxis::RightY,
        host_stick_y(gamepad.value(Axis::RightStickY)),
    );
    frame
}

/// gilrs reports stick Y up-positive; the engine, like the web and libretro
/// hosts, uses Y growing downward.
fn host_stick_y(gilrs_y: f32) -> f32 {
    -gilrs_y
}

/// gilrs calls the shoulders `LeftTrigger`/`RightTrigger` and the triggers
/// `LeftTrigger2`/`RightTrigger2`.
const GILRS_BUTTONS: [(Button, ControllerButton); 16] = [
    (Button::South, ControllerButton::South),
    (Button::East, ControllerButton::East),
    (Button::West, ControllerButton::West),
    (Button::North, ControllerButton::North),
    (Button::LeftTrigger, ControllerButton::LeftShoulder),
    (Button::RightTrigger, ControllerButton::RightShoulder),
    (Button::LeftTrigger2, ControllerButton::LeftTrigger),
    (Button::RightTrigger2, ControllerButton::RightTrigger),
    (Button::Select, ControllerButton::Select),
    (Button::Start, ControllerButton::Start),
    (Button::LeftThumb, ControllerButton::LeftStick),
    (Button::RightThumb, ControllerButton::RightStick),
    (Button::DPadUp, ControllerButton::DpadUp),
    (Button::DPadDown, ControllerButton::DpadDown),
    (Button::DPadLeft, ControllerButton::DpadLeft),
    (Button::DPadRight, ControllerButton::DpadRight),
];

#[cfg(test)]
mod tests {
    use super::*;
    use engine_core::{
        InputBindings, InputConfig, PlayerButton, PointerInputSnapshot, SampledInputs,
    };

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
    fn pushing_a_stick_up_reads_as_negative_y() {
        // gilrs: +1 is fully up.
        assert_eq!(host_stick_y(1.0), -1.0);
        let mut frame = HostControllerFrame::new();
        frame.set_normalized_axis(ControllerAxis::LeftY, host_stick_y(1.0));
        let config = InputConfig::default().validate().unwrap();
        let mut host = HostInput::new(&config);
        let mut out = SampledInputs::empty_for_host_config(&config);
        host.controller(
            ControllerSlot::from_index(0),
            frame,
            std::time::Duration::ZERO,
        );
        host.sample_into(
            std::time::Duration::ZERO,
            PointerInputSnapshot::default(),
            &InputBindings::for_host_config(&config),
            &mut out,
        );
        assert!(out.players().p1().button(PlayerButton::Up).is_down());
    }

    #[test]
    fn every_engine_controller_button_has_a_gilrs_button() {
        for button in ControllerButton::ALL {
            assert!(
                GILRS_BUTTONS.iter().any(|(_, mapped)| mapped == button),
                "{button:?}"
            );
        }
    }

    #[test]
    fn slot_policy_reuses_ids_and_frees_slots_on_disconnect() {
        let mut input = NativeControllerInput::new_for_test();
        let first = input.slot_for_native_id(NativeGamepadId(10)).unwrap();
        let second = input.slot_for_native_id(NativeGamepadId(20)).unwrap();
        assert_eq!(first, ControllerSlot::from_index(0));
        assert_eq!(second, ControllerSlot::from_index(1));
        assert_eq!(input.slot_for_native_id(NativeGamepadId(10)), Some(first));

        input.slot_ids[0] = None;
        assert_eq!(
            input.slot_for_native_id(NativeGamepadId(30)),
            Some(ControllerSlot::from_index(0)),
            "a freed slot is refilled"
        );
        assert_eq!(input.slot_for_native_id(NativeGamepadId(20)), Some(second));
    }

    #[test]
    fn slot_policy_refuses_new_ids_after_slots_are_full() {
        let mut input = NativeControllerInput::new_for_test();
        for id in 0..MAX_CONTROLLERS {
            assert_eq!(
                input.slot_for_native_id(NativeGamepadId(id)),
                Some(ControllerSlot::from_index(id))
            );
        }
        assert_eq!(input.slot_for_native_id(NativeGamepadId(usize::MAX)), None);
    }
}
