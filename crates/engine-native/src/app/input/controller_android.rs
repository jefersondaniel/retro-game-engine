//! Android controller and system-key adapter built on winit key events.
//!
//! The Back and Menu keys (navigation bar, remote, or pad) become the portable
//! `SystemButton::Back` and `SystemButton::Menu`; the game decides what they
//! do, for example requesting quit from its title screen.
//!
//! gilrs has no Android backend, and winit's Android backend exposes gamepad
//! buttons only as key events with no device id, and never exposes stick or
//! hat axes. This adapter therefore folds every connected pad into controller
//! slot 0: face buttons, shoulders, Start/Select, and D-pad keys become one
//! `HostControllerFrame`, and portable mapping stays in
//! `engine_core::host::controller`. Per-device slots and analog sticks are
//! backlog work ("Android Controllers").
//!
//! TV remotes (Android TV, Fire TV) send the same D-pad keys plus
//! `KEYCODE_DPAD_CENTER` for their select button, which counts as South (A),
//! the confirm button, as Android TV's input guidelines treat it.

use engine_core::{
    host::controller::{
        HostControllerButton, HostControllerFrame, HostControllerInput, HostControllerSlot,
    },
    PlayerId, SystemButton, ValidatedInputConfig,
};
use winit::event::{ElementState, WindowEvent};
use winit::keyboard::{KeyCode, NativeKeyCode, PhysicalKey};

use super::{player_button_index, system_button_index, PLAYER_BUTTONS, PLAYER_BUTTON_COUNT};

// android.view.KeyEvent key codes that winit reports as unidentified keys.
const KEYCODE_BUTTON_A: u32 = 96;
const KEYCODE_BUTTON_B: u32 = 97;
const KEYCODE_BUTTON_X: u32 = 99;
const KEYCODE_BUTTON_Y: u32 = 100;
const KEYCODE_BUTTON_L1: u32 = 102;
const KEYCODE_BUTTON_R1: u32 = 103;
const KEYCODE_BUTTON_START: u32 = 108;
const KEYCODE_BUTTON_SELECT: u32 = 109;
const KEYCODE_DPAD_CENTER: u32 = 23;
const KEYCODE_BACK: u32 = 4;
const KEYCODE_MENU: u32 = 82;

pub(super) struct NativeControllerInput {
    mapper: HostControllerInput,
    player_count: usize,
    frame: HostControllerFrame,
    connected: bool,
    system_current: [bool; 2],
    system_previous: [bool; 2],
}

impl NativeControllerInput {
    pub(super) fn new(config: &ValidatedInputConfig) -> anyhow::Result<Self> {
        Ok(Self {
            mapper: HostControllerInput::new(config),
            player_count: config.player_count(),
            frame: HostControllerFrame::new(),
            connected: false,
            system_current: [false; 2],
            system_previous: [false; 2],
        })
    }

    pub(super) fn handle_window_event(&mut self, event: &WindowEvent) {
        let WindowEvent::KeyboardInput {
            event,
            is_synthetic: false,
            ..
        } = event
        else {
            return;
        };
        let down = event.state == ElementState::Pressed;
        if let Some(system) = system_button(event.physical_key) {
            self.system_current[system_button_index(system)] = down;
            return;
        }
        let Some(button) = controller_button(event.physical_key) else {
            return;
        };
        // A pad counts as connected from its first button press; winit has no
        // connect events on Android.
        self.connected = true;
        self.frame.set_button(button, down);
    }

    /// OR the Back/Menu key state into the facade's system button arrays.
    pub(super) fn accumulate_system(
        &self,
        previous_down: &mut [bool; 2],
        current_down: &mut [bool; 2],
    ) {
        for index in 0..previous_down.len() {
            previous_down[index] |= self.system_previous[index];
            current_down[index] |= self.system_current[index];
        }
    }

    pub(super) fn accumulate(
        &mut self,
        player_previous_down: &mut [[bool; PLAYER_BUTTON_COUNT]],
        player_current_down: &mut [[bool; PLAYER_BUTTON_COUNT]],
    ) {
        self.mapper.begin_frame();
        if self.connected {
            self.mapper
                .set_slot_frame(HostControllerSlot::from_index(0), self.frame);
        }
        for player_index in 0..self.player_count {
            let player = PlayerId::from_index(player_index);
            for button in PLAYER_BUTTONS {
                let button_index = player_button_index(button);
                player_previous_down[player_index][button_index] |=
                    self.mapper.previous_down(player, button);
                player_current_down[player_index][button_index] |=
                    self.mapper.current_down(player, button);
            }
        }
    }

    pub(super) fn advance_frame(&mut self) {
        self.mapper.advance_frame();
        self.system_previous = self.system_current;
    }

    pub(super) fn invalidate_current(&mut self) {
        self.frame.clear();
        self.system_current = [false; 2];
        self.mapper.invalidate_current();
    }
}

fn system_button(key: PhysicalKey) -> Option<SystemButton> {
    match key {
        PhysicalKey::Unidentified(NativeKeyCode::Android(KEYCODE_BACK)) => Some(SystemButton::Back),
        PhysicalKey::Unidentified(NativeKeyCode::Android(KEYCODE_MENU)) => Some(SystemButton::Menu),
        _ => None,
    }
}

fn controller_button(key: PhysicalKey) -> Option<HostControllerButton> {
    match key {
        PhysicalKey::Code(KeyCode::ArrowUp) => Some(HostControllerButton::DpadUp),
        PhysicalKey::Code(KeyCode::ArrowDown) => Some(HostControllerButton::DpadDown),
        PhysicalKey::Code(KeyCode::ArrowLeft) => Some(HostControllerButton::DpadLeft),
        PhysicalKey::Code(KeyCode::ArrowRight) => Some(HostControllerButton::DpadRight),
        PhysicalKey::Unidentified(NativeKeyCode::Android(code)) => match code {
            KEYCODE_BUTTON_A | KEYCODE_DPAD_CENTER => Some(HostControllerButton::South),
            KEYCODE_BUTTON_B => Some(HostControllerButton::East),
            KEYCODE_BUTTON_X => Some(HostControllerButton::West),
            KEYCODE_BUTTON_Y => Some(HostControllerButton::North),
            KEYCODE_BUTTON_L1 => Some(HostControllerButton::LeftShoulder),
            KEYCODE_BUTTON_R1 => Some(HostControllerButton::RightShoulder),
            KEYCODE_BUTTON_START => Some(HostControllerButton::Start),
            KEYCODE_BUTTON_SELECT => Some(HostControllerButton::Select),
            _ => None,
        },
        _ => None,
    }
}
