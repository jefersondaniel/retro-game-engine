//! Android input: reads the activity's input queue and feeds the keyboard,
//! pointer, and controller paths (ADR 0054).
//!
//! winit's Android backend reports game controllers only as keys with an opaque
//! device id, never exposes stick or hat axes, and turns joystick motion into
//! touches. So the host reads the queue itself and winit's reader never gets an
//! event: `hold` takes the queue's one receiver in `new_events`, before winit's
//! drain in the same loop iteration, and `release` gives it up in
//! `about_to_wait`. winit's drain finds the receiver taken and skips, logging at
//! `warn` through `tracing`. The hold must end before the loop polls again,
//! because that is when Android may replace the queue.
//!
//! What counts as handled matters: unhandled joystick motion comes back as
//! D-pad keys (`ViewRootImpl`), and unhandled game buttons as Back or D-pad
//! center (`Generic.kcm`). Keys the engine has no use for stay unhandled, so
//! volume and media keys keep working.
//!
//! Rules for pads are in `android_pads.rs`; device questions go through
//! `android_devices.rs`, and rumble through `android_rumble.rs`. Hot-plug has
//! no event without Java code, so a timer asks Android for its device list.

use std::time::Duration;

use engine_core::{
    host::input::HostInput,
    log::{self},
    Rumble, SystemButton,
};
use winit::event::{TouchPhase, WindowEvent};
use winit::platform::android::activity::input::{
    Axis, InputEvent, KeyAction, KeyEvent, MotionAction, MotionEvent, Pointer,
};
use winit::platform::android::activity::{input::InputIterator, InputStatus};

use super::android_devices::InputDevices;
use super::android_pads::{
    is_game_button, source, DeviceInfo, KeyRoute, Origin, PadTable, KEYCODE_BACK, KEYCODE_MENU,
};
use super::android_rumble::PadRumble;
use super::pointer::NativePointerInput;
use super::{keyboard, keyboard_android, NativeClock};
use crate::app::android::android_app;

/// How often to ask Android for its device list: the longest a pad takes to
/// appear, or to leave when no cancel event hints at it sooner.
const DEVICE_SCAN_INTERVAL: Duration = Duration::from_secs(1);

pub(super) struct NativeControllerInput {
    queue: Option<InputIterator<'static>>,
    hold_error_logged: bool,
    pads: PadTable,
    /// `None` if JNI failed. Pads then still work from their events, with no
    /// names, and leave when they go idle.
    devices: Option<InputDevices>,
    device_ids: Vec<i32>,
    /// When the next scan is due; `None` asks for one at the next chance.
    next_scan: Option<Duration>,
    /// `None` if JNI failed or there is no device list; pads then never
    /// rumble.
    rumble: Option<PadRumble>,
}

impl NativeControllerInput {
    pub(super) fn new() -> anyhow::Result<Self> {
        let devices = InputDevices::new()
            .inspect_err(|error| {
                log::warn!("android controllers: no device list, using events only: {error}")
            })
            .ok();
        let rumble = devices.as_ref().and_then(|_| {
            PadRumble::new()
                .inspect_err(|error| log::warn!("android controllers: no rumble: {error}"))
                .ok()
        });
        Ok(Self {
            queue: None,
            hold_error_logged: false,
            pads: PadTable::default(),
            devices,
            device_ids: Vec::new(),
            next_scan: None,
            rumble,
        })
    }

    /// Take the input queue for this loop iteration, keeping winit off it.
    pub(super) fn hold_queue(&mut self) {
        if self.queue.is_some() {
            return;
        }
        match android_app().input_events_iter() {
            Ok(queue) => self.queue = Some(queue),
            // Only another reader in this process can cause this. winit's will
            // then see the events, as keys and touches with no pads.
            Err(error) if !self.hold_error_logged => {
                self.hold_error_logged = true;
                log::warn!("android input queue is taken: {error:?}");
            }
            Err(_) => {}
        }
    }

    pub(super) fn release_queue(&mut self) {
        self.queue = None;
    }

    /// Hand every waiting event to its path. The queue must be drained while
    /// the game is not sampling too (paused, say), or Android reports the app
    /// as not responding.
    pub(super) fn drain_queue(
        &mut self,
        pointer: &mut NativePointerInput,
        host: &mut HostInput,
        clock: &NativeClock,
    ) {
        let Some(mut queue) = self.queue.take() else {
            return;
        };
        let events = EventClock::new(clock);
        while queue.next(|event| match event {
            InputEvent::KeyEvent(key) => self.key_event(key, host, &events),
            InputEvent::MotionEvent(motion) => self.motion_event(motion, pointer, host, &events),
            _ => InputStatus::Unhandled,
        }) {}
        self.queue = Some(queue);
    }

    pub(super) fn handle_window_event(&mut self, event: &WindowEvent) {
        match event {
            // The facade already released everything in the collector.
            WindowEvent::Focused(false) => self.pads.focus_lost(),
            // Pads may have come and gone while another window had the input.
            WindowEvent::Focused(true) => self.next_scan = None,
            _ => {}
        }
    }

    /// Runs once per frame, right before sampling.
    pub(super) fn poll(&mut self, host: &mut HostInput, clock: &NativeClock) {
        let now = clock.now();
        let requested = self.pads.take_scan_request();
        if !requested && self.next_scan.is_some_and(|next| now < next) {
            return;
        }
        self.next_scan = Some(now + DEVICE_SCAN_INTERVAL);
        let Some(devices) = &self.devices else {
            self.pads.sync(&[], |_| None, host, now);
            return;
        };
        if let Err(error) = devices.ids(&mut self.device_ids) {
            log::warn!("android controllers: {error}");
            return;
        }
        self.pads
            .sync(&self.device_ids, |id| devices.info(id), host, now);
    }

    /// Apply the frame's rumble requests, after the game's frame.
    pub(super) fn apply_rumble(&mut self, rumble: &mut Rumble) {
        match (&mut self.rumble, &self.devices) {
            (Some(pads_rumble), Some(devices)) => pads_rumble.apply(rumble, &self.pads, devices),
            _ => engine_core::host::rumble::take_requests(rumble).for_each(drop),
        }
    }

    fn lookup(devices: &Option<InputDevices>, id: i32) -> Option<DeviceInfo> {
        devices.as_ref().and_then(|devices| devices.info(id))
    }

    fn key_event(
        &mut self,
        event: &KeyEvent<'_>,
        host: &mut HostInput,
        clock: &EventClock,
    ) -> InputStatus {
        let keycode: u32 = event.key_code().into();
        let down = match event.action() {
            KeyAction::Down => true,
            KeyAction::Up => false,
            _ => return InputStatus::Unhandled,
        };
        let time = clock.place(event.event_time());
        let origin = Origin {
            id: event.device_id(),
            source: event.source().into(),
        };
        let devices = &self.devices;
        let route = self.pads.key(
            origin,
            keycode,
            down,
            |id| Self::lookup(devices, id),
            host,
            time,
        );
        if route == KeyRoute::Pad {
            return InputStatus::Handled;
        }
        // The system keys arrive here with their own repeats: the collector
        // ignores a level that did not change.
        let system = match keycode {
            KEYCODE_BACK => Some(SystemButton::Back),
            KEYCODE_MENU => Some(SystemButton::Menu),
            _ => None,
        };
        if let Some(system) = system {
            host.system_button(system, down, time);
            return InputStatus::Handled;
        }
        let Some(key) =
            keyboard_android::key_code(event.key_code()).and_then(keyboard::map_key_code)
        else {
            // A game button from a device that is not a pad still has a fallback
            // key waiting: see the module comment.
            return if is_game_button(keycode) {
                InputStatus::Handled
            } else {
                InputStatus::Unhandled
            };
        };
        if event.repeat_count() == 0 {
            host.key(key, down, time);
        }
        InputStatus::Handled
    }

    fn motion_event(
        &mut self,
        event: &MotionEvent<'_>,
        pointer: &mut NativePointerInput,
        host: &mut HostInput,
        clock: &EventClock,
    ) -> InputStatus {
        let event_source: u32 = event.source().into();
        if event_source & source::CLASS_JOYSTICK != 0 {
            self.joystick_motion(event, event_source, host, clock);
            InputStatus::Handled
        } else if event_source & source::CLASS_POINTER != 0 {
            touch_motion(event, pointer);
            InputStatus::Handled
        } else {
            InputStatus::Unhandled
        }
    }

    fn joystick_motion(
        &mut self,
        event: &MotionEvent<'_>,
        event_source: u32,
        host: &mut HostInput,
        clock: &EventClock,
    ) {
        let id = event.device_id();
        let time = clock.place(event.event_time());
        match event.action() {
            MotionAction::Cancel => self.pads.request_scan(),
            MotionAction::Move => {
                let origin = Origin {
                    id,
                    source: event_source,
                };
                let devices = &self.devices;
                // Android merges a frame's moves into one event. Older samples
                // come first, with their own times: a tap on a hat may be there
                // and nowhere else.
                let sample: Pointer<'_> = event.pointer_at_index(0);
                for old in sample.history() {
                    self.pads.axes(
                        origin,
                        |axis| old.axis_value(Axis::from(axis as u32)),
                        |id| Self::lookup(devices, id),
                        host,
                        clock.place(old.event_time()),
                    );
                }
                self.pads.axes(
                    origin,
                    |axis| sample.axis_value(Axis::from(axis as u32)),
                    |id| Self::lookup(devices, id),
                    host,
                    time,
                );
            }
            _ => {}
        }
    }
}

/// A touch, mouse, or stylus event as winit would have reported it: the changed
/// pointer for a press or lift, every pointer for a move or cancel.
fn touch_motion(event: &MotionEvent<'_>, pointer: &mut NativePointerInput) {
    let phase = match event.action() {
        MotionAction::Down | MotionAction::PointerDown => TouchPhase::Started,
        MotionAction::Up | MotionAction::PointerUp => TouchPhase::Ended,
        MotionAction::Move => TouchPhase::Moved,
        MotionAction::Cancel => TouchPhase::Cancelled,
        _ => return,
    };
    let mut touch = |finger: Pointer<'_>| {
        pointer.touch(phase, finger.pointer_id() as u64, finger.x(), finger.y());
    };
    match phase {
        TouchPhase::Started | TouchPhase::Ended => {
            touch(event.pointer_at_index(event.pointer_index()));
        }
        TouchPhase::Moved | TouchPhase::Cancelled => event.pointers().for_each(touch),
    }
}

/// Places Android event times on the collector's clock. They count nanoseconds
/// of `CLOCK_MONOTONIC`, and an event's age is the same on both clocks. Both
/// clocks are read once per drain: reading the collector's for each event would
/// let two events swap places, and the collector replays them sorted by time.
struct EventClock {
    collector_now: Duration,
    monotonic_now: i64,
}

impl EventClock {
    fn new(clock: &NativeClock) -> Self {
        let mut now = libc::timespec {
            tv_sec: 0,
            tv_nsec: 0,
        };
        // SAFETY: `now` is a valid timespec for the call to fill.
        unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut now) };
        Self {
            collector_now: clock.now(),
            monotonic_now: now.tv_sec as i64 * 1_000_000_000 + now.tv_nsec as i64,
        }
    }

    fn place(&self, event_nanos: i64) -> Duration {
        let age = self.monotonic_now.saturating_sub(event_nanos).max(0);
        self.collector_now
            .saturating_sub(Duration::from_nanos(age as u64))
    }
}
