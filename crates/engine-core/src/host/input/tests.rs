//! Collector behavior every host relies on: ordering, sub-frame taps,
//! bindings changed at runtime, controller assignment, focus loss, overflow,
//! and allocation-free steady state.

use std::time::Duration;

use super::*;
use crate::{ControllerAxis, InputConfig, KeyboardBinding, MAX_PLAYERS};

const KEYS: &[KeyboardBinding] = &[
    KeyboardBinding::player(KeyboardKey::KeyZ, PlayerId::P1, PlayerButton::A),
    KeyboardBinding::player(KeyboardKey::KeyX, PlayerId::P1, PlayerButton::B),
    KeyboardBinding::player(KeyboardKey::Space, PlayerId::P1, PlayerButton::A),
    KeyboardBinding::player(KeyboardKey::KeyL, PlayerId::P2, PlayerButton::A),
    KeyboardBinding::system(KeyboardKey::Escape, SystemButton::Back),
];

fn config(players: usize) -> ValidatedInputConfig {
    InputConfig::default()
        .with_player_count(players.max(2))
        .with_keyboard(KEYS)
        .validate()
        .unwrap()
}

fn ms(value: u64) -> Duration {
    Duration::from_millis(value)
}

struct Rig {
    host: HostInput,
    bindings: InputBindings,
    out: SampledInputs,
}

impl Rig {
    fn new(players: usize) -> Self {
        let config = config(players);
        Self {
            host: HostInput::new(&config),
            bindings: InputBindings::for_host_config(&config),
            out: SampledInputs::empty_for_host_config(&config),
        }
    }

    fn sample(&mut self, time: Duration) {
        self.host.sample_into(
            time,
            PointerInputSnapshot::default(),
            &self.bindings,
            &mut self.out,
        );
    }

    fn p1(&self) -> &crate::PlayerInputSnapshot {
        self.out.players().p1()
    }

    /// Both event lists merged by sequence, the order the collector
    /// emitted them in.
    fn kinds(&self) -> Vec<Any> {
        let mut merged = self
            .out
            .device_events()
            .iter()
            .map(|event| (event.sequence, Any::Device(event.kind)))
            .chain(
                self.out
                    .control_events()
                    .iter()
                    .map(|event| (event.sequence, Any::Control(event.kind))),
            )
            .collect::<Vec<_>>();
        merged.sort_by_key(|(sequence, _)| *sequence);
        merged.into_iter().map(|(_, kind)| kind).collect()
    }

    fn event_count(&self) -> usize {
        self.out.control_events().len() + self.out.device_events().len()
    }
}

/// An event from either list, for tests that check their interleaving.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Any {
    Device(DeviceEventKind),
    Control(ControlEventKind),
}

fn pad(buttons: &[ControllerButton]) -> HostControllerFrame {
    let mut frame = HostControllerFrame::new();
    for &button in buttons {
        frame.set_button(button, true);
    }
    frame
}

fn key(key: KeyboardKey, down: bool) -> Any {
    Any::Device(DeviceEventKind::Key { key, down })
}

fn player(player: PlayerId, button: PlayerButton, down: bool) -> Any {
    Any::Control(ControlEventKind::Player {
        player,
        button,
        down,
    })
}

#[test]
fn bound_key_drives_player_button_and_raw_key() {
    let mut rig = Rig::new(1);
    rig.host.key(KeyboardKey::KeyZ, true, ms(1));
    rig.sample(ms(16));
    assert!(rig.p1().a().pressed());
    assert!(rig.p1().a().is_down());
    assert!(rig.out.keyboard().key(KeyboardKey::KeyZ).pressed());
    assert_eq!(
        rig.kinds(),
        vec![
            key(KeyboardKey::KeyZ, true),
            player(PlayerId::P1, PlayerButton::A, true)
        ]
    );
    assert_eq!(rig.out.sample_time(), ms(16));

    rig.sample(ms(32));
    assert!(rig.p1().a().is_down());
    assert!(!rig.p1().a().pressed());
    assert_eq!(rig.event_count(), 0);
}

#[test]
fn each_list_holds_one_level() {
    let mut rig = Rig::new(1);
    rig.host.key(KeyboardKey::KeyZ, true, ms(1));
    rig.host.key(KeyboardKey::F12, true, ms(2));
    rig.sample(ms(16));
    let control = rig.out.control_events().iter().map(|event| event.kind);
    assert!(control.eq([ControlEventKind::Player {
        player: PlayerId::P1,
        button: PlayerButton::A,
        down: true
    }]));
    let device = rig.out.device_events().iter().map(|event| event.kind);
    assert!(device.eq([
        DeviceEventKind::Key {
            key: KeyboardKey::KeyZ,
            down: true
        },
        DeviceEventKind::Key {
            key: KeyboardKey::F12,
            down: true
        },
    ]));
    // The player event follows the key that caused it.
    let player_sequence = rig.out.control_events()[0].sequence;
    assert_eq!(player_sequence, rig.out.device_events()[0].sequence + 1);
    assert!(player_sequence < rig.out.device_events()[1].sequence);
}

#[test]
fn unbound_keys_are_raw_only() {
    let mut rig = Rig::new(1);
    rig.host.key(KeyboardKey::F12, true, ms(1));
    rig.sample(ms(16));
    assert!(rig.out.keyboard().key(KeyboardKey::F12).pressed());
    assert_eq!(
        rig.out.keyboard().pressed_keys().collect::<Vec<_>>(),
        vec![KeyboardKey::F12]
    );
    assert_eq!(rig.kinds(), vec![key(KeyboardKey::F12, true)]);
    assert!(!rig.host.is_key_bound(KeyboardKey::F12));
    assert!(rig.host.is_key_bound(KeyboardKey::KeyZ));
}

#[test]
fn tap_shorter_than_a_frame_reads_as_pressed_and_released() {
    let mut rig = Rig::new(1);
    rig.host.key(KeyboardKey::KeyZ, true, ms(1));
    rig.host.key(KeyboardKey::KeyZ, false, ms(5));
    rig.sample(ms(16));
    let a = rig.p1().a();
    assert!(a.pressed() && a.released() && !a.is_down());
    let raw = rig.out.keyboard().key(KeyboardKey::KeyZ);
    assert!(raw.pressed() && raw.released() && !raw.is_down());
    assert_eq!(rig.out.control_events().len(), 2);
    assert_eq!(rig.out.device_events().len(), 2);
    assert_eq!(rig.out.control_events()[1].time, ms(5));
}

#[test]
fn events_keep_order_and_sequence_across_frames() {
    let mut rig = Rig::new(1);
    rig.host.key(KeyboardKey::KeyX, true, ms(2));
    rig.host.key(KeyboardKey::KeyZ, true, ms(1));
    rig.sample(ms(16));
    // Sorted by time, not arrival.
    assert_eq!(
        rig.kinds(),
        vec![
            key(KeyboardKey::KeyZ, true),
            player(PlayerId::P1, PlayerButton::A, true),
            key(KeyboardKey::KeyX, true),
            player(PlayerId::P1, PlayerButton::B, true),
        ]
    );
    let last = rig.out.control_events().last().unwrap().sequence;
    rig.host.key(KeyboardKey::KeyX, false, ms(20));
    rig.sample(ms(32));
    assert_eq!(rig.out.device_events()[0].sequence, last + 1);
}

#[test]
fn second_key_on_a_held_control_moves_no_player_button() {
    let mut rig = Rig::new(1);
    rig.host.key(KeyboardKey::KeyZ, true, ms(1));
    rig.host.key(KeyboardKey::Space, true, ms(2));
    rig.host.key(KeyboardKey::KeyZ, false, ms(3));
    rig.sample(ms(16));
    assert!(rig.p1().a().is_down());
    assert!(!rig.p1().a().released());
    assert_eq!(rig.out.control_events().len(), 1);
}

#[test]
fn controller_buttons_map_to_assigned_player_and_report_raw_state() {
    let mut rig = Rig::new(2);
    let slot = ControllerSlot::from_index(1);
    rig.host.connect_controller(slot, "Arcade Stick", ms(0));
    rig.host.controller(
        slot,
        pad(&[ControllerButton::LeftTrigger, ControllerButton::South]),
        ms(1),
    );
    rig.sample(ms(16));
    let p2 = rig.out.players().p2().unwrap();
    assert!(p2.a().pressed());
    assert!(!rig.p1().a().is_down());
    let raw = rig.out.controllers().slot(slot);
    assert!(raw.is_connected());
    assert_eq!(raw.name(), "Arcade Stick");
    assert!(raw.button(ControllerButton::LeftTrigger).pressed());
    assert_eq!(raw.first_pressed(), Some(ControllerButton::South));
    assert_eq!(
        rig.kinds()[0],
        Any::Device(DeviceEventKind::ControllerConnected {
            slot,
            connected: true
        })
    );
    assert_eq!(rig.out.controllers().connected().count(), 1);
}

#[test]
fn rumble_support_is_reported_until_the_slot_disconnects() {
    let mut rig = Rig::new(1);
    let slot = ControllerSlot::from_index(2);
    rig.host.set_controller_rumble(slot, true);
    rig.sample(ms(16));
    assert!(
        !rig.out.controllers().slot(slot).has_rumble(),
        "an empty slot never rumbles"
    );

    rig.host.connect_controller(slot, "Pad", ms(20));
    rig.host.set_controller_rumble(slot, true);
    rig.sample(ms(32));
    assert!(rig.out.controllers().slot(slot).has_rumble());

    rig.host.disconnect_controller(slot, ms(40));
    rig.host.connect_controller(slot, "Other pad", ms(41));
    rig.sample(ms(48));
    assert!(
        !rig.out.controllers().slot(slot).has_rumble(),
        "the next pad in the slot starts without rumble"
    );
}

#[test]
fn slots_beyond_players_are_raw_only() {
    let mut rig = Rig::new(1);
    let slot = ControllerSlot::from_index(3);
    rig.host
        .controller(slot, pad(&[ControllerButton::South]), ms(1));
    rig.sample(ms(16));
    assert!(!rig.p1().a().is_down());
    assert!(rig
        .out
        .controllers()
        .slot(slot)
        .button(ControllerButton::South)
        .is_down());
    assert_eq!(rig.bindings.controller_player(slot), None);
}

#[test]
fn reassigned_controller_waits_for_release_then_drives_new_player() {
    let mut rig = Rig::new(2);
    let slot = ControllerSlot::from_index(1);
    rig.host
        .controller(slot, pad(&[ControllerButton::South]), ms(1));
    rig.sample(ms(16));
    assert!(rig.out.players().p2().unwrap().a().is_down());

    rig.bindings
        .set_controller_player(slot, Some(PlayerId::P1))
        .unwrap();
    rig.sample(ms(32));
    assert!(!rig.p1().a().is_down(), "held through the change");
    assert!(rig.out.players().p2().unwrap().a().released());

    rig.host.controller(slot, pad(&[]), ms(40));
    rig.host
        .controller(slot, pad(&[ControllerButton::South]), ms(41));
    rig.sample(ms(48));
    assert!(rig.p1().a().pressed());
    assert!(!rig.out.players().p2().unwrap().a().is_down());

    assert!(rig
        .bindings
        .set_controller_player(slot, Some(PlayerId::P3))
        .is_err());
    rig.bindings.reset_controller_players();
    assert_eq!(rig.bindings.controller_player(slot), Some(PlayerId::P2));
}

#[test]
fn stick_past_deadzone_moves_player_without_raw_button_events() {
    let mut rig = Rig::new(1);
    let slot = ControllerSlot::from_index(0);
    let mut frame = HostControllerFrame::new();
    frame.set_normalized_axis(ControllerAxis::LeftX, 0.2);
    rig.host.controller(slot, frame, ms(1));
    rig.sample(ms(16));
    assert!(!rig.p1().right().is_down());
    assert_eq!(
        rig.out.controllers().slot(slot).axis(ControllerAxis::LeftX),
        0.2
    );

    frame.set_normalized_axis(ControllerAxis::LeftX, 0.9);
    rig.host.controller(slot, frame, ms(20));
    rig.sample(ms(32));
    assert!(rig.p1().right().pressed());
    assert_eq!(
        rig.kinds(),
        vec![player(PlayerId::P1, PlayerButton::Right, true)]
    );
}

#[test]
fn runtime_keyboard_bindings_apply_next_sample_and_ignore_held_keys() {
    let mut rig = Rig::new(1);
    rig.host.key(KeyboardKey::KeyZ, true, ms(1));
    rig.sample(ms(16));
    assert!(rig.p1().a().is_down());

    rig.bindings
        .set_keyboard(&[KeyboardBinding::player(
            KeyboardKey::KeyZ,
            PlayerId::P1,
            PlayerButton::B,
        )])
        .unwrap();
    assert_eq!(rig.bindings.keyboard().len(), 1);
    rig.sample(ms(32));
    assert!(rig.p1().a().released());
    assert!(!rig.p1().b().is_down(), "Z is still held from before");
    assert!(!rig.host.is_key_bound(KeyboardKey::KeyX));

    rig.host.key(KeyboardKey::KeyZ, false, ms(40));
    rig.host.key(KeyboardKey::KeyZ, true, ms(41));
    rig.sample(ms(48));
    assert!(rig.p1().b().pressed());

    let error = rig
        .bindings
        .set_keyboard(&[KeyboardBinding::player(
            KeyboardKey::KeyZ,
            PlayerId::P3,
            PlayerButton::B,
        )])
        .unwrap_err();
    assert!(error.to_string().contains("keyboard binding"));
    rig.bindings.reset_keyboard();
    assert_eq!(rig.bindings.keyboard(), KEYS);
}

#[test]
fn keyboard_rebind_leaves_held_pads_alone() {
    let mut rig = Rig::new(1);
    let slot = ControllerSlot::from_index(0);
    rig.host
        .controller(slot, pad(&[ControllerButton::DpadLeft]), ms(1));
    rig.sample(ms(16));
    rig.bindings.reset_keyboard();
    rig.sample(ms(32));
    assert!(rig.p1().left().is_down());
    assert!(!rig.p1().left().released());
}

#[test]
fn capabilities_reach_the_sample() {
    let mut rig = Rig::new(1);
    rig.sample(ms(16));
    assert!(rig.out.capabilities().has_keyboard());
    assert!(!rig.out.capabilities().host_remaps_controls());
    rig.host.set_capabilities(
        InputCapabilities::new_for_host()
            .without_keyboard()
            .with_host_remapping(),
    );
    rig.sample(ms(32));
    assert!(!rig.out.capabilities().has_keyboard());
    assert!(rig.out.capabilities().host_remaps_controls());
}

#[test]
fn system_buttons_merge_keyboard_and_host_keys() {
    let mut rig = Rig::new(1);
    rig.host.system_button(SystemButton::Menu, true, ms(1));
    rig.host.key(KeyboardKey::Escape, true, ms(2));
    rig.sample(ms(16));
    assert!(rig.out.system().menu().pressed());
    assert!(rig.out.system().back().pressed());
    assert!(rig
        .kinds()
        .contains(&Any::Control(ControlEventKind::System {
            button: SystemButton::Menu,
            down: true
        })));
}

#[test]
fn focus_loss_releases_everything_and_waits_for_controller_release() {
    let mut rig = Rig::new(1);
    let slot = ControllerSlot::from_index(0);
    let mut held = pad(&[ControllerButton::South]);
    held.set_normalized_axis(ControllerAxis::LeftX, -1.0);
    rig.host.key(KeyboardKey::KeyX, true, ms(1));
    rig.host.controller(slot, held, ms(1));
    rig.sample(ms(16));
    assert!(rig.p1().a().is_down() && rig.p1().b().is_down() && rig.p1().left().is_down());

    rig.host.release_all(ms(20));
    // The pad still reports the held button after focus returns.
    rig.host.controller(slot, held, ms(25));
    rig.sample(ms(32));
    assert!(rig.p1().a().released() && rig.p1().b().released() && rig.p1().left().released());
    assert!(!rig
        .out
        .controllers()
        .slot(slot)
        .button(ControllerButton::South)
        .is_down());
    assert_eq!(
        rig.out.controllers().slot(slot).axis(ControllerAxis::LeftX),
        0.0
    );

    rig.host.controller(slot, held, ms(40));
    rig.sample(ms(48));
    assert!(!rig.p1().a().is_down(), "still held since focus loss");

    rig.host
        .controller(slot, HostControllerFrame::new(), ms(50));
    rig.host.controller(slot, held, ms(51));
    rig.sample(ms(64));
    assert!(rig.p1().a().pressed() && rig.p1().left().pressed());
}

#[test]
fn disconnect_releases_held_buttons_first() {
    let mut rig = Rig::new(1);
    let slot = ControllerSlot::from_index(0);
    rig.host.connect_controller(slot, "Pad", ms(0));
    rig.host
        .controller(slot, pad(&[ControllerButton::South]), ms(1));
    rig.sample(ms(16));
    rig.host.disconnect_controller(slot, ms(20));
    rig.sample(ms(32));
    assert!(rig.p1().a().released());
    assert_eq!(
        rig.kinds(),
        vec![
            Any::Device(DeviceEventKind::ControllerButton {
                slot,
                button: ControllerButton::South,
                down: false
            }),
            Any::Device(DeviceEventKind::ControllerConnected {
                slot,
                connected: false
            }),
            player(PlayerId::P1, PlayerButton::A, false),
        ]
    );
    assert!(!rig.out.controllers().slot(slot).is_connected());
    assert_eq!(rig.out.controllers().slot(slot).name(), "");
}

#[test]
fn dropped_transitions_still_leave_correct_levels() {
    let mut rig = Rig::new(1);
    for index in 0..(MAX_PENDING as u64 + 10) {
        rig.host.key(KeyboardKey::KeyZ, index % 2 == 0, ms(index));
    }
    rig.host.key(KeyboardKey::KeyX, true, ms(999));
    rig.sample(ms(1000));
    assert!(rig.out.control_events_overflowed() && rig.out.device_events_overflowed());
    assert!(rig.p1().b().is_down(), "folded in at sample time");
    assert!(!rig.p1().a().is_down());

    rig.sample(ms(1016));
    assert!(!rig.out.control_events_overflowed() && !rig.out.device_events_overflowed());
}

#[test]
fn steady_state_sampling_does_not_allocate() {
    let config = InputConfig::default()
        .with_player_count(MAX_PLAYERS)
        .with_keyboard(KEYS)
        .validate()
        .unwrap();
    let mut host = HostInput::new(&config);
    let bindings = InputBindings::for_host_config(&config);
    let mut out = SampledInputs::empty_for_host_config(&config);
    let slot = ControllerSlot::from_index(MAX_CONTROLLERS - 1);
    host.connect_controller(slot, "Pad", ms(0));
    host.sample_into(ms(0), PointerInputSnapshot::default(), &bindings, &mut out);

    let allocations = crate::allocation_counter::count_allocations(|| {
        for frame in 1..32u64 {
            let down = frame % 2 == 0;
            host.key(KeyboardKey::KeyZ, down, ms(frame * 16));
            host.controller(
                slot,
                if down {
                    pad(&[ControllerButton::South])
                } else {
                    pad(&[])
                },
                ms(frame * 16 + 1),
            );
            host.sample_into(
                ms(frame * 16 + 8),
                PointerInputSnapshot::default(),
                &bindings,
                &mut out,
            );
        }
    });
    assert_eq!(allocations, 0);
}
