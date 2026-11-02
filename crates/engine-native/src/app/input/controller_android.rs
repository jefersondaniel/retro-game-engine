//! Android controller and system-key adapter built on winit key events.
//!
//! The Back and Menu keys (navigation bar, remote, or pad) become the portable
//! `SystemButton::Back` and `SystemButton::Menu`; the game decides what they
//! do, for example requesting quit from its title screen.
//!
//! gilrs has no Android backend, and winit's Android backend exposes gamepad
//! buttons only as key events with no device id, and never exposes stick or
//! hat axes. This adapter therefore folds every connected pad into controller
//! slot 0: face buttons, shoulders, triggers, stick clicks, Start/Select, and
//! D-pad keys become one `HostControllerFrame` handed to
//! `engine_core::host::input`, which owns mapping, edges, and events.
//! Per-device slots and analog sticks are backlog work ("Android
//! Controllers").

use std::time::Duration;

use engine_core::{
    host::{controller::HostControllerFrame, input::HostInput},
    ControllerButton, ControllerSlot, SystemButton,
};
use winit::event::{ElementState, WindowEvent};
use winit::keyboard::{KeyCode, NativeKeyCode, PhysicalKey};

use super::NativeClock;

// android.view.KeyEvent key codes that winit reports as unidentified keys.
/// The main button of a TV remote, which has no other button to accept with.
const KEYCODE_DPAD_CENTER: u32 = 23;
const KEYCODE_BUTTON_A: u32 = 96;
const KEYCODE_BUTTON_B: u32 = 97;
const KEYCODE_BUTTON_X: u32 = 99;
const KEYCODE_BUTTON_Y: u32 = 100;
const KEYCODE_BUTTON_L1: u32 = 102;
const KEYCODE_BUTTON_R1: u32 = 103;
const KEYCODE_BUTTON_L2: u32 = 104;
const KEYCODE_BUTTON_R2: u32 = 105;
const KEYCODE_BUTTON_THUMBL: u32 = 106;
const KEYCODE_BUTTON_THUMBR: u32 = 107;
const KEYCODE_BUTTON_START: u32 = 108;
const KEYCODE_BUTTON_SELECT: u32 = 109;
const KEYCODE_BACK: u32 = 4;
const KEYCODE_MENU: u32 = 82;

pub(super) struct NativeControllerInput {
    frame: HostControllerFrame,
}

impl NativeControllerInput {
    pub(super) fn new() -> anyhow::Result<Self> {
        Ok(Self {
            frame: HostControllerFrame::new(),
        })
    }

    pub(super) fn handle_window_event(
        &mut self,
        event: &WindowEvent,
        host: &mut HostInput,
        time: Duration,
    ) {
        let event = match event {
            WindowEvent::KeyboardInput {
                event,
                is_synthetic: false,
                ..
            } => event,
            // The facade already released everything in the collector.
            WindowEvent::Focused(false) => {
                self.frame.clear();
                return;
            }
            _ => return,
        };
        let down = event.state == ElementState::Pressed;
        if let Some(system) = system_button(event.physical_key) {
            host.system_button(system, down, time);
            return;
        }
        let Some(button) = controller_button(event.physical_key) else {
            return;
        };
        // A pad counts as connected from its first button press; winit has no
        // connect events on Android.
        let slot = ControllerSlot::from_index(0);
        if !host.is_controller_connected(slot) {
            host.connect_controller(slot, "", time);
        }
        self.frame.set_button(button, down);
        host.controller(slot, self.frame, time);
    }

    /// Android pads arrive as window events; nothing to poll.
    pub(super) fn poll(&mut self, _host: &mut HostInput, _clock: &NativeClock) {}
}

fn system_button(key: PhysicalKey) -> Option<SystemButton> {
    match key {
        PhysicalKey::Unidentified(NativeKeyCode::Android(KEYCODE_BACK)) => Some(SystemButton::Back),
        PhysicalKey::Unidentified(NativeKeyCode::Android(KEYCODE_MENU)) => Some(SystemButton::Menu),
        _ => None,
    }
}

fn controller_button(key: PhysicalKey) -> Option<ControllerButton> {
    match key {
        PhysicalKey::Code(KeyCode::ArrowUp) => Some(ControllerButton::DpadUp),
        PhysicalKey::Code(KeyCode::ArrowDown) => Some(ControllerButton::DpadDown),
        PhysicalKey::Code(KeyCode::ArrowLeft) => Some(ControllerButton::DpadLeft),
        PhysicalKey::Code(KeyCode::ArrowRight) => Some(ControllerButton::DpadRight),
        PhysicalKey::Unidentified(NativeKeyCode::Android(code)) => match code {
            KEYCODE_BUTTON_A | KEYCODE_DPAD_CENTER => Some(ControllerButton::South),
            KEYCODE_BUTTON_B => Some(ControllerButton::East),
            KEYCODE_BUTTON_X => Some(ControllerButton::West),
            KEYCODE_BUTTON_Y => Some(ControllerButton::North),
            KEYCODE_BUTTON_L1 => Some(ControllerButton::LeftShoulder),
            KEYCODE_BUTTON_R1 => Some(ControllerButton::RightShoulder),
            KEYCODE_BUTTON_L2 => Some(ControllerButton::LeftTrigger),
            KEYCODE_BUTTON_R2 => Some(ControllerButton::RightTrigger),
            KEYCODE_BUTTON_THUMBL => Some(ControllerButton::LeftStick),
            KEYCODE_BUTTON_THUMBR => Some(ControllerButton::RightStick),
            KEYCODE_BUTTON_START => Some(ControllerButton::Start),
            KEYCODE_BUTTON_SELECT => Some(ControllerButton::Select),
            _ => None,
        },
        _ => None,
    }
}
