//! Browser Gamepad API adapter for the wasm input facade.
//!
//! This module is the only browser-specific controller boundary. It polls
//! `navigator.getGamepads()` once per frame while a pad is connected, and
//! while none is only at the frames `gamepad_polling.rs` picks (after a
//! connection event, and twice a second), translates each pad's buttons
//! and axes into `HostControllerFrame`, and hands frames to
//! `engine_core::host::input`, which owns mapping, edges, and events. Each
//! pad's `Gamepad.timestamp` (same clock as DOM event times) stamps its
//! changes. Slot N is `getGamepads()[N]`. Whether a pad can rumble comes
//! from `rumble.rs`.
//!
//! How a pad is read is settled once, when it connects, and kept in its
//! slot's `GamepadLayout` until it leaves (`gamepad.id()` makes a new string,
//! so it is read only then):
//!
//! 1. with the standard mapping, when the browser gives it;
//! 2. else, on Android, in the standard order all the same, when the pad
//!    has the shape of the arrays browsers there give every pad: they
//!    arrange each one that way and only withhold the word `standard`
//!    (`browser_system.rs`);
//! 3. else with the pad's layout from the known-pad tables
//!    (`known_gamepad.rs`), when its id names a vendor and product the
//!    table of the browser's desktop system has;
//! 4. else with the generic layout (`generic_gamepad.rs`).
//!
//! Which one is written to the console once per connected pad.
//!
//! A pad can leave and another take its slot between two polls (a tab in
//! the background polls nothing), so the poller would never see the slot
//! empty. The browser's connection events are noted for the slot
//! (`GamepadLayouts::pad_connected`, `pad_disconnected`), and the next poll
//! ends the slot's connection, as if it had polled empty, when:
//!
//! - a `gamepaddisconnected` came: the pad in the slot now is another
//!   connection, even if it reports the same id and mapping;
//! - only a `gamepadconnected` came and the pad's id or mapping differs from
//!   the one the slot was settled for. A late event for the pad already
//!   settled changes nothing.
//!
//! The host then hears the pad leave and the new one connect, at the new
//! pad's time and in that order, and the reading is settled again.

use std::time::Duration;

use super::browser_system::{has_android_shape, BrowserSystem};
use super::gamepad_ids::DeviceIds;
use super::generic_gamepad::GenericGamepad;
use super::known_gamepad::KnownGamepad;
use super::GamepadRumble;
use engine_core::host::input::HostInput;
use engine_core::MAX_CONTROLLERS;
#[cfg(any(test, target_arch = "wasm32"))]
use engine_core::{
    host::controller::HostControllerFrame, ControllerAxis, ControllerButton, ControllerSlot,
};
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::{JsCast, JsValue};
#[cfg(target_arch = "wasm32")]
use web_sys::{Gamepad, GamepadButton, GamepadMappingType};

/// How each slot reads its pad, and the system the browser runs on, which
/// decides how a pad without the standard mapping is read.
#[derive(Debug)]
#[cfg_attr(not(any(test, target_arch = "wasm32")), allow(dead_code))]
pub(super) struct GamepadLayouts {
    system: BrowserSystem,
    slots: [GamepadLayout; MAX_CONTROLLERS],
}

/// How one slot reads its pad, settled when the pad connects and cleared
/// when it leaves.
#[derive(Debug, Default)]
#[cfg_attr(not(any(test, target_arch = "wasm32")), allow(dead_code))]
struct GamepadLayout {
    reading: Reading,
    /// The connected pad's `Gamepad.id`, to tell another pad in the slot.
    id: String,
    /// A `gamepadconnected` came for the slot since the last poll.
    connected_event: bool,
    /// A `gamepaddisconnected` came for the slot since the last poll.
    disconnected_event: bool,
    /// Hat axes found so far, for the generic layout and for known layouts
    /// on Windows and macOS.
    generic: GenericGamepad,
}

/// Which of the four ways in the module docs a pad is read.
#[derive(Debug, Default)]
#[cfg_attr(not(any(test, target_arch = "wasm32")), allow(dead_code))]
enum Reading {
    /// The browser's `mapping == "standard"` indices.
    Standard,
    /// The same indices for a pad the browser gave no mapping, on Android.
    StandardOrder,
    /// The pad's layout from the known-pad tables.
    Known(KnownGamepad),
    /// The generic layout; also what a slot holds before a pad connects.
    #[default]
    Generic,
}

#[cfg_attr(not(any(test, target_arch = "wasm32")), allow(dead_code))]
impl GamepadLayouts {
    /// Layouts for pads in a browser on `system`.
    pub(super) fn new(system: BrowserSystem) -> Self {
        Self {
            system,
            slots: Default::default(),
        }
    }

    /// Notes a `gamepadconnected` for the pad at `Gamepad.index` `index`.
    pub(super) fn pad_connected(&mut self, index: usize) {
        if let Some(slot) = self.slots.get_mut(index) {
            slot.connected_event = true;
        }
    }

    /// Notes a `gamepaddisconnected` for the pad at `Gamepad.index` `index`.
    pub(super) fn pad_disconnected(&mut self, index: usize) {
        if let Some(slot) = self.slots.get_mut(index) {
            slot.disconnected_event = true;
        }
    }
}

/// How many buttons and axes a pad has, read when it connects.
#[derive(Debug, Clone, Copy)]
#[cfg_attr(not(any(test, target_arch = "wasm32")), allow(dead_code))]
struct PadShape {
    buttons: u32,
    axes: u32,
}

#[cfg_attr(not(any(test, target_arch = "wasm32")), allow(dead_code))]
impl GamepadLayout {
    /// Settles how a pad that just connected is read, from what the browser
    /// says of it and how many buttons and axes it has.
    fn connect(&mut self, system: BrowserSystem, id: &str, standard: bool, shape: PadShape) {
        self.reading = match system {
            _ if standard => Reading::Standard,
            // A pad of another shape didn't come from Android's arrays,
            // whatever the browser calls itself: it keeps the generic layout.
            BrowserSystem::Android if has_android_shape(shape.buttons, shape.axes) => {
                Reading::StandardOrder
            }
            BrowserSystem::Desktop(desktop) => DeviceIds::from_gamepad_id(id)
                .and_then(|ids| KnownGamepad::resolve(desktop, ids, shape.axes))
                .map_or(Reading::Generic, Reading::Known),
            BrowserSystem::Android | BrowserSystem::Other => Reading::Generic,
        };
        self.id.clear();
        self.id.push_str(id);
        self.generic.forget();
    }

    fn has_connection_events(&self) -> bool {
        self.connected_event || self.disconnected_event
    }

    /// Whether the connection events since the last poll end the slot's
    /// connection, now that it holds a pad with this id and mapping (see the
    /// module docs). Clears the events.
    fn connection_ends(&mut self, id: &str, standard: bool) -> bool {
        let same_pad = self.id == id && matches!(self.reading, Reading::Standard) == standard;
        let ends = self.disconnected_event || (self.connected_event && !same_pad);
        self.connected_event = false;
        self.disconnected_event = false;
        ends
    }

    fn forget(&mut self) {
        *self = Self::default();
    }

    #[cfg(any(test, target_arch = "wasm32"))]
    fn frame(
        &mut self,
        read_button: impl FnMut(u32) -> bool,
        read_axis: impl FnMut(u32) -> f32,
        axis_count: u32,
    ) -> HostControllerFrame {
        match &mut self.reading {
            Reading::Standard | Reading::StandardOrder => {
                standard_gamepad_frame(read_button, read_axis)
            }
            Reading::Known(known) => {
                known.frame(&mut self.generic, read_button, read_axis, axis_count)
            }
            Reading::Generic => self.generic.frame(read_button, read_axis, axis_count),
        }
    }
}

#[derive(Debug, Default)]
#[cfg_attr(not(any(test, target_arch = "wasm32")), allow(dead_code))]
pub(super) struct BrowserGamepadDiagnostics {
    #[allow(dead_code)]
    missing_get_gamepads_logged: bool,
    denied_logged: bool,
    other_error_logged: bool,
    /// Whether a pad has been read with the generic layout.
    non_standard_logged: bool,
    /// How many pads' readings have been written, against
    /// `MAX_READING_MESSAGES`.
    reading_messages: usize,
}

/// Readings written per page: one for each pad connecting, bounded for a
/// pad that keeps dropping and coming back.
const MAX_READING_MESSAGES: usize = 4 * MAX_CONTROLLERS;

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

    /// Says how the pad that just connected in `slot_index` is read.
    fn log_reading(&mut self, slot_index: usize, id: &str, layout: &GamepadLayout) {
        if let Reading::Generic = layout.reading {
            self.non_standard_logged = true;
        }
        if self.reading_messages >= MAX_READING_MESSAGES {
            return;
        }
        self.reading_messages += 1;
        match &layout.reading {
            Reading::Standard => log_info(&format!(
                "browser gamepad {slot_index} ({id}) is read with the standard mapping"
            )),
            Reading::StandardOrder => log_info(&format!(
                "browser gamepad {slot_index} ({id}) has no standard mapping; it is read in \
                 the standard order, which Android browsers give every pad in"
            )),
            Reading::Known(known) => log_info(&format!(
                "browser gamepad {slot_index} ({id}) is read with the known layout for {} on {}",
                known.ids(),
                known.system()
            )),
            Reading::Generic => log_warning(&format!(
                "browser gamepad {slot_index} ({id}) has no standard mapping and no known \
                 layout; it is read with the generic layout"
            )),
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

    #[cfg(test)]
    pub(super) fn reading_messages(&self) -> usize {
        self.reading_messages
    }
}

#[cfg(target_arch = "wasm32")]
pub(super) fn poll_gamepads_for_frame(
    host: &mut HostInput,
    diagnostics: &mut BrowserGamepadDiagnostics,
    layouts: &mut GamepadLayouts,
    rumble: &GamepadRumble,
    now: Duration,
) {
    let Some(polled) = crate::browser::with_navigator(|navigator| navigator.get_gamepads()) else {
        diagnostics.log_missing_get_gamepads();
        return;
    };

    let gamepads = match polled {
        Ok(gamepads) => gamepads,
        Err(error) => {
            diagnostics.log_poll_error(&error);
            return;
        }
    };

    let system = layouts.system;
    for (slot_index, layout) in layouts.slots.iter_mut().enumerate() {
        let slot = ControllerSlot::from_index(slot_index);
        let gamepad = (slot_index < gamepads.length() as usize)
            .then(|| gamepads.get(slot_index as u32))
            .and_then(|value| value.dyn_into::<Gamepad>().ok())
            .filter(Gamepad::connected);
        let Some(gamepad) = gamepad else {
            host.disconnect_controller(slot, now);
            layout.forget();
            continue;
        };

        let time = Duration::from_secs_f64((gamepad.timestamp() / 1000.0).max(0.0)).min(now);
        let buttons = gamepad.buttons();
        let axes = gamepad.axes();
        let standard = || gamepad.mapping() == GamepadMappingType::Standard;
        // Read once per connection or connection event, never per frame.
        let mut id = None;
        if layout.has_connection_events() {
            let fresh = gamepad.id();
            if layout.connection_ends(&fresh, standard()) {
                // At the new pad's time, so it replays before the connection.
                host.disconnect_controller(slot, time);
                layout.forget();
            }
            id = Some(fresh);
        }
        if !host.is_controller_connected(slot) {
            let id = id.unwrap_or_else(|| gamepad.id());
            host.connect_controller(slot, &id, time);
            host.set_controller_rumble(slot, rumble.supports(&gamepad));
            let shape = PadShape {
                buttons: buttons.length(),
                axes: axes.length(),
            };
            layout.connect(system, &id, standard(), shape);
            diagnostics.log_reading(slot_index, &id, layout);
        }
        let read_button = |index| button_pressed(&buttons, index);
        let read_axis = |index| axis_value(&axes, index);
        let frame = layout.frame(read_button, read_axis, axes.length());
        host.controller(slot, frame, time);
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn poll_gamepads_for_frame(
    _host: &mut HostInput,
    _diagnostics: &mut BrowserGamepadDiagnostics,
    _layouts: &mut GamepadLayouts,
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

#[cfg(target_arch = "wasm32")]
fn log_info(message: &str) {
    web_sys::console::info_1(&JsValue::from_str(message));
}

#[cfg(not(target_arch = "wasm32"))]
fn log_warning(_message: &str) {}

#[cfg(not(target_arch = "wasm32"))]
fn log_info(_message: &str) {}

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
    /// What the pad's `Gamepad.id` would be.
    id: &'static str,
    buttons: [bool; SYNTHETIC_BUTTONS],
    /// How many of `buttons` the pad has; the rest read released.
    button_count: usize,
    /// Room for a hat at index 9, where Chromium puts one.
    axes: [f32; SYNTHETIC_AXES],
    /// How many of `axes` the pad has; the rest read centred.
    axis_count: usize,
}

/// The standard layout's buttons with its center button.
#[cfg(test)]
const SYNTHETIC_BUTTONS: usize = 17;
#[cfg(test)]
const SYNTHETIC_AXES: usize = 10;
/// The buttons a pad without the standard mapping starts with: those the
/// generic layout reads, as on a DirectInput pad.
#[cfg(test)]
const RAW_PAD_BUTTONS: usize = 12;

#[cfg(test)]
impl SyntheticGamepad {
    pub(super) const fn standard() -> Self {
        Self {
            standard: true,
            id: "",
            buttons: [false; SYNTHETIC_BUTTONS],
            button_count: SYNTHETIC_BUTTONS,
            axes: [0.0; SYNTHETIC_AXES],
            axis_count: SYNTHETIC_AXES,
        }
    }

    pub(super) const fn non_standard() -> Self {
        Self {
            standard: false,
            id: "",
            buttons: [false; SYNTHETIC_BUTTONS],
            button_count: RAW_PAD_BUTTONS,
            axes: [0.0; SYNTHETIC_AXES],
            axis_count: SYNTHETIC_AXES,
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

    pub(super) fn with_id(mut self, id: &'static str) -> Self {
        self.id = id;
        self
    }

    /// The pad with this many buttons and axes.
    pub(super) fn with_shape(mut self, button_count: usize, axis_count: usize) -> Self {
        assert!(button_count <= SYNTHETIC_BUTTONS && axis_count <= SYNTHETIC_AXES);
        self.button_count = button_count;
        self.axis_count = axis_count;
        self
    }

    fn shape(&self) -> PadShape {
        PadShape {
            buttons: self.button_count as u32,
            axes: self.axis_count as u32,
        }
    }

    fn button(&self, index: u32) -> bool {
        (index as usize) < self.button_count && self.buttons[index as usize]
    }

    fn axis(&self, index: u32) -> f32 {
        if (index as usize) < self.axis_count {
            self.axes[index as usize]
        } else {
            0.0
        }
    }
}

#[cfg(test)]
impl GamepadLayouts {
    /// Takes the browser for one on `system`.
    pub(super) fn set_system_for_test(&mut self, system: BrowserSystem) {
        self.system = system;
    }
}

#[cfg(test)]
pub(super) fn poll_synthetic_gamepads_for_frame(
    gamepads: &[Option<SyntheticGamepad>],
    host: &mut HostInput,
    diagnostics: &mut BrowserGamepadDiagnostics,
    layouts: &mut GamepadLayouts,
    now: Duration,
) {
    let system = layouts.system;
    for (slot_index, layout) in layouts.slots.iter_mut().enumerate() {
        let slot = ControllerSlot::from_index(slot_index);
        let Some(gamepad) = gamepads.get(slot_index).copied().flatten() else {
            host.disconnect_controller(slot, now);
            layout.forget();
            continue;
        };
        if layout.has_connection_events() && layout.connection_ends(gamepad.id, gamepad.standard) {
            host.disconnect_controller(slot, now);
            layout.forget();
        }
        if !host.is_controller_connected(slot) {
            layout.connect(system, gamepad.id, gamepad.standard, gamepad.shape());
            diagnostics.log_reading(slot_index, gamepad.id, layout);
        }
        let read_button = |index: u32| gamepad.button(index);
        let read_axis = |index: u32| gamepad.axis(index);
        let frame = layout.frame(read_button, read_axis, gamepad.shape().axes);
        host.controller(slot, frame, now);
    }
}
