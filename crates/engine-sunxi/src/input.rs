//! Gamepads, read from the kernel's event devices.
//!
//! Standard gamepads and the SJGAM M21/M22 built-in controls are recognized
//! through their evdev capabilities. Each takes the first free controller
//! slot. Devices are looked for when the kernel says one came or went (the display's
//! uevent socket hears it), and every ten seconds in case that was missed; a
//! pad whose device disappears frees its slot.
//!
//! Events are read without blocking, once a frame, but not flattened into one
//! state: each report the pad made (the kernel ends one with `SYN_REPORT`)
//! reaches `HostInput` on its own, with the kernel's time for it. A button
//! pressed and released between two frames is a press and a release to the
//! game, in order, as on the other hosts (ADR 0036). When the kernel's queue
//! overflows it says so (`SYN_DROPPED`); what was lost may include a release,
//! so the pad's whole state is read again. The same reading at open means a
//! button already held is held.
//!
//! Buttons are mapped by event code, without a database of pads, so by what
//! the pad says it has:
//! - A pad with `ABS_RX`/`ABS_RY` has its right stick there and analogue
//!   triggers on `ABS_Z`/`ABS_RZ` (the Xbox layout). One without has its
//!   right stick on `ABS_Z`/`ABS_RZ` (the layout of the pads these sticks
//!   ship with) and may have triggers on `ABS_BRAKE`/`ABS_GAS`.
//! - The d-pad is the hat, or the `BTN_DPAD_*` keys, whichever the pad sends.
//! - Code 0x133 is the left face button and 0x134 the top one, as Xbox pads
//!   and the shipped pads send them, although the kernel names them the other
//!   way round. Sony and Nintendo pads follow the kernel's names and are
//!   told apart by vendor.
//!
//! Set `ENGINE_SUNXI_LOG_INPUT=1` to print every event and see what a pad
//! sends.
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
    log, ButtonState, ControllerAxis, ControllerButton, ControllerSlot, InputBindings,
    InputCapabilities, PointerInputSnapshot, Rumble, SampledInputs, SystemButton,
    ValidatedInputConfig, Vec2, MAX_CONTROLLERS,
};
use libc::c_ulong;

const EV_SYN: u16 = 0x00;
const EV_KEY: u16 = 0x01;
const EV_ABS: u16 = 0x03;
const SYN_REPORT: u16 = 0;
const SYN_DROPPED: u16 = 3;
const BTN_SOUTH: u16 = 0x130;
const ABS_X: u16 = 0x00;
const ABS_Y: u16 = 0x01;
const ABS_Z: u16 = 0x02;
const ABS_RX: u16 = 0x03;
const ABS_RY: u16 = 0x04;
const ABS_RZ: u16 = 0x05;
const ABS_GAS: u16 = 0x09;
const ABS_BRAKE: u16 = 0x0a;
const ABS_HAT0X: u16 = 0x10;
const ABS_HAT0Y: u16 = 0x11;
const ABS_COUNT: usize = 0x12;
/// Bytes of the key bitmap read: enough for every code below.
const KEY_BYTES: usize = 96;

const BUTTONS: [(u16, ControllerButton); 14] = [
    (0x130, ControllerButton::South),
    (0x131, ControllerButton::East),
    (0x136, ControllerButton::LeftShoulder),
    (0x137, ControllerButton::RightShoulder),
    (0x138, ControllerButton::LeftTrigger),
    (0x139, ControllerButton::RightTrigger),
    (0x13a, ControllerButton::Select),
    (0x13b, ControllerButton::Start),
    (0x13d, ControllerButton::LeftStick),
    (0x13e, ControllerButton::RightStick),
    // `BTN_DPAD_UP` and the three after it.
    (0x220, ControllerButton::DpadUp),
    (0x221, ControllerButton::DpadDown),
    (0x222, ControllerButton::DpadLeft),
    (0x223, ControllerButton::DpadRight),
];
// SJGAM M21/M22 use BTN_JOYSTICK codes for the face, shoulder and
// menu buttons, and KEY_* arrow codes for the D-pad. See MyMinUI's
// workspace/m21/platform/platform.c, which also handles ABS_X and ABS_Y.
const SJGAM_BUTTONS: [(u16, ControllerButton); 14] = [
    (288, ControllerButton::West),
    (289, ControllerButton::South),
    (290, ControllerButton::East),
    (291, ControllerButton::North),
    (292, ControllerButton::LeftShoulder),
    (293, ControllerButton::RightShoulder),
    (294, ControllerButton::LeftTrigger),
    (295, ControllerButton::RightTrigger),
    (296, ControllerButton::Select),
    (297, ControllerButton::Start),
    (103, ControllerButton::DpadUp),
    (108, ControllerButton::DpadDown),
    (105, ControllerButton::DpadLeft),
    (106, ControllerButton::DpadRight),
];
/// The two face buttons whose codes pads disagree on; see the module comment.
const FACE_133: u16 = 0x133;
const FACE_134: u16 = 0x134;
/// `BTN_MODE`, the pad's home button.
const BTN_MODE: u16 = 0x13c;
/// Vendors whose pads send 0x133 for the top face button.
const KERNEL_NAMED_VENDORS: [u16; 2] = [0x054c, 0x057e];

/// Event devices looked at, `event0` upwards.
const DEVICES: u32 = 16;
/// Frames between looks for new pads when no kernel event asked for one.
const SCAN_EVERY: u64 = 600;
/// Frames Select and Start are held together to end the game.
const QUIT_HOLD: u32 = 60;
/// Reads of 32 events taken from one pad in one frame; the rest wait.
const READS_A_FRAME: usize = 16;
/// How far an analogue trigger travels, of -1 to 1, before it is pressed.
const TRIGGER_PRESSED: f32 = -0.4;

/// `_IOC(_IOC_READ, 'E', number, size)`.
const fn eviocg(number: c_ulong, size: usize) -> c_ulong {
    (2 << 30) | ((size as c_ulong) << 16) | ((b'E' as c_ulong) << 8) | number
}
/// `EVIOCSCLOCKID`: which clock stamps the events.
const EVIOCSCLOCKID: c_ulong =
    (1 << 30) | ((size_of::<libc::c_int>() as c_ulong) << 16) | ((b'E' as c_ulong) << 8) | 0xa0;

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

impl AxisInfo {
    /// `value` as -1 to 1 across the axis's range; an axis with no range
    /// reads 0. In 64 bits: an axis may span all of `i32`.
    fn unit(&self, value: i32) -> f32 {
        let range = self.maximum as i64 - self.minimum as i64;
        if range <= 0 {
            return 0.0;
        }
        let along = (value as i64 - self.minimum as i64) as f32 / range as f32;
        (along * 2.0 - 1.0).clamp(-1.0, 1.0)
    }
}

/// What a pad's codes mean, from what it says it has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Layout {
    /// The right stick is on `ABS_RX`/`ABS_RY` and `ABS_Z`/`ABS_RZ` are
    /// triggers; otherwise the stick is on `ABS_Z`/`ABS_RZ`.
    right_stick_on_rx: bool,
    /// Code 0x133 is the top face button and 0x134 the left one.
    kernel_named_faces: bool,
    sjgam: bool,
}

impl Layout {
    fn of(has_axis: impl Fn(u16) -> bool, vendor: u16) -> Self {
        Self {
            right_stick_on_rx: has_axis(ABS_RX) && has_axis(ABS_RY),
            kernel_named_faces: KERNEL_NAMED_VENDORS.contains(&vendor),
            sjgam: false,
        }
    }

    fn detect(keys: &[u8], has_axis: impl Fn(u16) -> bool, vendor: u16) -> Option<Self> {
        let mut layout = Self::of(&has_axis, vendor);
        if bit(keys, BTN_SOUTH) {
            return Some(layout);
        }
        // On the M22 Pro the built-in gpio-keys device has all fourteen
        // keys. Both Twin USB JoysticK interfaces also advertise the
        // joystick buttons and ABS_X/Y, but lack the four arrow keys.
        if SJGAM_BUTTONS.iter().all(|&(code, _)| bit(keys, code)) {
            layout.sjgam = true;
            return Some(layout);
        }
        None
    }

    fn buttons(&self) -> &[(u16, ControllerButton)] {
        if self.sjgam {
            &SJGAM_BUTTONS
        } else {
            &BUTTONS
        }
    }

    fn button(&self, code: u16) -> Option<ControllerButton> {
        if !self.sjgam {
            match code {
                FACE_133 if self.kernel_named_faces => return Some(ControllerButton::North),
                FACE_133 => return Some(ControllerButton::West),
                FACE_134 if self.kernel_named_faces => return Some(ControllerButton::West),
                FACE_134 => return Some(ControllerButton::North),
                _ => {}
            }
        }
        self.buttons()
            .iter()
            .find(|(key, _)| *key == code)
            .map(|(_, button)| *button)
    }
}

/// The state of one pad, apart from the device it is read from.
struct PadState {
    /// The range of each axis the pad has; one it lacks has none, and what
    /// arrives for it is ignored.
    axes: [AxisInfo; ABS_COUNT],
    layout: Layout,
    /// The report being put together from events: it is the pad's state
    /// only at a `SYN_REPORT`.
    frame: HostControllerFrame,
    home: bool,
    /// A direction is held by the keys or by the direction axes (hat or
    /// SJGAM stick), in up, down, left, right order.
    dpad_keys: [bool; 4],
    dpad_axes: [bool; 4],
}

const DPAD: [ControllerButton; 4] = [
    ControllerButton::DpadUp,
    ControllerButton::DpadDown,
    ControllerButton::DpadLeft,
    ControllerButton::DpadRight,
];

impl PadState {
    fn new(layout: Layout) -> Self {
        Self {
            axes: [AxisInfo::default(); ABS_COUNT],
            layout,
            frame: HostControllerFrame::new(),
            home: false,
            dpad_keys: [false; 4],
            dpad_axes: [false; 4],
        }
    }

    fn key(&mut self, code: u16, down: bool) {
        if code == BTN_MODE {
            self.home = down;
        } else if let Some(button) = self.layout.button(code) {
            match DPAD.iter().position(|direction| *direction == button) {
                Some(direction) => {
                    self.dpad_keys[direction] = down;
                    self.set_dpad();
                }
                None => self.frame.set_button(button, down),
            }
        }
    }

    fn set_dpad(&mut self) {
        for (index, direction) in DPAD.into_iter().enumerate() {
            let held = self.dpad_keys[index] || self.dpad_axes[index];
            self.frame.set_button(direction, held);
        }
    }

    fn axis(&mut self, code: u16, value: i32) {
        if self.layout.sjgam {
            // MyMinUI's PLAT_pollInput treats the stick as digital events:
            // 0 and 255 press opposite directions, and 128 releases them.
            let direction = match code {
                ABS_X => 2,
                ABS_Y => 0,
                _ => return,
            };
            self.dpad_axes[direction] = value == 0;
            self.dpad_axes[direction + 1] = value == 255;
            self.set_dpad();
            return;
        }
        let Some(info) = self.axes.get(code as usize) else {
            return;
        };
        if info.maximum <= info.minimum {
            // An axis the pad does not have. Its value would read as the
            // middle of a range, which for a trigger is pressed.
            return;
        }
        let unit = info.unit(value);
        let trigger = unit > TRIGGER_PRESSED;
        let frame = &mut self.frame;
        match code {
            ABS_X => frame.set_normalized_axis(ControllerAxis::LeftX, unit),
            ABS_Y => frame.set_normalized_axis(ControllerAxis::LeftY, unit),
            ABS_RX if self.layout.right_stick_on_rx => {
                frame.set_normalized_axis(ControllerAxis::RightX, unit)
            }
            ABS_RY if self.layout.right_stick_on_rx => {
                frame.set_normalized_axis(ControllerAxis::RightY, unit)
            }
            ABS_Z if self.layout.right_stick_on_rx => {
                frame.set_button(ControllerButton::LeftTrigger, trigger)
            }
            ABS_RZ if self.layout.right_stick_on_rx => {
                frame.set_button(ControllerButton::RightTrigger, trigger)
            }
            ABS_Z => frame.set_normalized_axis(ControllerAxis::RightX, unit),
            ABS_RZ => frame.set_normalized_axis(ControllerAxis::RightY, unit),
            ABS_HAT0X => {
                (self.dpad_axes[2], self.dpad_axes[3]) = (value < 0, value > 0);
                self.set_dpad();
            }
            ABS_HAT0Y => {
                (self.dpad_axes[0], self.dpad_axes[1]) = (value < 0, value > 0);
                self.set_dpad();
            }
            // Analogue triggers on pads that have no trigger buttons.
            ABS_BRAKE => frame.set_button(ControllerButton::LeftTrigger, trigger),
            ABS_GAS => frame.set_button(ControllerButton::RightTrigger, trigger),
            _ => {}
        }
    }
}

struct Pad {
    device: u32,
    file: File,
    state: PadState,
    /// The `EV_ABS` bits: the axes the pad has.
    has_axes: [u8; 8],
    /// The buttons and sticks, and the home button, as of the pad's last
    /// whole report. This, and never `state`, is what the engine is told.
    committed: (HostControllerFrame, bool),
    /// Events carry the monotonic clock's time. When the kernel would not
    /// switch clocks they carry the wall clock's, and the time of reading is
    /// used instead.
    monotonic: bool,
    /// The kernel dropped events: skip to the end of the report, then read
    /// the pad's state afresh.
    dropped: bool,
}

/// What reading a pad found.
enum Presence {
    /// Still there.
    Connected,
    Gone,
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
        let mut keys = [0u8; KEY_BYTES];
        // SAFETY: EVIOCGBIT(EV_KEY) writes at most `keys.len()` bytes.
        let read = unsafe {
            libc::ioctl(
                fd,
                eviocg(0x20 + EV_KEY as c_ulong, keys.len()) as _,
                keys.as_mut_ptr(),
            )
        };
        if read < 0 {
            return None;
        }
        let mut name = [0u8; 64];
        // SAFETY: EVIOCGNAME writes at most `name.len()` bytes.
        unsafe { libc::ioctl(fd, eviocg(0x06, name.len()) as _, name.as_mut_ptr()) };
        let name = name.split(|&byte| byte == 0).next().unwrap_or_default();
        let name = String::from_utf8_lossy(name).into_owned();
        // `struct input_id`: bus, vendor, product, version.
        let mut id = [0u16; 4];
        // SAFETY: EVIOCGID writes one `input_id`.
        unsafe { libc::ioctl(fd, eviocg(0x02, size_of_val(&id)) as _, id.as_mut_ptr()) };
        let mut has_axes = [0u8; 8];
        // SAFETY: EVIOCGBIT(EV_ABS) writes at most `has_axes.len()` bytes.
        unsafe {
            libc::ioctl(
                fd,
                eviocg(0x20 + EV_ABS as c_ulong, has_axes.len()) as _,
                has_axes.as_mut_ptr(),
            )
        };
        let layout = Layout::detect(&keys, |axis| bit(&has_axes, axis), id[1])?;
        let clock: libc::c_int = libc::CLOCK_MONOTONIC;
        // SAFETY: EVIOCSCLOCKID reads one int.
        let monotonic = unsafe { libc::ioctl(fd, EVIOCSCLOCKID as _, &clock) } >= 0;

        let mut pad = Self {
            device,
            file,
            state: PadState::new(layout),
            has_axes,
            committed: (HostControllerFrame::new(), false),
            monotonic,
            dropped: false,
        };
        pad.read_state();
        pad.committed = (pad.state.frame, pad.state.home);
        Some((pad, name))
    }

    /// Ask the kernel where every button and axis is now: sticks rest where
    /// they are, not at zero, and a button held before the pad was opened, or
    /// released in events that were dropped, reads as it is.
    fn read_state(&mut self) {
        let fd = self.file.as_raw_fd();
        let mut keys = [0u8; KEY_BYTES];
        // SAFETY: EVIOCGKEY writes at most `keys.len()` bytes.
        if unsafe { libc::ioctl(fd, eviocg(0x18, keys.len()) as _, keys.as_mut_ptr()) } >= 0 {
            let layout = self.state.layout;
            let codes = layout.buttons().iter().map(|(code, _)| *code);
            for code in codes.chain([FACE_133, FACE_134, BTN_MODE]) {
                self.state.key(code, bit(&keys, code));
            }
        }
        if self.state.layout.sjgam {
            // At open an uninitialized EVIOCGABS snapshot of zero would
            // hold Up and Left indefinitely. Only live events drive these
            // axes. Also discard stale directions after a dropped report.
            self.state.dpad_axes.fill(false);
            self.state.set_dpad();
            return;
        }
        for axis in 0..ABS_COUNT {
            // Only the axes the pad says it has: the kernel answers for the
            // others too, with a zeroed record.
            let mut info = AxisInfo::default();
            let has = bit(&self.has_axes, axis as u16);
            // SAFETY: EVIOCGABS writes one `input_absinfo`.
            let read = has
                && unsafe {
                    libc::ioctl(
                        fd,
                        eviocg(0x40 + axis as c_ulong, size_of::<AxisInfo>()) as _,
                        &mut info as *mut AxisInfo,
                    )
                } >= 0;
            self.state.axes[axis] = if read { info } else { AxisInfo::default() };
            self.state.axis(axis as u16, info.value);
        }
    }

    /// Apply the events that arrived since the last frame, calling `report`
    /// with the pad's buttons and sticks and its home button after each
    /// report it made, and the monotonic time of it (`None` when the events
    /// do not carry one).
    fn read(
        &mut self,
        log_events: bool,
        mut report: impl FnMut(HostControllerFrame, bool, Option<Duration>),
    ) -> Presence {
        let mut events = [0u8; size_of::<libc::input_event>() * 32];
        for _ in 0..READS_A_FRAME {
            let bytes = match self.file.read(&mut events) {
                Ok(0) => return Presence::Gone,
                Ok(bytes) => bytes,
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => break,
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(_) => return Presence::Gone,
            };
            for event in events[..bytes].chunks_exact(size_of::<libc::input_event>()) {
                // SAFETY: the kernel wrote whole `input_event`s, which are
                // plain integers; the read copes with any alignment.
                let event: libc::input_event =
                    unsafe { std::ptr::read_unaligned(event.as_ptr().cast()) };
                if log_events && matches!(event.type_, EV_KEY | EV_ABS) {
                    eprintln!(
                        "input: event{} type {:#x} code {:#x} value {}",
                        self.device, event.type_, event.code, event.value
                    );
                }
                match (event.type_, event.code) {
                    (EV_SYN, SYN_DROPPED) => self.dropped = true,
                    (EV_SYN, SYN_REPORT) => {
                        if std::mem::take(&mut self.dropped) {
                            self.read_state();
                        }
                        let time = self.monotonic.then(|| {
                            Duration::new(
                                event.time.tv_sec as u64,
                                event.time.tv_usec as u32 * 1000,
                            )
                        });
                        self.committed = (self.state.frame, self.state.home);
                        report(self.committed.0, self.committed.1, time);
                    }
                    // What follows a drop is part of a report with a hole in it.
                    _ if self.dropped => {}
                    (EV_KEY, code) => self.state.key(code, event.value != 0),
                    (EV_ABS, code) => self.state.axis(code, event.value),
                    _ => {}
                }
            }
        }
        Presence::Connected
    }
}

fn bit(bits: &[u8], index: u16) -> bool {
    bits.get(index as usize / 8)
        .is_some_and(|byte| byte & (1 << (index % 8)) != 0)
}

/// Every connected gamepad, and the engine's view of them.
pub(crate) struct Pads {
    host: HostInput,
    /// One entry a controller slot the game asked for.
    slots: Vec<Option<Pad>>,
    /// Whether each slot's pad holds its home button.
    homes: Vec<bool>,
    /// This frame's home button reports: the kernel's time for it, the
    /// time the engine is told, which slot, held or not. Kept between
    /// frames for its storage.
    home_changes: Vec<(Duration, Duration, usize, bool)>,
    /// The monotonic clock's time at the host clock's zero.
    origin: Duration,
    /// The host clock at the last sample: no event is reported before it.
    last_sample: Duration,
    frames: u64,
    /// Frames in a row some pad has held Select and Start.
    quit_held: u32,
    log: bool,
}

impl Pads {
    /// `origin` is the monotonic clock's time when the host clock read zero.
    pub(crate) fn new(config: &ValidatedInputConfig, origin: Duration) -> Self {
        let mut host = HostInput::new(config);
        host.set_capabilities(Self::capabilities());
        let slots = config.player_count().min(MAX_CONTROLLERS);
        Self {
            host,
            slots: (0..slots).map(|_| None).collect(),
            homes: vec![false; slots],
            home_changes: Vec::new(),
            origin,
            last_sample: Duration::ZERO,
            frames: 0,
            quit_held: 0,
            log: std::env::var_os("ENGINE_SUNXI_LOG_INPUT").is_some(),
        }
    }

    /// What this host has: gamepads, and no keyboard.
    pub(crate) fn capabilities() -> InputCapabilities {
        InputCapabilities::new_for_host().without_keyboard()
    }

    pub(crate) fn has_sjgam_controls(&self) -> bool {
        self.slots
            .iter()
            .flatten()
            .any(|pad| pad.state.layout.sjgam)
    }

    /// Read every pad and write this frame's input into `out`. `time` is the
    /// host clock now; `devices_changed` says the kernel reported an input
    /// device coming or going.
    pub(crate) fn sample(
        &mut self,
        time: Duration,
        devices_changed: bool,
        bindings: &InputBindings,
        out: &mut SampledInputs,
    ) {
        if devices_changed || self.frames.is_multiple_of(SCAN_EVERY) {
            self.scan(time);
        }
        self.frames += 1;

        let mut quit = false;
        let (origin, earliest, log) = (self.origin, self.last_sample, self.log);
        let Self {
            host,
            slots,
            homes,
            home_changes,
            ..
        } = self;
        for (index, entry) in slots.iter_mut().enumerate() {
            let slot = ControllerSlot::from_index(index);
            let Some(pad) = entry else {
                continue;
            };
            let read = pad.read(log, |frame, home, kernel| {
                // On the host clock, and inside this frame whatever the
                // event's own time says.
                let at = kernel
                    .map(|at| at.saturating_sub(origin).clamp(earliest, time))
                    .unwrap_or(time);
                host.controller(slot, frame, at);
                // Kept for after every pad is read: the menu button is all
                // their home buttons together, in the order they happened,
                // which is the kernel's time and not the clamped one (two
                // reports late for the frame clamp to one moment).
                let order = kernel.unwrap_or(Duration::MAX);
                home_changes.push((order, at, index, home));
            });
            match read {
                Presence::Connected => {
                    // What the pad last reported whole, never a report that
                    // the read stopped part of the way through. This is
                    // also what tells the engine the state a pad was
                    // opened in.
                    let (frame, home) = pad.committed;
                    quit |= frame.button(ControllerButton::Select)
                        && frame.button(ControllerButton::Start);
                    host.controller(slot, frame, time);
                    home_changes.push((Duration::MAX, time, index, home));
                }
                Presence::Gone => {
                    log::info!("input: the pad on event{} is gone", pad.device);
                    host.disconnect_controller(slot, time);
                    home_changes.push((Duration::MAX, time, index, false));
                    *entry = None;
                }
            }
        }
        // The menu button is held while any pad holds its home button. Each
        // pad's reports were read in turn, so they are put in the order
        // they happened before being added up: one pad letting go as
        // another presses is a release and a press, and a tap that begins
        // and ends between two frames is still a press.
        home_changes.sort_by_key(|(order, ..)| *order);
        for (_, at, index, home) in home_changes.drain(..) {
            homes[index] = home;
            host.system_button(SystemButton::Menu, homes.contains(&true), at);
        }
        self.last_sample = time;
        self.quit_held = if quit { self.quit_held + 1 } else { 0 };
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
                log::info!(
                    "input: {name} (event{device}) is controller {}, {:?}",
                    free + 1,
                    pad.state.layout
                );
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

#[cfg(test)]
mod tests {
    use super::*;

    fn state(layout: Layout) -> PadState {
        let mut axes = [AxisInfo::default(); ABS_COUNT];
        for axis in [
            ABS_X, ABS_Y, ABS_Z, ABS_RX, ABS_RY, ABS_RZ, ABS_GAS, ABS_BRAKE,
        ] {
            axes[axis as usize].maximum = 255;
        }
        for hat in [ABS_HAT0X, ABS_HAT0Y] {
            (axes[hat as usize].minimum, axes[hat as usize].maximum) = (-1, 1);
        }
        PadState {
            axes,
            ..PadState::new(layout)
        }
    }

    #[test]
    fn twin_usb_receivers_are_not_the_builtin_sjgam_controls() {
        let mut keys = [0u8; KEY_BYTES];
        for code in 288..=299 {
            keys[code / 8] |= 1 << (code % 8);
        }
        let has_axis =
            |axis| matches!(axis, ABS_X | ABS_Y | ABS_Z | ABS_RZ | ABS_HAT0X | ABS_HAT0Y);
        assert!(Layout::detect(&keys, has_axis, 0x0810).is_none());
    }

    #[test]
    fn sjgam_controls_use_arrow_keys_joystick_buttons_and_direction_axes() {
        let mut keys = [0u8; KEY_BYTES];
        for code in [103, 105, 106, 108] {
            keys[code / 8] |= 1 << (code % 8);
        }
        assert!(Layout::detect(&keys, |_| false, 0).is_none());
        for code in 288..=297 {
            keys[code / 8] |= 1 << (code % 8);
        }
        let layout = Layout::detect(&keys, |_| false, 0).unwrap();
        assert!(layout.sjgam);
        // SJGAM digital directions work without an EVIOCGABS range.
        let mut pad = PadState::new(layout);
        for direction in DPAD {
            assert!(!pad.frame.button(direction));
        }
        for (code, button) in [
            (289, ControllerButton::South),
            (290, ControllerButton::East),
            (297, ControllerButton::Start),
            (296, ControllerButton::Select),
            (103, ControllerButton::DpadUp),
        ] {
            pad.key(code, true);
            assert!(pad.frame.button(button));
            pad.key(code, false);
            assert!(!pad.frame.button(button));
        }
        pad.axis(ABS_X, 0);
        assert!(pad.frame.button(ControllerButton::DpadLeft));
        pad.axis(ABS_X, 255);
        assert!(!pad.frame.button(ControllerButton::DpadLeft));
        assert!(pad.frame.button(ControllerButton::DpadRight));
        pad.axis(ABS_X, 128);
        assert!(!pad.frame.button(ControllerButton::DpadRight));
        pad.axis(ABS_Y, 0);
        assert!(pad.frame.button(ControllerButton::DpadUp));
        pad.axis(ABS_Y, 128);
        assert!(!pad.frame.button(ControllerButton::DpadUp));
        pad.key(108, true);
        pad.axis(ABS_Y, 128);
        assert!(pad.frame.button(ControllerButton::DpadDown));
        pad.key(108, false);
        assert!(!pad.frame.button(ControllerButton::DpadDown));
    }

    /// A pad opened with a direction held on its keys, or a trigger at
    /// rest, reads as it is: the axes it does not have say nothing.
    #[test]
    fn an_axis_a_pad_lacks_presses_and_releases_nothing() {
        let mut pad = PadState::new(Layout::of(|_| false, 0));
        pad.key(0x222, true);
        // What reading the state of a pad with no axes used to apply.
        for axis in 0..ABS_COUNT as u16 {
            pad.axis(axis, 0);
        }
        assert!(pad.frame.button(ControllerButton::DpadLeft));
        assert!(!pad.frame.button(ControllerButton::LeftTrigger));
        assert!(!pad.frame.button(ControllerButton::RightTrigger));
        // A hat at rest does not release a direction the keys hold.
        let mut pad = state(Layout::of(|_| true, 0));
        pad.key(0x220, true);
        pad.axis(ABS_HAT0Y, 0);
        assert!(pad.frame.button(ControllerButton::DpadUp));
        pad.axis(ABS_HAT0Y, 1);
        assert!(pad.frame.button(ControllerButton::DpadDown));
    }

    #[test]
    fn an_axis_spanning_all_of_i32_does_not_overflow() {
        let whole = AxisInfo {
            minimum: i32::MIN,
            maximum: i32::MAX,
            ..AxisInfo::default()
        };
        assert_eq!(whole.unit(i32::MIN), -1.0);
        assert_eq!(whole.unit(i32::MAX), 1.0);
        assert!(whole.unit(0).abs() < 1e-6);
        assert_eq!(AxisInfo::default().unit(7), 0.0);
    }

    #[test]
    fn the_shipped_pad_has_its_right_stick_on_z_and_face_buttons_as_sent() {
        let layout = Layout::of(
            |axis| matches!(axis, ABS_X | ABS_Y | ABS_Z | ABS_RZ),
            0x0810,
        );
        assert!(!layout.right_stick_on_rx);
        assert_eq!(layout.button(0x133), Some(ControllerButton::West));
        assert_eq!(layout.button(0x134), Some(ControllerButton::North));
        let mut pad = state(layout);
        pad.axis(ABS_Z, 255);
        assert!(!pad.frame.button(ControllerButton::LeftTrigger));
        pad.axis(ABS_BRAKE, 255);
        assert!(pad.frame.button(ControllerButton::LeftTrigger));
    }

    #[test]
    fn a_pad_with_rx_has_triggers_on_z_and_a_dpad_from_keys_or_hat() {
        let layout = Layout::of(|_| true, 0x045e);
        assert!(layout.right_stick_on_rx);
        let mut pad = state(layout);
        pad.axis(ABS_Z, 0);
        assert!(!pad.frame.button(ControllerButton::LeftTrigger));
        pad.axis(ABS_Z, 200);
        assert!(pad.frame.button(ControllerButton::LeftTrigger));
        pad.key(0x220, true);
        assert!(pad.frame.button(ControllerButton::DpadUp));
        pad.key(0x220, false);
        pad.axis(ABS_HAT0Y, -1);
        assert!(pad.frame.button(ControllerButton::DpadUp));
        pad.key(BTN_MODE, true);
        assert!(pad.home);
    }

    #[test]
    fn sony_and_nintendo_pads_use_the_kernels_names_for_the_face_buttons() {
        for vendor in KERNEL_NAMED_VENDORS {
            let layout = Layout::of(|_| true, vendor);
            assert_eq!(layout.button(0x133), Some(ControllerButton::North));
            assert_eq!(layout.button(0x134), Some(ControllerButton::West));
        }
    }
}
