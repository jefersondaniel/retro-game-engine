//! Android controller rules: which device is a pad, which slot it gets, and
//! how its keys and axes become one `HostControllerFrame` (ADR 0054).
//!
//! This file and `android_pads/layout.rs` hold only decisions, over plain
//! numbers, so their tests run on every host. Reading Android's input queue lives in `controller_android.rs`
//! and asking Android about devices in `android_devices.rs`.
//!
//! Android facts these rules rest on, read in AOSP 5.1, 8.1 and 14:
//! - The reader gives a device one key source, chosen from its class, so a key
//!   event's source says little: a stick whose buttons are all `BUTTON_1..16`
//!   sends keys as plain `KEYBOARD`. Devices are classified by what they
//!   support as a whole, and the event's own source only when the device is
//!   unknown or virtual.
//! - Device ids grow and are never reused, so an id that was listed and has
//!   gone can only be a late event from a removed device.
//! - Axis values are absolute and every motion event carries all of them, and
//!   nothing is zeroed inside `flat`, so the collector's deadzone still matters.

#![cfg_attr(not(target_os = "android"), allow(dead_code))]

use std::time::Duration;

use engine_core::{
    host::{controller::HostControllerFrame, input::HostInput},
    ControllerAxis, ControllerButton, ControllerSlot, MAX_CONTROLLERS,
};

/// `android.view.InputDevice.SOURCE_*` values.
pub(super) mod source {
    pub const KEYBOARD: u32 = 0x0000_0101;
    pub const DPAD: u32 = 0x0000_0201;
    pub const GAMEPAD: u32 = 0x0000_0401;
    pub const JOYSTICK: u32 = 0x0100_0010;
    /// The class bit shared by joystick motion, whatever the rest says.
    pub const CLASS_JOYSTICK: u32 = 0x0000_0010;
    /// The class bit shared by touchscreens, mice and styluses.
    pub const CLASS_POINTER: u32 = 0x0000_0002;
}

/// `android.view.MotionEvent.AXIS_*` values.
pub(super) mod axis {
    pub const X: i32 = 0;
    pub const Y: i32 = 1;
    pub const Z: i32 = 11;
    pub const RX: i32 = 12;
    pub const RY: i32 = 13;
    pub const RZ: i32 = 14;
    pub const HAT_X: i32 = 15;
    pub const HAT_Y: i32 = 16;
    pub const LTRIGGER: i32 = 17;
    pub const RTRIGGER: i32 = 18;
    pub const GAS: i32 = 22;
    pub const BRAKE: i32 = 23;

    /// Every axis the host reads, to ask a device which ones it has.
    pub const READ: [i32; 12] = [
        X, Y, Z, RX, RY, RZ, HAT_X, HAT_Y, LTRIGGER, RTRIGGER, GAS, BRAKE,
    ];
}

// android.view.KeyEvent key codes.
pub(super) const KEYCODE_BACK: u32 = 4;
pub(super) const KEYCODE_MENU: u32 = 82;
const KEYCODE_DPAD_UP: u32 = 19;
const KEYCODE_DPAD_DOWN: u32 = 20;
const KEYCODE_DPAD_LEFT: u32 = 21;
const KEYCODE_DPAD_RIGHT: u32 = 22;
const KEYCODE_DPAD_CENTER: u32 = 23;
const KEYCODE_BUTTON_A: u32 = 96;
const KEYCODE_BUTTON_MODE: u32 = 110;
const KEYCODE_BUTTON_1: u32 = 188;
const KEYCODE_BUTTON_16: u32 = 203;

/// Whether a key code is one of Android's game buttons. These are always
/// marked handled, even when unused, because `Generic.kcm` gives them fallback
/// keys: an unhandled `BUTTON_B` comes back as `BACK`, which closes the app.
pub(super) fn is_game_button(keycode: u32) -> bool {
    (KEYCODE_BUTTON_A..=KEYCODE_BUTTON_MODE).contains(&keycode)
        || (KEYCODE_BUTTON_1..=KEYCODE_BUTTON_16).contains(&keycode)
}

/// A pad's keys. Several codes may share a button, so a release only clears
/// the button when no other code still holds it (see `PadState::buttons`).
///
/// Android's Xbox 360 layout at API 22-27 reports a center button as `BACK`, and
/// SDL and Godot read a pad's `BACK` and `MENU` as Select and Start. `BUTTON_C` and `Z` are the extra face buttons of six-button
/// layouts, on the shoulders because that is where the default mapping puts
/// the fighter buttons C and Z. `BUTTON_1..16` are what sticks without a
/// gamepad layout send; they follow the order of `ControllerButton::ALL`, which
/// is the W3C standard order.
const PAD_KEYS: [(u32, ControllerButton); 37] = [
    (KEYCODE_BUTTON_A, ControllerButton::South),
    (97, ControllerButton::East),           // BUTTON_B
    (98, ControllerButton::LeftShoulder),   // BUTTON_C
    (99, ControllerButton::West),           // BUTTON_X
    (100, ControllerButton::North),         // BUTTON_Y
    (101, ControllerButton::RightShoulder), // BUTTON_Z
    (102, ControllerButton::LeftShoulder),  // BUTTON_L1
    (103, ControllerButton::RightShoulder), // BUTTON_R1
    (104, ControllerButton::LeftTrigger),   // BUTTON_L2
    (105, ControllerButton::RightTrigger),  // BUTTON_R2
    (106, ControllerButton::LeftStick),     // BUTTON_THUMBL
    (107, ControllerButton::RightStick),    // BUTTON_THUMBR
    (108, ControllerButton::Start),         // BUTTON_START
    (109, ControllerButton::Select),        // BUTTON_SELECT
    (KEYCODE_BACK, ControllerButton::Select),
    (KEYCODE_MENU, ControllerButton::Start),
    (KEYCODE_DPAD_UP, ControllerButton::DpadUp),
    (KEYCODE_DPAD_DOWN, ControllerButton::DpadDown),
    (KEYCODE_DPAD_LEFT, ControllerButton::DpadLeft),
    (KEYCODE_DPAD_RIGHT, ControllerButton::DpadRight),
    (KEYCODE_DPAD_CENTER, ControllerButton::South),
    (KEYCODE_BUTTON_1, ControllerButton::South),
    (189, ControllerButton::East),
    (190, ControllerButton::West),
    (191, ControllerButton::North),
    (192, ControllerButton::LeftShoulder),
    (193, ControllerButton::RightShoulder),
    (194, ControllerButton::LeftTrigger),
    (195, ControllerButton::RightTrigger),
    (196, ControllerButton::Select),
    (197, ControllerButton::Start),
    (198, ControllerButton::LeftStick),
    (199, ControllerButton::RightStick),
    (200, ControllerButton::DpadUp),
    (201, ControllerButton::DpadDown),
    (202, ControllerButton::DpadLeft),
    (KEYCODE_BUTTON_16, ControllerButton::DpadRight),
];

/// The position of a key code in `PAD_KEYS`, which is its bit in `held_keys`.
fn pad_key(keycode: u32) -> Option<usize> {
    PAD_KEYS.iter().position(|&(code, _)| code == keycode)
}

/// The buttons of a device that only has a D-pad and a center key.
fn dpad_device_key(keycode: u32) -> bool {
    matches!(
        keycode,
        KEYCODE_DPAD_UP
            | KEYCODE_DPAD_DOWN
            | KEYCODE_DPAD_LEFT
            | KEYCODE_DPAD_RIGHT
            | KEYCODE_DPAD_CENTER
    )
}

mod layout;
use layout::{AxisWatch, PadLayout};

/// The axes a device has, as a bit per `AXIS_*` number (all of them below 64).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct AxisSet(u64);

impl AxisSet {
    pub(super) fn with(mut self, axis: i32) -> Self {
        self.0 |= 1 << axis;
        self
    }

    fn has(self, axis: i32) -> bool {
        self.0 & (1 << axis) != 0
    }
}

/// What the host needs from `android.view.InputDevice`.
#[derive(Debug, Clone, Default)]
pub(super) struct DeviceInfo {
    pub(super) name: String,
    pub(super) sources: u32,
    /// `getKeyboardType() == KEYBOARD_TYPE_ALPHABETIC`: it has letter keys.
    pub(super) alphabetic: bool,
    pub(super) is_virtual: bool,
    pub(super) axes: AxisSet,
    pub(super) vendor_id: u16,
    pub(super) product_id: u16,
    /// `getVibrator().hasVibrator()`: the device has motors the host can
    /// rumble.
    pub(super) has_vibrator: bool,
}

/// Android fingerprint readers that report themselves as game devices. The list
/// is Godot's (`GodotInputHandler.java`, `JOYPAD_IGNORE_LIST`, b251066).
const NOT_PADS: [&str; 6] = [
    "uinput-fpc",
    "uinput-goodix",
    "uinput-synaptics",
    "uinput-elan",
    "uinput-vfs",
    "uinput-atrus",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum DeviceKind {
    /// A game controller: gets a slot when it connects.
    Pad,
    /// No letter keys and no game source, only a D-pad and a center key. On
    /// some devices it is the only control there is, so it drives a slot until
    /// a real pad connects, and its arrows also reach the keyboard.
    DpadKeys,
    /// Everything else, including the navigation bar's Back key.
    Keyboard,
}

/// Classify a device from what it supports as a whole.
pub(super) fn classify(info: &DeviceInfo) -> DeviceKind {
    let supports = |source: u32| info.sources & source == source;
    let game_source = supports(source::JOYSTICK) || (supports(source::GAMEPAD) && !info.alphabetic);
    if game_source && !NOT_PADS.iter().any(|name| info.name.contains(name)) {
        DeviceKind::Pad
    } else if supports(source::DPAD) && !info.alphabetic {
        DeviceKind::DpadKeys
    } else {
        DeviceKind::Keyboard
    }
}

/// Classify from one event when no `InputDevice` can answer: the device is not
/// in Android's list yet, or it is the virtual device that `input` and other
/// injectors send through, which may claim any source.
fn classify_event(event_source: u32) -> DeviceKind {
    let supports = |source: u32| event_source & source == source;
    if supports(source::JOYSTICK) || supports(source::GAMEPAD) {
        DeviceKind::Pad
    } else if supports(source::DPAD) && !supports(source::KEYBOARD) {
        DeviceKind::DpadKeys
    } else {
        DeviceKind::Keyboard
    }
}

/// How far a trigger must travel to read as pressed, and how far back to read
/// as released; the gap stops a resting finger from chattering.
const TRIGGER_PRESS: f32 = 0.5;
const TRIGGER_RELEASE: f32 = 0.4;
/// A hat reports -1, 0 or 1; the threshold only absorbs rounding.
const HAT_THRESHOLD: f32 = 0.5;

/// One pad's physical state, kept per source so that a D-pad that reports
/// through both keys and a hat, or a trigger through both a key and an axis,
/// holds its button while either source does.
#[derive(Debug, Clone, Copy, Default)]
struct PadState {
    /// A bit per entry in `PAD_KEYS`.
    held_keys: u64,
    hat_x: f32,
    hat_y: f32,
    left_trigger: bool,
    right_trigger: bool,
    sticks: [f32; ControllerAxis::COUNT],
}

impl PadState {
    fn set_key(&mut self, index: usize, down: bool) {
        if down {
            self.held_keys |= 1 << index;
        } else {
            self.held_keys &= !(1 << index);
        }
    }

    fn set_axes(&mut self, layout: PadLayout, read: &impl Fn(i32) -> f32) {
        self.sticks[ControllerAxis::LeftX.index()] = read(axis::X);
        self.sticks[ControllerAxis::LeftY.index()] = read(axis::Y);
        self.hat_x = read(axis::HAT_X);
        self.hat_y = read(axis::HAT_Y);
        self.set_right_side(layout, read);
    }

    /// The axes whose meaning depends on the layout.
    fn set_right_side(&mut self, layout: PadLayout, read: &impl Fn(i32) -> f32) {
        self.sticks[ControllerAxis::RightX.index()] = read(layout.right_stick.0);
        self.sticks[ControllerAxis::RightY.index()] = read(layout.right_stick.1);
        // `LTRIGGER` is mirrored to `BRAKE` by the reader, but a layout file may
        // name either one, so read both. Trigger axes rest at 0.
        let (left, right) = if let Some((left, right)) = layout.centered_triggers {
            ((read(left) + 1.0) / 2.0, (read(right) + 1.0) / 2.0)
        } else {
            (
                read(axis::LTRIGGER).max(read(axis::BRAKE)),
                read(axis::RTRIGGER).max(read(axis::GAS)),
            )
        };
        self.left_trigger = past_trigger_threshold(self.left_trigger, left);
        self.right_trigger = past_trigger_threshold(self.right_trigger, right);
    }

    fn frame(&self) -> HostControllerFrame {
        let mut frame = HostControllerFrame::new();
        for (index, &(_, button)) in PAD_KEYS.iter().enumerate() {
            if self.held_keys & (1 << index) != 0 {
                frame.set_button(button, true);
            }
        }
        let mut hold = |button: ControllerButton, held: bool| {
            if held {
                frame.set_button(button, true);
            }
        };
        hold(ControllerButton::DpadLeft, self.hat_x < -HAT_THRESHOLD);
        hold(ControllerButton::DpadRight, self.hat_x > HAT_THRESHOLD);
        hold(ControllerButton::DpadUp, self.hat_y < -HAT_THRESHOLD);
        hold(ControllerButton::DpadDown, self.hat_y > HAT_THRESHOLD);
        hold(ControllerButton::LeftTrigger, self.left_trigger);
        hold(ControllerButton::RightTrigger, self.right_trigger);
        for &stick in ControllerAxis::ALL {
            frame.set_normalized_axis(stick, self.sticks[stick.index()]);
        }
        frame
    }
}

fn past_trigger_threshold(was_down: bool, value: f32) -> bool {
    if was_down {
        value >= TRIGGER_RELEASE
    } else {
        value > TRIGGER_PRESS
    }
}

#[derive(Debug)]
struct Device {
    id: i32,
    kind: DeviceKind,
    /// Kind comes from each event's source, not from the device.
    per_event_kind: bool,
    /// Android's list has named this id, so leaving the list means removal.
    listed: bool,
    last_event: Duration,
    name: String,
    layout: PadLayout,
    watch: AxisWatch,
    state: PadState,
    slot: Option<usize>,
    has_vibrator: bool,
}

impl Device {
    fn new(id: i32, info: Option<DeviceInfo>, event_source: u32, time: Duration) -> Self {
        let per_event_kind = info.as_ref().is_none_or(|info| info.is_virtual);
        let kind = match &info {
            Some(info) if !info.is_virtual => classify(info),
            _ => classify_event(event_source),
        };
        let info = info.unwrap_or_default();
        let layout = PadLayout::of(&info);
        let has_vibrator = info.has_vibrator;
        Self {
            id,
            kind,
            per_event_kind,
            listed: false,
            last_event: time,
            name: info.name,
            layout,
            watch: AxisWatch::default(),
            state: PadState::default(),
            slot: None,
            has_vibrator,
        }
    }

    fn is_real_pad(&self) -> bool {
        self.kind == DeviceKind::Pad && !self.per_event_kind
    }
}

/// How long a pad known only from its events survives without appearing in
/// Android's list or sending another event.
const UNLISTED_IDLE_LIMIT: Duration = Duration::from_secs(5);

/// Which device an event came from, and the source it claims.
#[derive(Debug, Clone, Copy)]
pub(super) struct Origin {
    pub(super) id: i32,
    pub(super) source: u32,
}

/// What the host should do with a key after the pads have seen it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum KeyRoute {
    /// A pad used it. Keyboards and system buttons must not see it.
    Pad,
    /// A D-pad device used it, and it is also the keyboard's arrow key.
    PadAndKeyboard,
    /// Not a pad's: treat it as a keyboard or system key.
    Keyboard,
}

/// Every Android input device the host knows, with the slots of its pads.
#[derive(Debug, Default)]
pub(super) struct PadTable {
    devices: Vec<Device>,
    slots_taken: u16,
    /// Newest id Android has listed. Ids grow, so an unknown id at or below
    /// this one belonged to a device that has already gone.
    newest_listed: i32,
    scan_requested: bool,
}

const _: () = assert!(MAX_CONTROLLERS <= u16::BITS as usize);

impl PadTable {
    /// True once, after something happened that a scan should look at sooner
    /// than its timer: an unknown device, or a cancel that may mean unplugged.
    pub(super) fn take_scan_request(&mut self) -> bool {
        std::mem::take(&mut self.scan_requested)
    }

    /// Reconcile with Android's device list. `lookup` is asked once per id that
    /// is new here.
    pub(super) fn sync(
        &mut self,
        listed: &[i32],
        mut lookup: impl FnMut(i32) -> Option<DeviceInfo>,
        host: &mut HostInput,
        time: Duration,
    ) {
        let gone = |device: &Device| {
            if listed.contains(&device.id) {
                return false;
            }
            device.listed || time.saturating_sub(device.last_event) > UNLISTED_IDLE_LIMIT
        };
        let mut index = 0;
        while index < self.devices.len() {
            if gone(&self.devices[index]) {
                let device = self.devices.swap_remove(index);
                self.free_slot(device.slot, host, time);
            } else {
                index += 1;
            }
        }
        for &id in listed {
            self.newest_listed = self.newest_listed.max(id);
            if let Some(known) = self.position(id) {
                let device = &mut self.devices[known];
                // Its first event beat Android's list: now the device can say
                // what it is. A name can't follow, as the slot is connected.
                if !device.listed && device.per_event_kind {
                    if let Some(info) = lookup(id).filter(|info| !info.is_virtual) {
                        device.kind = classify(&info);
                        device.layout = PadLayout::of(&info);
                        device.per_event_kind = false;
                        device.has_vibrator = info.has_vibrator;
                        if let Some(slot) = device.slot {
                            host.set_controller_rumble(
                                ControllerSlot::from_index(slot),
                                info.has_vibrator,
                            );
                        }
                    }
                }
                device.listed = true;
                continue;
            }
            let Some(info) = lookup(id) else {
                continue;
            };
            let mut device = Device::new(id, Some(info), 0, time);
            device.listed = true;
            let index = self.devices.len();
            self.devices.push(device);
            if self.devices[index].is_real_pad() {
                self.connect_real_pad(index, host, time);
            }
        }
        self.settle_layouts(host, time);
    }

    /// Correct undecided pads from where their axes have settled.
    fn settle_layouts(&mut self, host: &mut HostInput, time: Duration) {
        for index in 0..self.devices.len() {
            let device = &mut self.devices[index];
            if !device.layout.undecided || !device.watch.update(&mut device.layout, time) {
                continue;
            }
            let watch = device.watch;
            device.state.left_trigger = false;
            device.state.right_trigger = false;
            device
                .state
                .set_right_side(device.layout, &|axis| watch.value(axis));
            self.send_frame(index, host, time);
        }
    }

    /// A key from `origin`. `lookup` answers for a device not yet in the table.
    pub(super) fn key(
        &mut self,
        origin: Origin,
        keycode: u32,
        down: bool,
        lookup: impl FnOnce(i32) -> Option<DeviceInfo>,
        host: &mut HostInput,
        time: Duration,
    ) -> KeyRoute {
        let Some(index) = self.device_for_event(origin, lookup, host, time) else {
            return KeyRoute::Pad;
        };
        let keycode = self.devices[index].layout.keys.standard_key(keycode);
        let route = match self.event_kind(index, origin.source) {
            DeviceKind::Pad => match pad_key(keycode) {
                Some(key) => {
                    self.devices[index].state.set_key(key, down);
                    KeyRoute::Pad
                }
                None if is_game_button(keycode) => return KeyRoute::Pad,
                None => return KeyRoute::Keyboard,
            },
            DeviceKind::DpadKeys if dpad_device_key(keycode) => {
                let key = pad_key(keycode).expect("the D-pad keys are in PAD_KEYS");
                self.devices[index].state.set_key(key, down);
                if keycode == KEYCODE_DPAD_CENTER {
                    KeyRoute::Pad
                } else {
                    KeyRoute::PadAndKeyboard
                }
            }
            DeviceKind::DpadKeys | DeviceKind::Keyboard => return KeyRoute::Keyboard,
        };
        self.send_frame(index, host, time);
        route
    }

    /// One sample of axis values from `origin`; `read` gives each `AXIS_*`.
    /// Only joystick-class motion belongs here.
    pub(super) fn axes(
        &mut self,
        origin: Origin,
        read: impl Fn(i32) -> f32,
        lookup: impl FnOnce(i32) -> Option<DeviceInfo>,
        host: &mut HostInput,
        time: Duration,
    ) {
        let Some(index) = self.device_for_event(origin, lookup, host, time) else {
            return;
        };
        if self.event_kind(index, origin.source) != DeviceKind::Pad {
            return;
        }
        let device = &mut self.devices[index];
        device.state.set_axes(device.layout, &read);
        if device.layout.undecided {
            device.watch.observe(&read, time);
        }
        self.send_frame(index, host, time);
    }

    /// Joystick `ACTION_CANCEL`: focus is going or the device has gone. Its
    /// values are only the last ones, and this changes nothing yet. Zeroing the
    /// axes here would hide a held stick from `release_all`, whose rule is to
    /// ignore it until it is let go. Focus loss clears the state next, and a
    /// removal is what the scan is for.
    pub(super) fn request_scan(&mut self) {
        self.scan_requested = true;
    }

    /// The collector has released everything; forget what pads were holding.
    /// Android resends every axis with the next change, and nothing before it.
    pub(super) fn focus_lost(&mut self) {
        for device in &mut self.devices {
            device.state = PadState::default();
        }
    }

    fn position(&self, id: i32) -> Option<usize> {
        self.devices.iter().position(|device| device.id == id)
    }

    fn event_kind(&self, index: usize, event_source: u32) -> DeviceKind {
        let device = &self.devices[index];
        if device.per_event_kind {
            classify_event(event_source)
        } else {
            device.kind
        }
    }

    /// The device an event belongs to, added when it is new. `None` for a late
    /// event from a device that has gone.
    fn device_for_event(
        &mut self,
        origin: Origin,
        lookup: impl FnOnce(i32) -> Option<DeviceInfo>,
        host: &mut HostInput,
        time: Duration,
    ) -> Option<usize> {
        if let Some(index) = self.position(origin.id) {
            self.devices[index].last_event = time;
            return Some(index);
        }
        let info = lookup(origin.id);
        if info.is_none() && origin.id > 0 && origin.id <= self.newest_listed {
            return None;
        }
        self.scan_requested = true;
        let index = self.devices.len();
        self.devices
            .push(Device::new(origin.id, info, origin.source, time));
        if self.devices[index].is_real_pad() {
            self.connect_real_pad(index, host, time);
        }
        Some(index)
    }

    /// Give a pad the first free slot. A device that only stands in for a pad
    /// gives its slot up first, so the first pad is always player one.
    fn connect_real_pad(&mut self, index: usize, host: &mut HostInput, time: Duration) {
        for other in 0..self.devices.len() {
            if other != index && !self.devices[other].is_real_pad() {
                let slot = self.devices[other].slot.take();
                self.devices[other].state = PadState::default();
                self.free_slot(slot, host, time);
            }
        }
        self.assign_slot(index, host, time);
    }

    fn assign_slot(&mut self, index: usize, host: &mut HostInput, time: Duration) {
        let free = (0..MAX_CONTROLLERS).find(|slot| self.slots_taken & (1 << slot) == 0);
        if let Some(slot) = free {
            self.slots_taken |= 1 << slot;
            self.devices[index].slot = Some(slot);
            host.connect_controller(
                ControllerSlot::from_index(slot),
                &self.devices[index].name,
                time,
            );
            host.set_controller_rumble(
                ControllerSlot::from_index(slot),
                self.devices[index].has_vibrator,
            );
        }
    }

    /// The Android device id in a slot, for rumbling it.
    pub(super) fn device_in_slot(&self, slot: ControllerSlot) -> Option<i32> {
        self.devices
            .iter()
            .find(|device| device.slot == Some(slot.index()))
            .map(|device| device.id)
    }

    fn free_slot(&mut self, slot: Option<usize>, host: &mut HostInput, time: Duration) {
        if let Some(slot) = slot {
            self.slots_taken &= !(1 << slot);
            host.disconnect_controller(ControllerSlot::from_index(slot), time);
        }
    }

    /// Send the device's frame. A stand-in connects on its first press, and
    /// not at all while a real pad is connected.
    fn send_frame(&mut self, index: usize, host: &mut HostInput, time: Duration) {
        if self.devices[index].slot.is_none() {
            let real_pad_connected = self
                .devices
                .iter()
                .any(|device| device.is_real_pad() && device.slot.is_some());
            if real_pad_connected {
                return;
            }
            self.assign_slot(index, host, time);
        }
        let device = &self.devices[index];
        if let Some(slot) = device.slot {
            host.controller(ControllerSlot::from_index(slot), device.state.frame(), time);
        }
    }
}

#[cfg(test)]
#[path = "android_pads/tests.rs"]
mod tests;
