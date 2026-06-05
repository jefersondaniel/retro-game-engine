//! Browser Gamepad API adapter for the wasm input facade.
//!
//! This module is the only browser-specific controller boundary. It polls
//! `navigator.getGamepads()`, accepts W3C `mapping == "standard"` devices in
//! this slice, translates standard button and axis indices into
//! `HostControllerFrame`, and leaves portable edge state to `engine-core`.

use engine_core::host::controller::HostControllerInput;
#[cfg(any(test, target_arch = "wasm32"))]
use engine_core::host::controller::{
    HostControllerAxis, HostControllerButton, HostControllerFrame, HostControllerSlot,
};
#[cfg(any(test, target_arch = "wasm32"))]
use engine_core::MAX_PLAYERS;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::{JsCast, JsValue};
#[cfg(target_arch = "wasm32")]
use web_sys::{Gamepad, GamepadButton, GamepadMappingType};

#[derive(Debug, Default)]
#[cfg_attr(not(any(test, target_arch = "wasm32")), allow(dead_code))]
pub(super) struct BrowserGamepadDiagnostics {
    #[allow(dead_code)]
    missing_get_gamepads_logged: bool,
    denied_logged: bool,
    other_error_logged: bool,
    non_standard_logged: bool,
}

#[cfg_attr(not(any(test, target_arch = "wasm32")), allow(dead_code))]
impl BrowserGamepadDiagnostics {
    #[allow(dead_code)]
    fn log_missing_get_gamepads(&mut self) {
        if !self.missing_get_gamepads_logged {
            self.missing_get_gamepads_logged = true;
            log_warning("browser Gamepad API is unavailable; gamepads are disabled");
        }
    }

    #[cfg(target_arch = "wasm32")]
    fn log_poll_error(&mut self, error: &JsValue) {
        if self.denied_logged && self.other_error_logged {
            return;
        }
        self.log_poll_error_kind(js_error_is_security_error(error));
    }

    fn log_poll_error_kind(&mut self, is_security_error: bool) {
        if is_security_error {
            if !self.denied_logged {
                self.denied_logged = true;
                log_warning("browser Gamepad API access was denied by document policy");
            }
        } else if !self.other_error_logged {
            self.other_error_logged = true;
            log_warning("browser Gamepad API polling failed; gamepads are disabled this frame");
        }
    }

    fn log_non_standard(&mut self) {
        if !self.non_standard_logged {
            self.non_standard_logged = true;
            log_warning("ignoring browser gamepad without standard mapping");
        }
    }

    #[cfg(test)]
    pub(super) fn record_poll_error_for_test(&mut self, name: &str) {
        self.log_poll_error_kind(name == "SecurityError");
    }

    #[cfg(test)]
    pub(super) fn denied_logged(&self) -> bool {
        self.denied_logged
    }

    #[cfg(test)]
    pub(super) fn other_error_logged(&self) -> bool {
        self.other_error_logged
    }

    #[cfg(test)]
    pub(super) fn non_standard_logged(&self) -> bool {
        self.non_standard_logged
    }
}

#[cfg(target_arch = "wasm32")]
pub(super) fn poll_gamepads_for_frame(
    player_count: usize,
    input: &mut HostControllerInput,
    diagnostics: &mut BrowserGamepadDiagnostics,
) {
    let Some(window) = web_sys::window() else {
        diagnostics.log_missing_get_gamepads();
        return;
    };

    let gamepads = match window.navigator().get_gamepads() {
        Ok(gamepads) => gamepads,
        Err(error) => {
            diagnostics.log_poll_error(&error);
            return;
        }
    };

    let slot_count = (player_count as u32)
        .min(gamepads.length())
        .min(MAX_PLAYERS as u32);
    for slot_index in 0..slot_count {
        let value = gamepads.get(slot_index);
        if value.is_null() || value.is_undefined() {
            continue;
        }
        let Ok(gamepad) = value.dyn_into::<Gamepad>() else {
            continue;
        };
        if gamepad.mapping() != GamepadMappingType::Standard {
            diagnostics.log_non_standard();
            continue;
        }

        let buttons = gamepad.buttons();
        let axes = gamepad.axes();
        let frame = standard_gamepad_frame(
            |index| standard_button_pressed(&buttons, index),
            |index| standard_axis_value(&axes, index),
        );
        input.set_slot_frame(HostControllerSlot::from_index(slot_index as usize), frame);
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn poll_gamepads_for_frame(
    _player_count: usize,
    _input: &mut HostControllerInput,
    _diagnostics: &mut BrowserGamepadDiagnostics,
) {
}

#[cfg(any(test, target_arch = "wasm32"))]
fn standard_gamepad_frame(
    mut button_pressed: impl FnMut(u32) -> bool,
    mut axis_value: impl FnMut(u32) -> f32,
) -> HostControllerFrame {
    let mut frame = HostControllerFrame::new();
    for (index, button) in STANDARD_BUTTONS {
        frame.set_button(button, button_pressed(index));
    }
    frame.set_normalized_axis(HostControllerAxis::LeftX, axis_value(0));
    frame.set_normalized_axis(HostControllerAxis::LeftY, axis_value(1));
    frame
}

#[cfg(target_arch = "wasm32")]
fn standard_button_pressed(buttons: &js_sys::Array, index: u32) -> bool {
    buttons
        .get(index)
        .dyn_ref::<GamepadButton>()
        .map(GamepadButton::pressed)
        .unwrap_or(false)
}

#[cfg(target_arch = "wasm32")]
fn standard_axis_value(axes: &js_sys::Array, index: u32) -> f32 {
    axes.get(index).as_f64().unwrap_or(0.0) as f32
}

#[cfg(target_arch = "wasm32")]
fn js_error_is_security_error(error: &JsValue) -> bool {
    js_sys::Reflect::get(error, &JsValue::from_str("name"))
        .ok()
        .map(|name| name == JsValue::from_str("SecurityError"))
        .unwrap_or(false)
}

#[cfg(target_arch = "wasm32")]
fn log_warning(message: &str) {
    web_sys::console::warn_1(&JsValue::from_str(message));
}

#[cfg(not(target_arch = "wasm32"))]
fn log_warning(_message: &str) {}

#[cfg(any(test, target_arch = "wasm32"))]
const STANDARD_BUTTONS: [(u32, HostControllerButton); 12] = [
    (0, HostControllerButton::South),
    (1, HostControllerButton::East),
    (2, HostControllerButton::West),
    (3, HostControllerButton::North),
    (4, HostControllerButton::LeftShoulder),
    (5, HostControllerButton::RightShoulder),
    (8, HostControllerButton::Select),
    (9, HostControllerButton::Start),
    (12, HostControllerButton::DpadUp),
    (13, HostControllerButton::DpadDown),
    (14, HostControllerButton::DpadLeft),
    (15, HostControllerButton::DpadRight),
];

#[cfg(test)]
#[derive(Debug, Clone, Copy)]
pub(super) struct SyntheticGamepad {
    standard: bool,
    buttons: [bool; 16],
    axes: [f32; 4],
}

#[cfg(test)]
impl SyntheticGamepad {
    pub(super) const fn standard() -> Self {
        Self {
            standard: true,
            buttons: [false; 16],
            axes: [0.0; 4],
        }
    }

    pub(super) const fn non_standard() -> Self {
        Self {
            standard: false,
            buttons: [false; 16],
            axes: [0.0; 4],
        }
    }

    pub(super) fn with_button(mut self, index: usize, pressed: bool) -> Self {
        self.buttons[index] = pressed;
        self
    }

    pub(super) fn with_axis(mut self, index: usize, value: f32) -> Self {
        self.axes[index] = value;
        self
    }
}

#[cfg(test)]
pub(super) fn poll_synthetic_gamepads_for_frame(
    gamepads: &[Option<SyntheticGamepad>],
    player_count: usize,
    input: &mut HostControllerInput,
    diagnostics: &mut BrowserGamepadDiagnostics,
) {
    let slot_count = player_count.min(gamepads.len()).min(MAX_PLAYERS);
    for (slot_index, gamepad) in gamepads.iter().take(slot_count).enumerate() {
        let Some(gamepad) = gamepad else {
            continue;
        };
        if !gamepad.standard {
            diagnostics.log_non_standard();
            continue;
        }
        let frame = standard_gamepad_frame(
            |index| gamepad.buttons[index as usize],
            |index| gamepad.axes[index as usize],
        );
        input.set_slot_frame(HostControllerSlot::from_index(slot_index), frame);
    }
}
