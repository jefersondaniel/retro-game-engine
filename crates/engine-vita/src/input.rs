//! The buttons, sticks and front touch panel.
//!
//! The Vita's own controls are controller one. The two shoulder buttons are
//! reported as shoulders; the console has no second pair. The first
//! finger on the front panel is the engine's pointer, with the primary button
//! held while it touches. The rear panel, motion sensors and the extra controllers of a
//! PlayStation TV are not read.

use std::time::Duration;

use engine_core::host::{controller::HostControllerFrame, input::HostInput};
use engine_core::{
    project_presentation_pointer, ButtonState, ControllerAxis, ControllerButton, ControllerSlot,
    InputBindings, InputCapabilities, PointerInputSnapshot, PointerProjectionInput,
    PresentationRect, SampledInputs, ValidatedInputConfig, Vec2, ViewportConfig,
};

use crate::gxm::SCREEN;
use crate::sys;

const BUTTONS: [(u32, ControllerButton); 12] = [
    (0x0001, ControllerButton::Select),
    (0x0008, ControllerButton::Start),
    (0x0010, ControllerButton::DpadUp),
    (0x0020, ControllerButton::DpadRight),
    (0x0040, ControllerButton::DpadDown),
    (0x0080, ControllerButton::DpadLeft),
    (0x0100, ControllerButton::LeftShoulder),
    (0x0200, ControllerButton::RightShoulder),
    (0x1000, ControllerButton::North),
    (0x2000, ControllerButton::East),
    (0x4000, ControllerButton::South),
    (0x8000, ControllerButton::West),
];

/// The touch panel reports half pixels.
const TOUCH_STEPS_PER_PIXEL: f32 = 2.0;

pub(crate) struct Controls {
    host: HostInput,
    fingers: Fingers,
    /// Where the finger was in the last frame, if it was on the scene.
    pointer: Option<Vec2>,
    pressed: bool,
}

/// The finger that is the pointer, among those on the panel: the first to
/// land, until it lifts. Fingers already down never take over from it, and one
/// that landed outside the scene never presses.
#[derive(Default)]
struct Fingers {
    /// Its id, and whether it landed on the scene.
    pointer: Option<(u8, bool)>,
    /// Fingers that were down when the pointer was chosen or last seen.
    known: Vec<u8>,
}

impl Fingers {
    /// Take a frame's fingers, as ids and places on the scene (`None` beside
    /// it). Returns the pointer's place and whether it presses.
    fn follow(&mut self, down: &[(u8, Option<Vec2>)]) -> (Option<Vec2>, bool) {
        let find = |id: u8| down.iter().find(|(at, _)| *at == id);
        match self.pointer {
            // Seen lifted for a frame before another finger may land.
            Some((id, _)) if find(id).is_none() => {
                self.pointer = None;
                self.known.retain(|id| find(*id).is_some());
                return (None, false);
            }
            Some(_) => {}
            None => {
                self.pointer = down
                    .iter()
                    .find(|(id, _)| !self.known.contains(id))
                    .map(|(id, place)| (*id, place.is_some()));
            }
        }
        self.known.clear();
        self.known.extend(down.iter().map(|(id, _)| *id));
        let Some((id, on_scene)) = self.pointer else {
            return (None, false);
        };
        (find(id).and_then(|(_, place)| *place), on_scene)
    }
}

/// A stick byte, 0 to 255 with rest in the middle, as -1 to 1.
fn axis(value: u8) -> f32 {
    const HALF: f32 = 127.5;
    (value as f32 - HALF) / HALF
}

impl Controls {
    pub(crate) fn new(config: &ValidatedInputConfig) -> Self {
        // SAFETY: both take numbers only.
        unsafe {
            sys::sceCtrlSetSamplingMode(sys::CONTROLLER_ANALOG_WIDE);
            sys::sceTouchSetSamplingState(sys::TOUCH_FRONT, sys::TOUCH_START);
        }
        let mut host = HostInput::new(config);
        host.set_capabilities(InputCapabilities::new_for_host().without_keyboard());
        host.connect_controller(
            ControllerSlot::from_index(0),
            "PlayStation Vita",
            Duration::ZERO,
        );
        Self {
            host,
            fingers: Fingers::default(),
            pointer: None,
            pressed: false,
        }
    }

    /// Read the controls and write this frame's input into `out`.
    pub(crate) fn sample(
        &mut self,
        time: Duration,
        viewport: ViewportConfig,
        bindings: &InputBindings,
        out: &mut SampledInputs,
    ) {
        let mut data = sys::ControllerData::default();
        // SAFETY: room for the one report asked for.
        if unsafe { sys::sceCtrlPeekBufferPositive(0, &mut data, 1) } > 0 {
            let mut frame = HostControllerFrame::new();
            for (bit, button) in BUTTONS {
                frame.set_button(button, data.buttons & bit != 0);
            }
            for (at, value) in [
                (ControllerAxis::LeftX, data.left[0]),
                (ControllerAxis::LeftY, data.left[1]),
                (ControllerAxis::RightX, data.right[0]),
                (ControllerAxis::RightY, data.right[1]),
            ] {
                frame.set_normalized_axis(at, axis(value));
            }
            self.host
                .controller(ControllerSlot::from_index(0), frame, time);
        }
        let pointer = self.pointer(viewport);
        self.host.sample_into(time, pointer, bindings, out);
    }

    fn pointer(&mut self, viewport: ViewportConfig) -> PointerInputSnapshot {
        let mut data = sys::TouchData::default();
        // SAFETY: room for the one report asked for.
        let read = unsafe { sys::sceTouchPeek(sys::TOUCH_FRONT, &mut data, 1) };
        let count = if read > 0 { data.count as usize } else { 0 };
        let mut down = [(0, None); sys::TOUCH_REPORTS];
        for (finger, report) in down.iter_mut().zip(&data.reports).take(count) {
            let at = Vec2::new(report.x as f32, report.y as f32) / TOUCH_STEPS_PER_PIXEL;
            let place = project_presentation_pointer(PointerProjectionInput {
                presentation_position: at,
                presentation_rect: PresentationRect {
                    origin_presentation: Vec2::ZERO,
                    size_presentation: SCREEN.as_vec2(),
                },
                physical_output_size: SCREEN,
                viewport,
            });
            *finger = (report.id, place);
        }
        let (position, pressed) = self.fingers.follow(&down[..count.min(sys::TOUCH_REPORTS)]);
        let delta = match (position, self.pointer) {
            (Some(now), Some(before)) => now - before,
            _ => Vec2::ZERO,
        };
        let snapshot = PointerInputSnapshot::from_state_for_host(
            position.is_some(),
            position,
            delta,
            ButtonState::from_down_transition(self.pressed, pressed),
        );
        self.pressed = pressed;
        self.pointer = position;
        snapshot
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ON: Option<Vec2> = Some(Vec2::new(5.0, 5.0));
    const ELSEWHERE: Option<Vec2> = Some(Vec2::new(90.0, 5.0));

    #[test]
    fn a_finger_that_lands_beside_the_scene_never_presses() {
        let mut fingers = Fingers::default();
        assert_eq!(fingers.follow(&[(1, None)]), (None, false));
        assert_eq!(fingers.follow(&[(1, ON)]), (ON, false));
        // One that lands on it stays pressed while it slides off.
        fingers.follow(&[]);
        assert_eq!(fingers.follow(&[(2, ON)]), (ON, true));
        assert_eq!(fingers.follow(&[(2, None)]), (None, true));
    }

    #[test]
    fn another_finger_never_takes_over_a_drag() {
        let mut fingers = Fingers::default();
        assert_eq!(fingers.follow(&[(1, ON)]), (ON, true));
        assert_eq!(fingers.follow(&[(1, ON), (2, ELSEWHERE)]), (ON, true));
        assert_eq!(fingers.follow(&[(2, ELSEWHERE)]), (None, false));
        assert_eq!(fingers.follow(&[(2, ELSEWHERE)]), (None, false));
        assert_eq!(fingers.follow(&[(2, ELSEWHERE), (3, ON)]), (ON, true));
    }

    #[test]
    fn a_quick_second_tap_is_a_release_and_a_press() {
        let mut fingers = Fingers::default();
        assert_eq!(fingers.follow(&[(1, ON)]), (ON, true));
        assert_eq!(fingers.follow(&[(2, ON)]), (None, false));
        assert_eq!(fingers.follow(&[(2, ON)]), (ON, true));
    }
}
