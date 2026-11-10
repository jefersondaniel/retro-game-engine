//! Browser Gamepad API adapter for the wasm input facade.
//!
//! This module is the only browser-specific controller boundary. It polls
//! `navigator.getGamepads()` once per frame, accepts W3C
//! `mapping == "standard"` devices, translates standard button and axis
//! indices into `HostControllerFrame`, and hands frames to
//! `engine_core::host::input`, which owns mapping, edges, and events. Each
//! pad's `Gamepad.timestamp` (same clock as DOM event times) stamps its
//! changes. Slot N is `getGamepads()[N]`. Pads without the standard
//! mapping are read with the generic layout in `generic_gamepad.rs`. Whether
//! a pad can rumble comes from `rumble.rs`.

use std::time::Duration;

use super::generic_gamepad::GenericGamepad;
use super::GamepadRumble;
use engine_core::host::input::HostInput;
use engine_core::MAX_CONTROLLERS;
#[cfg(any(test, target_arch = "wasm32"))]
use engine_core::{
    host::controller::HostControllerFrame, ControllerAxis, ControllerButton, ControllerSlot,
};

/// What each slot learned about a pad without the standard mapping, cleared
/// when its pad leaves.
pub(super) type GenericGamepads = [GenericGamepad; MAX_CONTROLLERS];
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
            log_warning(
                "a browser gamepad has no standard mapping; it is read with the generic layout",
            );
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
    host: &mut HostInput,
    diagnostics: &mut BrowserGamepadDiagnostics,
    generic_gamepads: &mut GenericGamepads,
    rumble: &GamepadRumble,
    now: Duration,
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

    for (slot_index, generic) in generic_gamepads.iter_mut().enumerate() {
        let slot = ControllerSlot::from_index(slot_index);
        let gamepad = (slot_index < gamepads.length() as usize)
            .then(|| gamepads.get(slot_index as u32))
            .and_then(|value| value.dyn_into::<Gamepad>().ok())
            .filter(Gamepad::connected);
        let Some(gamepad) = gamepad else {
            host.disconnect_controller(slot, now);
            generic.forget();
            continue;
        };

        let time = Duration::from_secs_f64((gamepad.timestamp() / 1000.0).max(0.0)).min(now);
        if !host.is_controller_connected(slot) {
            generic.forget();
            host.connect_controller(slot, &gamepad.id(), time);
            host.set_controller_rumble(slot, rumble.supports(&gamepad));
        }
        let buttons = gamepad.buttons();
        let axes = gamepad.axes();
        let read_button = |index| button_pressed(&buttons, index);
        let read_axis = |index| axis_value(&axes, index);
        let frame = if gamepad.mapping() == GamepadMappingType::Standard {
            standard_gamepad_frame(read_button, read_axis)
        } else {
            diagnostics.log_non_standard();
            generic.frame(read_button, read_axis, axes.length())
        };
        host.controller(slot, frame, time);
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn poll_gamepads_for_frame(
    _host: &mut HostInput,
    _diagnostics: &mut BrowserGamepadDiagnostics,
    _generic_gamepads: &mut GenericGamepads,
    _rumble: &GamepadRumble,
    _now: Duration,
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
    frame.set_normalized_axis(ControllerAxis::LeftX, axis_value(0));
    frame.set_normalized_axis(ControllerAxis::LeftY, axis_value(1));
    frame.set_normalized_axis(ControllerAxis::RightX, axis_value(2));
    frame.set_normalized_axis(ControllerAxis::RightY, axis_value(3));
    frame
}

#[cfg(target_arch = "wasm32")]
fn button_pressed(buttons: &js_sys::Array, index: u32) -> bool {
    buttons
        .get(index)
        .dyn_ref::<GamepadButton>()
        .map(GamepadButton::pressed)
        .unwrap_or(false)
}

#[cfg(target_arch = "wasm32")]
fn axis_value(axes: &js_sys::Array, index: u32) -> f32 {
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
/// W3C standard gamepad button indices. Index 16 (the center button) is
/// left out: browsers and systems usually keep it.
const STANDARD_BUTTONS: [(u32, ControllerButton); 16] = [
    (0, ControllerButton::South),
    (1, ControllerButton::East),
    (2, ControllerButton::West),
    (3, ControllerButton::North),
    (4, ControllerButton::LeftShoulder),
    (5, ControllerButton::RightShoulder),
    (6, ControllerButton::LeftTrigger),
    (7, ControllerButton::RightTrigger),
    (8, ControllerButton::Select),
    (9, ControllerButton::Start),
    (10, ControllerButton::LeftStick),
    (11, ControllerButton::RightStick),
    (12, ControllerButton::DpadUp),
    (13, ControllerButton::DpadDown),
    (14, ControllerButton::DpadLeft),
    (15, ControllerButton::DpadRight),
];

#[cfg(test)]
#[derive(Debug, Clone, Copy)]
pub(super) struct SyntheticGamepad {
    standard: bool,
    buttons: [bool; 16],
    /// Room for a hat at index 9, where Chromium puts one.
    axes: [f32; SYNTHETIC_AXES],
}

#[cfg(test)]
const SYNTHETIC_AXES: usize = 10;

#[cfg(test)]
impl SyntheticGamepad {
    pub(super) const fn standard() -> Self {
        Self {
            standard: true,
            buttons: [false; 16],
            axes: [0.0; SYNTHETIC_AXES],
        }
    }

    pub(super) const fn non_standard() -> Self {
        Self {
            standard: false,
            buttons: [false; 16],
            axes: [0.0; SYNTHETIC_AXES],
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
    host: &mut HostInput,
    diagnostics: &mut BrowserGamepadDiagnostics,
    generic_gamepads: &mut GenericGamepads,
    now: Duration,
) {
    for (slot_index, generic) in generic_gamepads.iter_mut().enumerate() {
        let slot = ControllerSlot::from_index(slot_index);
        let Some(gamepad) = gamepads.get(slot_index).copied().flatten() else {
            host.disconnect_controller(slot, now);
            generic.forget();
            continue;
        };
        if !host.is_controller_connected(slot) {
            generic.forget();
        }
        let read_button = |index: u32| gamepad.buttons.get(index as usize) == Some(&true);
        let read_axis = |index: u32| gamepad.axes.get(index as usize).copied().unwrap_or(0.0);
        let frame = if gamepad.standard {
            standard_gamepad_frame(read_button, read_axis)
        } else {
            diagnostics.log_non_standard();
            generic.frame(read_button, read_axis, SYNTHETIC_AXES as u32)
        };
        host.controller(slot, frame, now);
    }
}
