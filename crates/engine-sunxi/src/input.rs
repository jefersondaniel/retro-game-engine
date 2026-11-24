//! Gamepads, read from the kernel's event devices.
//!
//! Every `/dev/input/event*` device that reports a gamepad's south button is a
//! controller; each takes the first free controller slot. Devices are looked
//! for again about once a second, so a pad plugged in later is found, and a pad
//! whose device disappears frees its slot. Events are read without blocking,
//! once a frame, and applied to the pad's state, which `HostInput` turns into
//! the game's actions.
//!
//! Buttons are mapped by event code. The face buttons follow the convention
//! of Android-style pads, the kind these sticks ship with: `BTN_X` is the left
//! face button and `BTN_Y` the top one (Linux's own names put X on top). This
//! mapping has not been checked against a pad in hand; set
//! `ENGINE_SUNXI_LOG_INPUT=1` to print every event and see what a pad sends.
//!
//! A stick has no keyboard and no window to close, so the host itself gives a
//! way out: holding Select and Start together on any pad for a second ends the
//! game (`Pads::wants_quit`).
//!
//! There is no keyboard or pointer here, and rumble requests are dropped.

use std::fs::{File, OpenOptions};
use std::io::Read;
use std::os::fd::AsRawFd;
use std::os::unix::fs::OpenOptionsExt;
use std::time::Duration;

use engine_core::host::controller::HostControllerFrame;
use engine_core::host::input::HostInput;
use engine_core::host::rumble::take_requests;
use engine_core::{
    ButtonState, ControllerAxis, ControllerButton, ControllerSlot, InputBindings,
    InputCapabilities, PointerInputSnapshot, Rumble, SampledInputs, SystemButton,
    ValidatedInputConfig, Vec2, MAX_CONTROLLERS,
};
use libc::c_ulong;

const EV_KEY: u16 = 0x01;
const EV_ABS: u16 = 0x03;
const BTN_SOUTH: u16 = 0x130;
const ABS_X: u16 = 0x00;
const ABS_Y: u16 = 0x01;
const ABS_Z: u16 = 0x02;
const ABS_RZ: u16 = 0x05;
const ABS_GAS: u16 = 0x09;
const ABS_BRAKE: u16 = 0x0a;
const ABS_HAT0X: u16 = 0x10;
const ABS_HAT0Y: u16 = 0x11;
const ABS_COUNT: usize = 0x12;

const BUTTONS: [(u16, ControllerButton); 12] = [
    (0x130, ControllerButton::South),
    (0x131, ControllerButton::East),
    (0x133, ControllerButton::West),
    (0x134, ControllerButton::North),
    (0x136, ControllerButton::LeftShoulder),
    (0x137, ControllerButton::RightShoulder),
    (0x138, ControllerButton::LeftTrigger),
    (0x139, ControllerButton::RightTrigger),
    (0x13a, ControllerButton::Select),
    (0x13b, ControllerButton::Start),
    (0x13d, ControllerButton::LeftStick),
    (0x13e, ControllerButton::RightStick),
];
/// `BTN_MODE`, the pad's home button.
const BTN_MODE: u16 = 0x13c;

/// Event devices looked at, `event0` upwards.
const DEVICES: u32 = 16;
/// Frames between looks for new pads: about a second.
const SCAN_EVERY: u64 = 60;
/// Frames Select and Start are held together to end the game.
const QUIT_HOLD: u32 = 60;

/// `_IOC(_IOC_READ, 'E', number, size)`.
const fn eviocg(number: c_ulong, size: usize) -> c_ulong {
    (2 << 30) | ((size as c_ulong) << 16) | ((b'E' as c_ulong) << 8) | number
}

/// `struct input_absinfo`: what an axis reports and between which values.
#[repr(C)]
#[derive(Default, Clone, Copy)]
struct AxisInfo {
    value: i32,
    minimum: i32,
    maximum: i32,
    fuzz: i32,
    flat: i32,
    resolution: i32,
}

struct Pad {
    device: u32,
    file: File,
    axes: [AxisInfo; ABS_COUNT],
    state: HostControllerFrame,
    home: bool,
}

impl Pad {
    /// Open `/dev/input/event<device>` if it is a gamepad.
    fn open(device: u32) -> Option<(Self, String)> {
        let file = OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NONBLOCK)
            .open(format!("/dev/input/event{device}"))
            .ok()?;
        let fd = file.as_raw_fd();
        let mut keys = [0u8; 96];
        // SAFETY: EVIOCGBIT(EV_KEY) writes at most `keys.len()` bytes.
        let read = unsafe {
            libc::ioctl(
                fd,
                eviocg(0x20 + EV_KEY as c_ulong, keys.len()) as _,
                keys.as_mut_ptr(),
            )
        };
        let has_south = keys[BTN_SOUTH as usize / 8] & (1 << (BTN_SOUTH % 8)) != 0;
        if read < 0 || !has_south {
            return None;
        }
        let mut name = [0u8; 64];
        // SAFETY: EVIOCGNAME writes at most `name.len()` bytes.
        unsafe { libc::ioctl(fd, eviocg(0x06, name.len()) as _, name.as_mut_ptr()) };
        let name = name.split(|&byte| byte == 0).next().unwrap_or_default();
        let name = String::from_utf8_lossy(name).into_owned();

        let mut axes = [AxisInfo::default(); ABS_COUNT];
        for (axis, info) in axes.iter_mut().enumerate() {
            // SAFETY: EVIOCGABS writes one `input_absinfo`. An axis the pad
            // lacks fails and leaves the zeroed record.
            unsafe {
                libc::ioctl(
                    fd,
                    eviocg(0x40 + axis as c_ulong, size_of::<AxisInfo>()) as _,
                    info as *mut AxisInfo,
                )
            };
        }
        let mut pad = Self {
            device,
            file,
            axes,
            state: HostControllerFrame::new(),
            home: false,
        };
        // Sticks rest where they are now, not at zero.
        for axis in [ABS_X, ABS_Y, ABS_Z, ABS_RZ, ABS_HAT0X, ABS_HAT0Y] {
            pad.axis(axis, pad.axes[axis as usize].value);
        }
        Some((pad, name))
    }

    /// Apply the events that arrived since the last frame. `false` when the
    /// device is gone.
    fn read(&mut self, log: bool) -> bool {
        let mut events = [0u8; size_of::<libc::input_event>() * 32];
        loop {
            match self.file.read(&mut events) {
                Ok(0) => return false,
                Ok(bytes) => {
                    for event in events[..bytes].chunks_exact(size_of::<libc::input_event>()) {
                        // SAFETY: the kernel wrote whole `input_event`s, which
                        // are plain integers; the read copes with any alignment.
                        let event: libc::input_event =
                            unsafe { std::ptr::read_unaligned(event.as_ptr().cast()) };
                        if log && matches!(event.type_, EV_KEY | EV_ABS) {
                            eprintln!(
                                "input: event{} type {:#x} code {:#x} value {}",
                                self.device, event.type_, event.code, event.value
                            );
                        }
                        match event.type_ {
                            EV_KEY => self.key(event.code, event.value != 0),
                            EV_ABS => self.axis(event.code, event.value),
                            _ => {}
                        }
                    }
                }
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => return true,
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
                Err(_) => return false,
            }
        }
    }

    fn key(&mut self, code: u16, down: bool) {
        if code == BTN_MODE {
            self.home = down;
        } else if let Some((_, button)) = BUTTONS.iter().find(|(key, _)| *key == code) {
            self.state.set_button(*button, down);
        }
    }

    fn axis(&mut self, code: u16, value: i32) {
        let Some(info) = self.axes.get(code as usize) else {
            return;
        };
        // -1 to 1 across the axis's range; an axis with no range reads 0.
        let range = (info.maximum - info.minimum) as f32;
        let unit = if range > 0.0 {
            ((value - info.minimum) as f32 / range * 2.0 - 1.0).clamp(-1.0, 1.0)
        } else {
            0.0
        };
        match code {
            ABS_X => self.state.set_normalized_axis(ControllerAxis::LeftX, unit),
            ABS_Y => self.state.set_normalized_axis(ControllerAxis::LeftY, unit),
            ABS_Z => self.state.set_normalized_axis(ControllerAxis::RightX, unit),
            ABS_RZ => self.state.set_normalized_axis(ControllerAxis::RightY, unit),
            ABS_HAT0X => {
                self.state.set_button(ControllerButton::DpadLeft, value < 0);
                self.state
                    .set_button(ControllerButton::DpadRight, value > 0);
            }
            ABS_HAT0Y => {
                self.state.set_button(ControllerButton::DpadUp, value < 0);
                self.state.set_button(ControllerButton::DpadDown, value > 0);
            }
            // Analogue triggers on pads that have no trigger buttons.
            ABS_BRAKE => self
                .state
                .set_button(ControllerButton::LeftTrigger, unit > 0.0),
            ABS_GAS => self
                .state
                .set_button(ControllerButton::RightTrigger, unit > 0.0),
            _ => {}
        }
    }
}

/// Every connected gamepad, and the engine's view of them.
pub(crate) struct Pads {
    host: HostInput,
    /// One entry a controller slot the game asked for.
    slots: Vec<Option<Pad>>,
    frames: u64,
    /// Frames in a row some pad has held Select and Start.
    quit_held: u32,
    log: bool,
}

impl Pads {
    pub(crate) fn new(config: &ValidatedInputConfig) -> Self {
        let mut host = HostInput::new(config);
        host.set_capabilities(InputCapabilities::new_for_host().without_keyboard());
        let slots = config.player_count().min(MAX_CONTROLLERS);
        Self {
            host,
            slots: (0..slots).map(|_| None).collect(),
            frames: 0,
            quit_held: 0,
            log: std::env::var_os("ENGINE_SUNXI_LOG_INPUT").is_some(),
        }
    }

    /// Read every pad and write this frame's input into `out`.
    pub(crate) fn sample(
        &mut self,
        time: Duration,
        bindings: &InputBindings,
        out: &mut SampledInputs,
    ) {
        if self.frames.is_multiple_of(SCAN_EVERY) {
            self.scan(time);
        }
        self.frames += 1;

        let (mut home, mut quit) = (false, false);
        for (index, entry) in self.slots.iter_mut().enumerate() {
            let slot = ControllerSlot::from_index(index);
            let Some(pad) = entry else {
                continue;
            };
            if pad.read(self.log) {
                home |= pad.home;
                quit |= pad.state.button(ControllerButton::Select)
                    && pad.state.button(ControllerButton::Start);
                self.host.controller(slot, pad.state, time);
            } else {
                eprintln!("input: the pad on event{} is gone", pad.device);
                self.host.disconnect_controller(slot, time);
                *entry = None;
            }
        }
        self.quit_held = if quit { self.quit_held + 1 } else { 0 };
        self.host.system_button(SystemButton::Menu, home, time);
        let no_pointer = PointerInputSnapshot::from_state_for_host(
            false,
            None,
            Vec2::ZERO,
            ButtonState::from_down_transition(false, false),
        );
        self.host.sample_into(time, no_pointer, bindings, out);
    }

    /// Whether a player has held Select and Start long enough to end the game.
    pub(crate) fn wants_quit(&self) -> bool {
        self.quit_held >= QUIT_HOLD
    }

    /// Open gamepads that are not open yet, into free slots.
    fn scan(&mut self, time: Duration) {
        for device in 0..DEVICES {
            let open = |pad: &Option<Pad>| pad.as_ref().is_some_and(|pad| pad.device == device);
            if self.slots.iter().any(open) {
                continue;
            }
            let Some(free) = self.slots.iter().position(Option::is_none) else {
                return;
            };
            if let Some((pad, name)) = Pad::open(device) {
                eprintln!("input: {name} (event{device}) is controller {}", free + 1);
                self.host
                    .connect_controller(ControllerSlot::from_index(free), &name, time);
                self.slots[free] = Some(pad);
            }
        }
    }

    /// No motors are driven: take the frame's requests so they do not pile up.
    pub(crate) fn drop_rumble(&mut self, rumble: &mut Rumble) {
        take_requests(rumble).for_each(drop);
    }
}
