//! Tests for the Android controller rules, driven through the real collector.

use super::*;
use engine_core::{ControllerSnapshot, InputBindings, InputConfig, SampledInputs};

const PAD_SOURCES: u32 = 0x0100_0511;
const KEY_ONLY_PAD_SOURCES: u32 = 0x0000_0501;
const STICK_SOURCES: u32 = 0x0100_0111;
const DPAD_DEVICE_SOURCES: u32 = 0x0000_0301;

const BUTTON_A: u32 = 96;
const BUTTON_B: u32 = 97;
const BUTTON_L2: u32 = 104;
const BUTTON_MODE: u32 = 110;
const VOLUME_UP: u32 = 24;

fn device(name: &str, sources: u32) -> DeviceInfo {
    DeviceInfo {
        name: name.to_owned(),
        sources,
        ..DeviceInfo::default()
    }
}

fn axes(list: &[i32]) -> AxisSet {
    list.iter()
        .fold(AxisSet::default(), |set, &axis| set.with(axis))
}

fn stick_axes() -> AxisSet {
    axes(&[
        axis::X,
        axis::Y,
        axis::Z,
        axis::RZ,
        axis::HAT_X,
        axis::HAT_Y,
        axis::BRAKE,
        axis::GAS,
    ])
}

/// A table with its collector, and a clock that moves with each call.
struct Rig {
    table: PadTable,
    host: HostInput,
    bindings: InputBindings,
    out: SampledInputs,
    now: Duration,
}

impl Rig {
    fn new() -> Self {
        let config = InputConfig::default().validate().unwrap();
        Self {
            table: PadTable::default(),
            host: HostInput::new(&config),
            bindings: InputBindings::for_host_config(&config),
            out: SampledInputs::empty_for_host_config(&config),
            now: Duration::ZERO,
        }
    }

    fn tick(&mut self) -> Duration {
        self.now += Duration::from_millis(10);
        self.now
    }

    fn sync(&mut self, devices: &[(i32, DeviceInfo)]) {
        let time = self.tick();
        let ids: Vec<i32> = devices.iter().map(|(id, _)| *id).collect();
        let lookup = |id: i32| {
            devices
                .iter()
                .find(|(known, _)| *known == id)
                .map(|(_, info)| info.clone())
        };
        self.table.sync(&ids, lookup, &mut self.host, time);
    }

    fn key(&mut self, id: i32, source: u32, keycode: u32, down: bool) -> KeyRoute {
        let time = self.tick();
        self.table.key(
            Origin { id, source },
            keycode,
            down,
            |_| None,
            &mut self.host,
            time,
        )
    }

    fn motion(&mut self, id: i32, values: &[(i32, f32)]) {
        let time = self.tick();
        let read = |axis: i32| {
            values
                .iter()
                .find(|(known, _)| *known == axis)
                .map_or(0.0, |(_, value)| *value)
        };
        self.table.axes(
            Origin {
                id,
                source: source::JOYSTICK,
            },
            read,
            |_| None,
            &mut self.host,
            time,
        );
    }

    fn sample(&mut self) -> &SampledInputs {
        let time = self.tick();
        self.host.sample_into(
            time,
            engine_core::PointerInputSnapshot::default(),
            &self.bindings,
            &mut self.out,
        );
        &self.out
    }

    fn slot(&mut self, slot: usize) -> ControllerSnapshot {
        self.sample()
            .controllers()
            .slot(ControllerSlot::from_index(slot))
            .clone()
    }
}

#[test]
fn classification_follows_the_whole_device() {
    assert_eq!(classify(&device("pad", PAD_SOURCES)), DeviceKind::Pad);
    assert_eq!(
        classify(&device("key pad", KEY_ONLY_PAD_SOURCES)),
        DeviceKind::Pad
    );
    assert_eq!(classify(&device("stick", STICK_SOURCES)), DeviceKind::Pad);
    assert_eq!(
        classify(&device("d-pad", DPAD_DEVICE_SOURCES)),
        DeviceKind::DpadKeys
    );
    assert_eq!(
        classify(&device("volume keys", source::KEYBOARD)),
        DeviceKind::Keyboard
    );
}

#[test]
fn letter_keys_make_a_keyboard_unless_there_is_a_joystick() {
    let mut keyboard = device("keyboard", KEY_ONLY_PAD_SOURCES);
    keyboard.alphabetic = true;
    assert_eq!(classify(&keyboard), DeviceKind::Keyboard);

    let mut arrows = device("keyboard", DPAD_DEVICE_SOURCES);
    arrows.alphabetic = true;
    assert_eq!(classify(&arrows), DeviceKind::Keyboard);

    let mut with_stick = device("keyboard with stick", PAD_SOURCES);
    with_stick.alphabetic = true;
    assert_eq!(classify(&with_stick), DeviceKind::Pad);
}

#[test]
fn fingerprint_readers_are_not_pads() {
    assert_eq!(
        classify(&device("uinput-goodix", PAD_SOURCES)),
        DeviceKind::Keyboard
    );
}

#[test]
fn each_pad_gets_a_slot_with_its_name_and_freed_slots_are_reused() {
    let mut rig = Rig::new();
    let one = (5, device("One", PAD_SOURCES));
    let two = (6, device("Two", PAD_SOURCES));
    let keyboard = (-1, device("Virtual", DPAD_DEVICE_SOURCES));
    rig.sync(&[keyboard.clone(), one.clone(), two.clone()]);
    assert_eq!(rig.slot(0).name(), "One");
    assert_eq!(rig.slot(1).name(), "Two");

    rig.key(6, PAD_SOURCES, BUTTON_A, true);
    assert!(rig.slot(1).button(ControllerButton::South).is_down());
    assert!(!rig.slot(0).button(ControllerButton::South).is_down());

    // Unplugging releases, and the next pad refills the slot.
    rig.sync(&[keyboard.clone(), two.clone()]);
    assert!(!rig.slot(0).is_connected());
    assert!(rig.slot(1).is_connected());
    rig.sync(&[keyboard, two, (7, device("Three", PAD_SOURCES))]);
    assert_eq!(rig.slot(0).name(), "Three");
}

#[test]
fn unplugging_a_pad_releases_what_it_held() {
    let mut rig = Rig::new();
    rig.sync(&[(5, device("One", PAD_SOURCES))]);
    rig.key(5, PAD_SOURCES, BUTTON_A, true);
    assert!(rig.slot(0).button(ControllerButton::South).is_down());
    rig.sync(&[]);
    assert!(!rig.slot(0).is_connected());
    assert!(!rig.slot(0).button(ControllerButton::South).is_down());
}

#[test]
fn late_events_from_a_removed_pad_do_not_bring_it_back() {
    let mut rig = Rig::new();
    rig.sync(&[(5, device("One", PAD_SOURCES))]);
    rig.sync(&[]);
    assert_eq!(rig.key(5, PAD_SOURCES, BUTTON_A, false), KeyRoute::Pad);
    rig.motion(5, &[(axis::X, 1.0)]);
    assert!(!rig.slot(0).is_connected());
}

#[test]
fn a_pad_not_yet_in_the_list_works_from_its_event_source() {
    let mut rig = Rig::new();
    rig.sync(&[(5, device("Keys", source::KEYBOARD))]);
    rig.motion(9, &[(axis::X, 1.0)]);
    assert_eq!(rig.slot(0).axis(ControllerAxis::LeftX), 1.0);
    assert!(rig.table.take_scan_request());
    assert!(!rig.table.take_scan_request());

    // The list catches up, then the device leaves it.
    rig.sync(&[
        (5, device("Keys", source::KEYBOARD)),
        (9, device("Late", PAD_SOURCES)),
    ]);
    assert!(rig.slot(0).is_connected());
    rig.sync(&[(5, device("Keys", source::KEYBOARD))]);
    assert!(!rig.slot(0).is_connected());
}

#[test]
fn a_pad_never_listed_leaves_after_going_idle() {
    let mut rig = Rig::new();
    rig.sync(&[]);
    rig.motion(9, &[(axis::X, 1.0)]);
    rig.sync(&[]);
    assert!(rig.slot(0).is_connected(), "an event a moment ago");
    rig.now += UNLISTED_IDLE_LIMIT + Duration::from_secs(1);
    rig.sync(&[]);
    assert!(!rig.slot(0).is_connected());
}

#[test]
fn keyboard_arrows_do_not_press_a_pad() {
    let mut rig = Rig::new();
    let mut keyboard = device("Keyboard", DPAD_DEVICE_SOURCES);
    keyboard.alphabetic = true;
    rig.sync(&[(3, keyboard), (5, device("One", PAD_SOURCES))]);
    assert_eq!(
        rig.key(3, DPAD_DEVICE_SOURCES, KEYCODE_DPAD_UP, true),
        KeyRoute::Keyboard
    );
    assert!(!rig.slot(0).button(ControllerButton::DpadUp).is_down());
}

#[test]
fn a_dpad_device_stands_in_until_a_real_pad_connects() {
    let mut rig = Rig::new();
    let dpad = (2, device("Keys", DPAD_DEVICE_SOURCES));
    rig.sync(std::slice::from_ref(&dpad));
    assert!(
        !rig.slot(0).is_connected(),
        "no slot before the first press"
    );

    assert_eq!(
        rig.key(2, DPAD_DEVICE_SOURCES, KEYCODE_DPAD_UP, true),
        KeyRoute::PadAndKeyboard
    );
    assert!(rig.slot(0).button(ControllerButton::DpadUp).is_down());
    rig.key(2, DPAD_DEVICE_SOURCES, KEYCODE_DPAD_UP, false);
    assert_eq!(
        rig.key(2, DPAD_DEVICE_SOURCES, KEYCODE_DPAD_CENTER, true),
        KeyRoute::Pad
    );
    assert!(rig.slot(0).button(ControllerButton::South).is_down());
    assert_eq!(
        rig.key(2, DPAD_DEVICE_SOURCES, KEYCODE_BACK, true),
        KeyRoute::Keyboard,
        "its Back is the system's"
    );

    // A real pad takes the slot; the stand-in only reaches the keyboard now.
    rig.sync(&[dpad.clone(), (5, device("One", PAD_SOURCES))]);
    assert_eq!(rig.slot(0).name(), "One");
    assert!(!rig.slot(0).button(ControllerButton::South).is_down());
    rig.key(2, DPAD_DEVICE_SOURCES, KEYCODE_DPAD_UP, true);
    assert!(!rig.slot(0).button(ControllerButton::DpadUp).is_down());
    assert!(!rig.slot(1).is_connected());

    // The pad leaves: the stand-in comes back on its next press.
    rig.sync(std::slice::from_ref(&dpad));
    rig.key(2, DPAD_DEVICE_SOURCES, KEYCODE_DPAD_LEFT, true);
    assert!(rig.slot(0).button(ControllerButton::DpadLeft).is_down());
}

#[test]
fn injected_events_take_their_kind_from_the_event() {
    let mut rig = Rig::new();
    let mut virtual_device = device("Virtual", DPAD_DEVICE_SOURCES);
    virtual_device.is_virtual = true;
    virtual_device.alphabetic = true;
    rig.sync(&[(-1, virtual_device)]);

    assert_eq!(
        rig.key(-1, source::KEYBOARD, KEYCODE_DPAD_UP, true),
        KeyRoute::Keyboard
    );
    assert!(!rig.slot(0).is_connected());
    assert_eq!(rig.key(-1, source::GAMEPAD, BUTTON_A, true), KeyRoute::Pad);
    assert!(rig.slot(0).button(ControllerButton::South).is_down());
}

#[test]
fn pad_keys_use_the_standard_layout() {
    let mut rig = Rig::new();
    rig.sync(&[(5, device("One", PAD_SOURCES))]);
    let cases = [
        (BUTTON_A, ControllerButton::South),
        (BUTTON_B, ControllerButton::East),
        (98, ControllerButton::LeftShoulder),
        (99, ControllerButton::West),
        (100, ControllerButton::North),
        (101, ControllerButton::RightShoulder),
        (102, ControllerButton::LeftShoulder),
        (103, ControllerButton::RightShoulder),
        (104, ControllerButton::LeftTrigger),
        (105, ControllerButton::RightTrigger),
        (106, ControllerButton::LeftStick),
        (107, ControllerButton::RightStick),
        (108, ControllerButton::Start),
        (109, ControllerButton::Select),
        (KEYCODE_BACK, ControllerButton::Select),
        (KEYCODE_MENU, ControllerButton::Start),
        (KEYCODE_DPAD_UP, ControllerButton::DpadUp),
        (KEYCODE_DPAD_CENTER, ControllerButton::South),
        (188, ControllerButton::South),
        (196, ControllerButton::Select),
        (203, ControllerButton::DpadRight),
    ];
    for (keycode, button) in cases {
        assert_eq!(rig.key(5, PAD_SOURCES, keycode, true), KeyRoute::Pad);
        assert!(
            rig.slot(0).button(button).is_down(),
            "{keycode} holds {button:?}"
        );
        rig.key(5, PAD_SOURCES, keycode, false);
        assert!(
            !rig.slot(0).button(button).is_down(),
            "{keycode} releases {button:?}"
        );
    }
}

#[test]
fn every_game_button_is_a_pads_even_unused_and_volume_is_not() {
    let mut rig = Rig::new();
    rig.sync(&[(5, device("One", PAD_SOURCES))]);
    assert_eq!(rig.key(5, PAD_SOURCES, BUTTON_MODE, true), KeyRoute::Pad);
    assert_eq!(
        rig.key(5, PAD_SOURCES, VOLUME_UP, true),
        KeyRoute::Keyboard,
        "the system handles volume"
    );
    assert!(is_game_button(BUTTON_MODE) && is_game_button(203));
    assert!(!is_game_button(VOLUME_UP) && !is_game_button(KEYCODE_BACK));
}

#[test]
fn every_keycode_in_the_table_is_distinct_and_fits_the_mask() {
    for (index, (keycode, _)) in PAD_KEYS.iter().enumerate() {
        assert_eq!(pad_key(*keycode), Some(index));
    }
    assert!(PAD_KEYS.len() <= u64::BITS as usize);
}

#[test]
fn two_keys_on_one_button_hold_it_until_both_lift() {
    let mut rig = Rig::new();
    rig.sync(&[(5, device("One", PAD_SOURCES))]);
    rig.key(5, PAD_SOURCES, 98, true); // BUTTON_C
    rig.key(5, PAD_SOURCES, 102, true); // BUTTON_L1
    rig.key(5, PAD_SOURCES, 98, false);
    assert!(rig.slot(0).button(ControllerButton::LeftShoulder).is_down());
    rig.key(5, PAD_SOURCES, 102, false);
    assert!(!rig.slot(0).button(ControllerButton::LeftShoulder).is_down());
}

#[test]
fn sticks_map_straight_and_y_grows_downward() {
    let mut rig = Rig::new();
    let mut pad = device("One", PAD_SOURCES);
    pad.axes = stick_axes();
    rig.sync(&[(5, pad)]);
    rig.motion(
        5,
        &[
            (axis::X, 0.25),
            (axis::Y, -1.0),
            (axis::Z, -0.5),
            (axis::RZ, 0.75),
        ],
    );
    let slot = rig.slot(0);
    assert_eq!(slot.axis(ControllerAxis::LeftX), 0.25);
    assert_eq!(slot.axis(ControllerAxis::LeftY), -1.0);
    assert_eq!(slot.axis(ControllerAxis::RightX), -0.5);
    assert_eq!(slot.axis(ControllerAxis::RightY), 0.75);
}

#[test]
fn hat_and_keys_are_one_dpad() {
    let mut rig = Rig::new();
    let mut pad = device("One", PAD_SOURCES);
    pad.axes = stick_axes();
    rig.sync(&[(5, pad)]);

    rig.motion(5, &[(axis::HAT_X, -1.0), (axis::HAT_Y, 1.0)]);
    let slot = rig.slot(0);
    assert!(slot.button(ControllerButton::DpadLeft).is_down());
    assert!(slot.button(ControllerButton::DpadDown).is_down());

    rig.key(5, PAD_SOURCES, KEYCODE_DPAD_LEFT, true);
    rig.motion(5, &[]);
    assert!(
        rig.slot(0).button(ControllerButton::DpadLeft).is_down(),
        "the key still holds it"
    );
    rig.key(5, PAD_SOURCES, KEYCODE_DPAD_LEFT, false);
    assert!(!rig.slot(0).button(ControllerButton::DpadLeft).is_down());
}

#[test]
fn triggers_read_any_axis_name_or_their_key() {
    for (left, right) in [(axis::LTRIGGER, axis::RTRIGGER), (axis::BRAKE, axis::GAS)] {
        let mut rig = Rig::new();
        let mut pad = device("One", PAD_SOURCES);
        pad.axes = axes(&[axis::X, axis::Y, left, right]);
        rig.sync(&[(5, pad)]);
        rig.motion(5, &[(left, 1.0)]);
        let slot = rig.slot(0);
        assert!(slot.button(ControllerButton::LeftTrigger).is_down());
        assert!(!slot.button(ControllerButton::RightTrigger).is_down());
        rig.motion(5, &[(right, 1.0)]);
        let slot = rig.slot(0);
        assert!(!slot.button(ControllerButton::LeftTrigger).is_down());
        assert!(slot.button(ControllerButton::RightTrigger).is_down());
    }

    let mut rig = Rig::new();
    let mut pad = device("One", PAD_SOURCES);
    pad.axes = axes(&[axis::X, axis::Y, axis::BRAKE, axis::GAS]);
    rig.sync(&[(5, pad)]);
    rig.key(5, PAD_SOURCES, BUTTON_L2, true);
    rig.motion(5, &[(axis::BRAKE, 1.0)]);
    rig.motion(5, &[]);
    assert!(
        rig.slot(0).button(ControllerButton::LeftTrigger).is_down(),
        "the key still holds it after the axis lets go"
    );
}

#[test]
fn trigger_has_a_gap_between_press_and_release() {
    let mut rig = Rig::new();
    let mut pad = device("One", PAD_SOURCES);
    pad.axes = axes(&[axis::BRAKE, axis::GAS]);
    rig.sync(&[(5, pad)]);
    let down = |rig: &mut Rig, value: f32| {
        rig.motion(5, &[(axis::BRAKE, value)]);
        rig.slot(0).button(ControllerButton::LeftTrigger).is_down()
    };
    assert!(!down(&mut rig, 0.45), "not far enough to press");
    assert!(down(&mut rig, 0.6));
    assert!(down(&mut rig, 0.45), "not far enough to release");
    assert!(!down(&mut rig, 0.3));
}

#[test]
fn the_right_stick_falls_back_to_rx_ry_when_there_is_no_z_rz() {
    let mut rig = Rig::new();
    let mut pad = device("One", PAD_SOURCES);
    pad.axes = axes(&[axis::X, axis::Y, axis::RX, axis::RY]);
    rig.sync(&[(5, pad)]);
    rig.motion(5, &[(axis::RX, 0.5), (axis::RY, -0.5)]);
    let slot = rig.slot(0);
    assert_eq!(slot.axis(ControllerAxis::RightX), 0.5);
    assert_eq!(slot.axis(ControllerAxis::RightY), -0.5);
    assert!(!slot.button(ControllerButton::LeftTrigger).is_down());
}

fn four_axis_pad(vendor_id: u16, product_id: u16) -> DeviceInfo {
    let mut pad = device("One", PAD_SOURCES);
    pad.axes = axes(&[axis::X, axis::Y, axis::Z, axis::RZ, axis::RX, axis::RY]);
    pad.vendor_id = vendor_id;
    pad.product_id = product_id;
    pad
}

#[test]
fn an_unlisted_pad_starts_with_the_stick_on_rx_ry_and_learns_otherwise() {
    let mut rig = Rig::new();
    rig.sync(&[(5, four_axis_pad(0x1234, 0x5678))]);
    rig.motion(5, &[(axis::RX, 0.5)]);
    assert_eq!(rig.slot(0).axis(ControllerAxis::RightX), 0.5);

    // RX moved and has come back to -1, as a trigger does.
    let list = [(5, four_axis_pad(0x1234, 0x5678))];
    rig.motion(5, &[(axis::RX, 1.0)]);
    rig.motion(5, &[(axis::RX, -1.0)]);
    rig.now += Duration::from_secs(2);
    rig.sync(&list);
    assert_eq!(rig.slot(0).axis(ControllerAxis::RightX), 0.0);

    // Now Z/RZ is the stick and RX the left trigger.
    rig.motion(5, &[(axis::RX, 1.0), (axis::Z, -0.5)]);
    let slot = rig.slot(0);
    assert_eq!(slot.axis(ControllerAxis::RightX), -0.5);
    assert!(slot.button(ControllerButton::LeftTrigger).is_down());

    // Z returning to center settles it: holding RX at -1 no longer moves it.
    rig.motion(5, &[(axis::RX, -1.0), (axis::Z, 0.0)]);
    rig.now += Duration::from_secs(2);
    rig.sync(&list);
    assert_eq!(rig.slot(0).axis(ControllerAxis::RightX), 0.0);
    rig.motion(5, &[(axis::RX, -1.0), (axis::Z, 0.5)]);
    assert_eq!(rig.slot(0).axis(ControllerAxis::RightX), 0.5);
}

#[test]
fn a_listed_sony_pad_has_its_raw_buttons_and_axes_placed() {
    let mut rig = Rig::new();
    rig.sync(&[(5, four_axis_pad(0x054c, 0x05c4))]);
    rig.motion(5, &[(axis::Z, 0.5), (axis::RX, 1.0)]);
    let slot = rig.slot(0);
    assert_eq!(slot.axis(ControllerAxis::RightX), 0.5);
    assert!(slot.button(ControllerButton::LeftTrigger).is_down());

    rig.key(5, PAD_SOURCES, BUTTON_B, true);
    assert!(rig.slot(0).button(ControllerButton::South).is_down());
}

#[test]
fn a_pad_naming_faces_by_label_has_them_placed() {
    let mut rig = Rig::new();
    let mut pad = device("One", PAD_SOURCES);
    pad.vendor_id = 0x2dc8;
    pad.product_id = 0x6001;
    rig.sync(&[(5, pad)]);
    rig.key(5, PAD_SOURCES, BUTTON_A, true);
    assert!(rig.slot(0).button(ControllerButton::East).is_down());
}

#[test]
fn a_stick_held_through_a_cancel_and_focus_loss_stays_ignored_until_let_go() {
    let mut rig = Rig::new();
    let mut pad = device("One", PAD_SOURCES);
    pad.axes = stick_axes();
    rig.sync(&[(5, pad)]);
    rig.motion(5, &[(axis::X, 1.0)]);
    assert_eq!(rig.slot(0).axis(ControllerAxis::LeftX), 1.0);

    // Android cancels first, then the window loses focus.
    rig.table.request_scan();
    assert!(rig.table.take_scan_request(), "it may have been unplugged");
    let time = rig.tick();
    rig.host.release_all(time);
    rig.table.focus_lost();
    assert_eq!(rig.slot(0).axis(ControllerAxis::LeftX), 0.0);

    // Still held when focus returns: the first change must not press it.
    rig.motion(5, &[(axis::X, 0.96)]);
    assert_eq!(rig.slot(0).axis(ControllerAxis::LeftX), 0.0);
    rig.motion(5, &[]);
    rig.motion(5, &[(axis::X, 0.96)]);
    assert_eq!(rig.slot(0).axis(ControllerAxis::LeftX), 0.96);
}

#[test]
fn focus_loss_forgets_held_state_until_the_next_event() {
    let mut rig = Rig::new();
    let mut pad = device("One", PAD_SOURCES);
    pad.axes = stick_axes();
    rig.sync(&[(5, pad)]);
    rig.key(5, PAD_SOURCES, BUTTON_A, true);
    rig.motion(5, &[(axis::X, 1.0)]);
    let time = rig.tick();
    rig.host.release_all(time);
    rig.table.focus_lost();
    let slot = rig.slot(0);
    assert!(slot.is_connected());
    assert!(!slot.button(ControllerButton::South).is_down());
    assert_eq!(slot.axis(ControllerAxis::LeftX), 0.0);

    // The stick came back to rest while away: it reads again from there.
    rig.motion(5, &[]);
    rig.motion(5, &[(axis::X, 1.0)]);
    assert_eq!(rig.slot(0).axis(ControllerAxis::LeftX), 1.0);
}

#[test]
fn more_pads_than_slots_are_ignored_without_harm() {
    let mut rig = Rig::new();
    let devices: Vec<(i32, DeviceInfo)> = (0..MAX_CONTROLLERS as i32 + 2)
        .map(|id| (id + 1, device("Pad", PAD_SOURCES)))
        .collect();
    rig.sync(&devices);
    let last = MAX_CONTROLLERS as i32 + 2;
    assert_eq!(rig.key(last, PAD_SOURCES, BUTTON_A, true), KeyRoute::Pad);
    for slot in 0..MAX_CONTROLLERS {
        assert!(!rig.slot(slot).button(ControllerButton::South).is_down());
    }
}

#[test]
fn a_pad_with_a_vibrator_can_rumble_in_its_slot() {
    let mut rig = Rig::new();
    let mut rumbling = device("Rumble Pad", PAD_SOURCES);
    rumbling.has_vibrator = true;
    rig.sync(&[(5, device("Plain Pad", PAD_SOURCES)), (7, rumbling)]);
    rig.sample();
    assert!(!rig.slot(0).has_rumble());
    assert!(rig.slot(1).has_rumble());
    assert_eq!(
        rig.table.device_in_slot(ControllerSlot::from_index(1)),
        Some(7)
    );
    assert_eq!(
        rig.table.device_in_slot(ControllerSlot::from_index(2)),
        None
    );

    rig.sync(&[(5, device("Plain Pad", PAD_SOURCES))]);
    rig.sample();
    assert!(!rig.slot(1).has_rumble(), "unplugged");
    assert_eq!(
        rig.table.device_in_slot(ControllerSlot::from_index(1)),
        None
    );
}
