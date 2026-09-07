//! RetroPad and pointer polling translated into shared input snapshots.
//!
//! Frontend ports remain stable; unavailable/disabled ports stay empty. Keyboard
//! callbacks are deliberately separate from physical-position keyboard input.
use engine_core::{host::controller::*, *};
use libretro::{
    AnalogAxis, AnalogStick, ControllerDevice, InputDescriptor, JoypadButton, PointerAxis, Runtime,
};
const BUTTONS: [(JoypadButton, HostControllerButton); 12] = [
    (JoypadButton::B, HostControllerButton::South),
    (JoypadButton::A, HostControllerButton::East),
    (JoypadButton::Y, HostControllerButton::West),
    (JoypadButton::X, HostControllerButton::North),
    (JoypadButton::L, HostControllerButton::LeftShoulder),
    (JoypadButton::R, HostControllerButton::RightShoulder),
    (JoypadButton::Select, HostControllerButton::Select),
    (JoypadButton::Start, HostControllerButton::Start),
    (JoypadButton::Up, HostControllerButton::DpadUp),
    (JoypadButton::Down, HostControllerButton::DpadDown),
    (JoypadButton::Left, HostControllerButton::DpadLeft),
    (JoypadButton::Right, HostControllerButton::DpadRight),
];
const PLAYERS: [PlayerButton; 12] = [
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
pub(crate) fn descriptors(count: usize) -> Vec<InputDescriptor> {
    (0..count)
        .flat_map(|port| {
            BUTTONS.iter().map(move |(button, physical)| {
                InputDescriptor::joypad(
                    port as u32,
                    *button,
                    format!("Player {} {physical:?}", port + 1),
                )
            })
        })
        .collect()
}
pub(crate) struct Input {
    count: usize,
    controller: HostControllerInput,
    players: PlayerInputSet,
    pointer_down: bool,
    pointer_position: Option<Vec2>,
}
impl Input {
    pub fn new(config: &ValidatedInputConfig) -> Self {
        Self {
            count: config.player_count(),
            controller: HostControllerInput::new(config),
            players: PlayerInputSet::empty_for_host_config(config),
            pointer_down: false,
            pointer_position: None,
        }
    }
    pub fn sample(
        &mut self,
        rt: &mut Runtime<'_>,
        devices: &[ControllerDevice],
        size: UVec2,
        out: &mut SampledInputs,
    ) {
        rt.poll_input();
        let available = rt
            .environment()
            .input_max_users()
            .map(|n| n as usize)
            .unwrap_or(self.count);
        self.controller.begin_frame();
        for port in 0..self.count.min(available) {
            if !matches!(
                devices.get(port),
                Some(ControllerDevice::Joypad | ControllerDevice::Analog)
            ) {
                continue;
            }
            let mut frame = HostControllerFrame::new();
            for (button, physical) in BUTTONS {
                frame.set_button(physical, rt.joypad_pressed(port as u32, button));
            }
            frame.set_normalized_axis(
                HostControllerAxis::LeftX,
                rt.analog_axis(port as u32, AnalogStick::Left, AnalogAxis::X) as f32 / 32768.0,
            );
            frame.set_normalized_axis(
                HostControllerAxis::LeftY,
                rt.analog_axis(port as u32, AnalogStick::Left, AnalogAxis::Y) as f32 / 32768.0,
            );
            self.controller
                .set_slot_frame(HostControllerSlot::from_index(port), frame);
        }
        for port in 0..self.count {
            let id = PlayerId::from_index(port);
            if let Some(player) = self.players.player_mut_for_host(id) {
                for button in PLAYERS {
                    player.set_button_for_host(
                        button,
                        ButtonState::from_down_transition(
                            self.controller.previous_down(id, button),
                            self.controller.current_down(id, button),
                        ),
                    );
                }
            }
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
        out.set_raw_snapshots_for_host(
            SystemInputSnapshot::default(),
            &self.players,
            PointerInputSnapshot::from_state_for_host(
                position.is_some(),
                position,
                delta,
                ButtonState::from_down_transition(self.pointer_down, down),
            ),
            TextInputSnapshot::empty_for_host(),
        );
        self.pointer_down = down;
        self.pointer_position = position;
        self.controller.advance_frame();
    }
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
    fn offscreen_pointer_does_not_enter_logical_space() {
        let size = UVec2::new(320, 180);
        assert_eq!(pointer_position(i16::MIN, 0, size), None);
        assert_eq!(pointer_position(0, i16::MIN, size), None);
        assert_eq!(pointer_position(0, 0, size), Some(vec2(160.0, 90.0)));
    }
}
