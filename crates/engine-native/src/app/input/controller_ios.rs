//! Controller adapter for iOS: Apple's GameController framework.
//!
//! gilrs has no iOS backend and winit does not expose Apple's pads, so the
//! host reads `GCController` itself, through `objc2` messages as the rest of
//! the iOS host does. Every pad with an extended gamepad profile (Xbox,
//! PlayStation, MFi and the like) gets a slot; profiles with fewer controls,
//! such as the Siri Remote's, are left out.
//!
//! - **Finding pads:** `GCController.controllers` is asked every
//!   [`SCAN_INTERVAL`], not every frame, as it builds a new array each time.
//!   A pad that leaves is released by the next scan, so a held button reads
//!   held for at most that long after it is unplugged.
//! - **Slots:** first free slot, reusing freed ones (`apple_pads.rs`), as on
//!   Android. The controller object is the pad's identity while it stays
//!   connected; it is retained while it has a slot.
//! - **Reading:** each frame, every slotted pad's profile is read element by
//!   element into an `ExtendedGamepadState`, inside an autorelease pool so
//!   the framework's objects don't pile up within a run-loop turn.
//! - **Rumble:** GameController's haptics need a Core Haptics engine per pad,
//!   which this host doesn't run yet, so requests are dropped.
//!
//! This file is only the framework boundary; the mapping and slot rules are
//! in `apple_pads.rs`, with tests that run on every host.

use std::ffi::{c_char, CStr};
use std::time::Duration;

use engine_core::{
    host::{controller::HostControllerFrame, input::HostInput},
    log, ControllerSlot, Rumble, MAX_CONTROLLERS,
};
use objc2::msg_send;
use objc2::rc::{autoreleasepool, Retained};
use objc2::runtime::{AnyClass, AnyObject, Bool};

use super::apple_pads::{ExtendedGamepadState, PadSlots, StickValue};
use super::NativeClock;

#[link(name = "GameController", kind = "framework")]
extern "C" {}

/// How often the host asks which pads are connected.
const SCAN_INTERVAL: Duration = Duration::from_millis(250);

pub(super) struct NativeControllerInput {
    /// `GCController`, when the framework is there.
    controller_class: Option<&'static AnyClass>,
    /// Pads by their controller object's address.
    slots: PadSlots<usize>,
    /// Each slot's controller object, kept alive while it has the slot.
    controllers: [Option<Retained<AnyObject>>; MAX_CONTROLLERS],
    next_scan: Duration,
}

impl NativeControllerInput {
    pub(super) fn new() -> anyhow::Result<Self> {
        let controller_class = AnyClass::get("GCController");
        if controller_class.is_none() {
            log::warn!("the GameController framework is unavailable; controllers are disabled");
        }
        Ok(Self {
            controller_class,
            slots: PadSlots::default(),
            controllers: Default::default(),
            next_scan: Duration::ZERO,
        })
    }

    pub(super) fn poll(&mut self, host: &mut HostInput, clock: &NativeClock) {
        let now = clock.now();
        autoreleasepool(|_| {
            if now >= self.next_scan {
                self.next_scan = now + SCAN_INTERVAL;
                self.scan(host, now);
            }
            for (slot, _) in self.slots.occupied() {
                let frame = self.controllers[slot.index()]
                    .as_deref()
                    .map_or_else(HostControllerFrame::new, read_pad);
                host.controller(slot, frame, now);
            }
        });
    }

    /// Releases pads that left and gives new ones a slot.
    fn scan(&mut self, host: &mut HostInput, now: Duration) {
        let Some(class) = self.controller_class else {
            return;
        };
        // SAFETY: `+[GCController controllers]` returns an NSArray of
        // GCController (possibly empty, never nil), alive for this
        // autorelease pool; `count` and `objectAtIndex:` stay within it.
        let listed: *mut AnyObject = unsafe { msg_send![class, controllers] };
        let count: usize = if listed.is_null() {
            0
        } else {
            unsafe { msg_send![listed, count] }
        };
        let listed_at =
            |index: usize| -> *mut AnyObject { unsafe { msg_send![listed, objectAtIndex: index] } };

        let controllers = &mut self.controllers;
        self.slots.release_missing(
            |address| (0..count).any(|index| listed_at(index) as usize == address),
            |slot: ControllerSlot| {
                controllers[slot.index()] = None;
                host.disconnect_controller(slot, now);
            },
        );

        for index in 0..count {
            let controller = listed_at(index);
            let address = controller as usize;
            if self.slots.slot_of(address).is_some() || extended_gamepad(controller).is_null() {
                continue;
            }
            let Some(slot) = self.slots.assign(address) else {
                break;
            };
            // SAFETY: `controller` is a live GCController from the array.
            self.controllers[slot.index()] = unsafe { Retained::retain(controller) };
            host.connect_controller(slot, &vendor_name(controller), now);
        }
    }

    /// No pads rumble on this host yet; the requests are dropped.
    pub(super) fn apply_rumble(&mut self, rumble: &mut Rumble) {
        engine_core::host::rumble::take_requests(rumble).for_each(drop);
    }
}

/// The pad's extended gamepad profile, or null when it has none.
fn extended_gamepad(controller: *mut AnyObject) -> *mut AnyObject {
    // SAFETY: `extendedGamepad` is a GCController property, nil when the
    // pad has no extended profile.
    unsafe { msg_send![controller, extendedGamepad] }
}

fn vendor_name(controller: *mut AnyObject) -> String {
    // SAFETY: `vendorName` is an optional NSString; `UTF8String` points into
    // it for the length of this autorelease pool.
    unsafe {
        let name: *mut AnyObject = msg_send![controller, vendorName];
        if name.is_null() {
            return String::from("Game controller");
        }
        let text: *const c_char = msg_send![name, UTF8String];
        if text.is_null() {
            return String::from("Game controller");
        }
        CStr::from_ptr(text).to_string_lossy().into_owned()
    }
}

/// One frame of a slotted pad. A pad whose profile went away reads idle
/// until the next scan releases it.
fn read_pad(controller: &AnyObject) -> HostControllerFrame {
    let profile = extended_gamepad(controller as *const AnyObject as *mut AnyObject);
    if profile.is_null() {
        return HostControllerFrame::new();
    }
    // SAFETY: every selector below is a `GCExtendedGamepad` property
    // available from iOS 13 (the deployment target is higher), returning a
    // GCControllerButtonInput, GCControllerDirectionPad or nil; nil reads as
    // released.
    unsafe {
        let dpad: *mut AnyObject = msg_send![profile, dpad];
        let state = ExtendedGamepadState {
            button_a: pressed(msg_send![profile, buttonA]),
            button_b: pressed(msg_send![profile, buttonB]),
            button_x: pressed(msg_send![profile, buttonX]),
            button_y: pressed(msg_send![profile, buttonY]),
            left_shoulder: pressed(msg_send![profile, leftShoulder]),
            right_shoulder: pressed(msg_send![profile, rightShoulder]),
            left_trigger: pressed(msg_send![profile, leftTrigger]),
            right_trigger: pressed(msg_send![profile, rightTrigger]),
            button_options: pressed(msg_send![profile, buttonOptions]),
            button_menu: pressed(msg_send![profile, buttonMenu]),
            left_thumbstick_button: pressed(msg_send![profile, leftThumbstickButton]),
            right_thumbstick_button: pressed(msg_send![profile, rightThumbstickButton]),
            dpad_up: direction_pressed(dpad, Direction::Up),
            dpad_down: direction_pressed(dpad, Direction::Down),
            dpad_left: direction_pressed(dpad, Direction::Left),
            dpad_right: direction_pressed(dpad, Direction::Right),
            left_thumbstick: stick(msg_send![profile, leftThumbstick]),
            right_thumbstick: stick(msg_send![profile, rightThumbstick]),
        };
        state.frame()
    }
}

/// Whether a `GCControllerButtonInput` is pressed; nil is released.
unsafe fn pressed(button: *mut AnyObject) -> bool {
    if button.is_null() {
        return false;
    }
    let pressed: Bool = msg_send![button, isPressed];
    pressed.as_bool()
}

#[derive(Clone, Copy)]
enum Direction {
    Up,
    Down,
    Left,
    Right,
}

/// Whether one direction of a `GCControllerDirectionPad` is pressed.
unsafe fn direction_pressed(pad: *mut AnyObject, direction: Direction) -> bool {
    if pad.is_null() {
        return false;
    }
    let button: *mut AnyObject = match direction {
        Direction::Up => msg_send![pad, up],
        Direction::Down => msg_send![pad, down],
        Direction::Left => msg_send![pad, left],
        Direction::Right => msg_send![pad, right],
    };
    pressed(button)
}

/// A `GCControllerDirectionPad` read as a stick; nil is centered.
unsafe fn stick(pad: *mut AnyObject) -> StickValue {
    if pad.is_null() {
        return StickValue::default();
    }
    let x: *mut AnyObject = msg_send![pad, xAxis];
    let y: *mut AnyObject = msg_send![pad, yAxis];
    StickValue {
        x: axis_value(x),
        y: axis_value(y),
    }
}

unsafe fn axis_value(axis: *mut AnyObject) -> f32 {
    if axis.is_null() {
        return 0.0;
    }
    msg_send![axis, value]
}
