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
use crate::touch::Fingers;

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
        // The next finger does not come from where this one lifted.
        self.pointer = position.filter(|_| self.fingers.holds_pointer());
        snapshot
    }
}
