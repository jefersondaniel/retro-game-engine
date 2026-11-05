//! RetroPad and pointer polling translated into shared input snapshots.
//!
//! Each `retro_run` polls the frontend once and hands every enabled port's
//! RetroPad to `engine_core::host::input::HostInput` as a controller slot,
//! stamped with frame time (libretro has no sub-frame events). Frontend ports
//! stay stable; unavailable or disabled ports read as disconnected.
//!
//! The RetroPad has no system keys, so L3 on any port is also
//! `SystemButton::Back` and R3 is `SystemButton::Menu`; the input
//! descriptors say so, and players can remap them in the frontend. The core
//! reports no keyboard and that the frontend remaps controls. Keyboard
//! callbacks are deliberately separate from physical-position keyboard input.
//!
//! Rumble goes through the frontend's rumble interface, which sets a level
//! per port and motor and has no duration, so `HeldRumble` ends each rumble
//! on the frame clock and the core only calls the frontend when a level
//! changes. The frontend cannot say which pads have motors, so every enabled
//! port reports rumble when the interface exists. A frontend that pauses the
//! core leaves the motors where they were; RetroArch stops them when it opens
//! its menu.
use std::time::Duration;

use engine_core::{
    host::{
        controller::HostControllerFrame,
        input::HostInput,
        rumble::{take_requests, HeldRumble, MotorLevels, RumbleRequest},
    },
    *,
};
use libretro::{
    AnalogAxis, AnalogStick, ControllerDevice, InputDescriptor, JoypadButton, PointerAxis,
    RumbleEffect as Motor, RumbleInterface, Runtime,
};
const BUTTONS: [(JoypadButton, ControllerButton); 16] = [
    (JoypadButton::B, ControllerButton::South),
    (JoypadButton::A, ControllerButton::East),
    (JoypadButton::Y, ControllerButton::West),
    (JoypadButton::X, ControllerButton::North),
    (JoypadButton::L, ControllerButton::LeftShoulder),
    (JoypadButton::R, ControllerButton::RightShoulder),
    (JoypadButton::L2, ControllerButton::LeftTrigger),
    (JoypadButton::R2, ControllerButton::RightTrigger),
    (JoypadButton::Select, ControllerButton::Select),
    (JoypadButton::Start, ControllerButton::Start),
    (JoypadButton::L3, ControllerButton::LeftStick),
    (JoypadButton::R3, ControllerButton::RightStick),
    (JoypadButton::Up, ControllerButton::DpadUp),
    (JoypadButton::Down, ControllerButton::DpadDown),
    (JoypadButton::Left, ControllerButton::DpadLeft),
    (JoypadButton::Right, ControllerButton::DpadRight),
];
/// RetroPad buttons that also drive system buttons, from any port.
const SYSTEM_BUTTONS: [(JoypadButton, SystemButton); 2] = [
    (JoypadButton::L3, SystemButton::Back),
    (JoypadButton::R3, SystemButton::Menu),
];
const STICKS: [(AnalogStick, AnalogAxis, ControllerAxis); 4] = [
    (AnalogStick::Left, AnalogAxis::X, ControllerAxis::LeftX),
    (AnalogStick::Left, AnalogAxis::Y, ControllerAxis::LeftY),
    (AnalogStick::Right, AnalogAxis::X, ControllerAxis::RightX),
    (AnalogStick::Right, AnalogAxis::Y, ControllerAxis::RightY),
];
pub(crate) fn descriptors(count: usize) -> Vec<InputDescriptor> {
    (0..count)
        .flat_map(|port| {
            BUTTONS.iter().map(move |(button, physical)| {
                InputDescriptor::joypad(
                    port as u32,
                    *button,
                    descriptor_label(port, *button, *physical),
                )
            })
        })
        .collect()
}
fn descriptor_label(port: usize, button: JoypadButton, physical: ControllerButton) -> String {
    let player = port + 1;
    match SYSTEM_BUTTONS.iter().find(|(joypad, _)| *joypad == button) {
        Some((_, system)) => format!("Player {player} {physical:?} ({system:?})"),
        None => format!("Player {player} {physical:?}"),
    }
}
pub(crate) struct Input {
    count: usize,
    host: HostInput,
    pointer_down: bool,
    pointer_position: Option<Vec2>,
    /// Asked for on the first sample: `None` until then.
    rumble_interface: Option<Option<RumbleInterface>>,
    held_rumble: HeldRumble,
}
impl Input {
    pub fn new(config: &ValidatedInputConfig) -> Self {
        let mut host = HostInput::new(config);
        host.set_capabilities(
            InputCapabilities::new_for_host()
                .without_keyboard()
                .with_host_remapping(),
        );
        Self {
            count: config.player_count(),
            host,
            pointer_down: false,
            pointer_position: None,
            rumble_interface: None,
            held_rumble: HeldRumble::default(),
        }
    }
    pub fn sample(
        &mut self,
        rt: &mut Runtime<'_>,
        devices: &[ControllerDevice],
        size: UVec2,
        time: Duration,
        bindings: &InputBindings,
        out: &mut SampledInputs,
    ) {
        rt.poll_input();
        let has_rumble = self
            .rumble_interface
            .get_or_insert_with(|| {
                rt.environment()
                    .rumble_interface()
                    .filter(|interface| interface.is_available())
            })
            .is_some();
        let available = rt
            .environment()
            .input_max_users()
            .map(|n| n as usize)
            .unwrap_or(self.count);
        let mut system_down = [false; SYSTEM_BUTTONS.len()];
        for port in 0..self.count.min(MAX_CONTROLLERS) {
            let slot = ControllerSlot::from_index(port);
            let enabled = port < available
                && matches!(
                    devices.get(port),
                    Some(ControllerDevice::Joypad | ControllerDevice::Analog)
                );
            if !enabled {
                self.host.disconnect_controller(slot, time);
                continue;
            }
            if !self.host.is_controller_connected(slot) {
                self.host.connect_controller(slot, "RetroPad", time);
                self.host.set_controller_rumble(slot, has_rumble);
            }
            let mut frame = HostControllerFrame::new();
            for (button, physical) in BUTTONS {
                frame.set_button(physical, rt.joypad_pressed(port as u32, button));
            }
            for (down, (button, _)) in system_down.iter_mut().zip(SYSTEM_BUTTONS) {
                *down |= rt.joypad_pressed(port as u32, button);
            }
            for (stick, axis, physical) in STICKS {
                frame.set_normalized_axis(
                    physical,
                    rt.analog_axis(port as u32, stick, axis) as f32 / 32768.0,
                );
            }
            self.host.controller(slot, frame, time);
        }
        for (down, (_, system)) in system_down.into_iter().zip(SYSTEM_BUTTONS) {
            self.host.system_button(system, down, time);
        }
        let position = if rt.pointer_count(0u32) > 0 {
            pointer_position(
                rt.pointer_axis(0u32, 0u32, PointerAxis::X),
                rt.pointer_axis(0u32, 0u32, PointerAxis::Y),
                size,
            )
        } else {
            None
        };
        let down = position.is_some() && rt.pointer_pressed(0u32, 0u32);
        let delta = position
            .zip(self.pointer_position)
            .map(|(a, b)| a - b)
            .unwrap_or(Vec2::ZERO);
        let pointer = PointerInputSnapshot::from_state_for_host(
            position.is_some(),
            position,
            delta,
            ButtonState::from_down_transition(self.pointer_down, down),
        );
        self.pointer_down = down;
        self.pointer_position = position;
        self.host.sample_into(time, pointer, bindings, out);
    }

    /// Apply the frame's rumble requests at `time` on the frame clock, and
    /// end rumbles whose time is up. Runs after every frame.
    pub fn apply_rumble(&mut self, rumble: &mut Rumble, time: Duration) {
        for (slot, request) in take_requests(rumble) {
            let connected = self.host.is_controller_connected(slot);
            if connected || request == RumbleRequest::Stop {
                self.held_rumble.request(slot, request, time);
            }
        }
        let interface = self.rumble_interface.flatten();
        self.held_rumble.update(time, |slot, levels| {
            if let Some(interface) = interface {
                set_motors(interface, slot, levels);
            }
        });
    }
}

impl Drop for Input {
    /// Leave no motor running after the game unloads.
    fn drop(&mut self) {
        if let Some(interface) = self.rumble_interface.flatten() {
            self.held_rumble
                .stop_all(|slot, levels| set_motors(interface, slot, levels));
        }
    }
}

fn set_motors(interface: RumbleInterface, slot: ControllerSlot, levels: MotorLevels) {
    let port = slot.index() as u32;
    interface.set_state(port, Motor::Strong, levels.strong);
    interface.set_state(port, Motor::Weak, levels.weak);
}

fn pointer_position(x: i16, y: i16, size: UVec2) -> Option<Vec2> {
    if x == i16::MIN || y == i16::MIN {
        return None;
    }
    Some(vec2(
        (x as f32 + 32767.0) / 65534.0 * size.x as f32,
        (y as f32 + 32767.0) / 65534.0 * size.y as f32,
    ))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stick_clicks_are_labelled_as_system_buttons() {
        assert_eq!(
            descriptor_label(0, JoypadButton::L3, ControllerButton::LeftStick),
            "Player 1 LeftStick (Back)"
        );
        assert_eq!(
            descriptor_label(1, JoypadButton::R3, ControllerButton::RightStick),
            "Player 2 RightStick (Menu)"
        );
        assert_eq!(
            descriptor_label(0, JoypadButton::B, ControllerButton::South),
            "Player 1 South"
        );
    }

    #[test]
    fn offscreen_pointer_does_not_enter_logical_space() {
        let size = UVec2::new(320, 180);
        assert_eq!(pointer_position(i16::MIN, 0, size), None);
        assert_eq!(pointer_position(0, i16::MIN, size), None);
        assert_eq!(pointer_position(0, 0, size), Some(vec2(160.0, 90.0)));
    }
}
