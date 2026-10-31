//! Focused checks for portable input snapshots and action resolution.
//!
//! These tests keep input-specific coverage near the input module while the
//! crate-level tests focus on cross-subsystem public contracts.

use super::*;

#[test]
fn button_state_tracks_down_pressed_released_edges() {
    let pressed = ButtonState::from_down_transition(false, true);
    assert!(pressed.is_down());
    assert!(pressed.pressed());
    assert!(!pressed.released());

    let held = ButtonState::from_down_transition(true, true);
    assert!(held.is_down());
    assert!(!held.pressed());
    assert!(!held.released());

    let released = ButtonState::from_down_transition(true, false);
    assert!(!released.is_down());
    assert!(!released.pressed());
    assert!(released.released());
}

#[test]
fn player_snapshot_covers_all_buttons() {
    let down = ButtonState::from_down_transition(false, true);
    for &button in PlayerButton::ALL {
        let snapshot = PlayerInputSnapshot::default().with_button_for_host(button, down);
        assert_eq!(snapshot.button(button), down);
    }

    let mut snapshot = PlayerInputSnapshot::default();
    snapshot.set_button_for_host(PlayerButton::A, down);
    snapshot.set_button_for_host(PlayerButton::B, down);
    snapshot.set_button_for_host(PlayerButton::C, down);
    snapshot.set_button_for_host(PlayerButton::X, down);
    snapshot.set_button_for_host(PlayerButton::Y, down);
    snapshot.set_button_for_host(PlayerButton::Z, down);
    snapshot.set_button_for_host(PlayerButton::Start, down);
    snapshot.set_button_for_host(PlayerButton::Select, down);
    assert!(snapshot.a().pressed());
    assert!(snapshot.b().pressed());
    assert!(snapshot.c().pressed());
    assert!(snapshot.x().pressed());
    assert!(snapshot.y().pressed());
    assert!(snapshot.z().pressed());
    assert!(snapshot.start().pressed());
    assert!(snapshot.select().pressed());
}

#[test]
fn player_id_constants_and_indexes_are_explicit() {
    assert_eq!(PlayerId::P1.index(), 0);
    assert_eq!(PlayerId::P2.index(), 1);
    assert_eq!(PlayerId::P3.index(), 2);
    assert_eq!(PlayerId::P4.index(), 3);
    assert_eq!(PlayerId::from_index(9).index(), 9);
}

#[test]
fn extreme_player_id_returns_diagnostic_without_overflow() {
    const ACTIONS: &[ActionBinding] = &[ActionBinding::player(
        "extreme",
        PlayerId::from_index(usize::MAX),
        PlayerButton::A,
    )];
    let error = InputConfig::default()
        .with_actions(ACTIONS)
        .validate()
        .unwrap_err();
    let message = format!("{error:#}");
    assert!(message.contains(&format!("zero-based index {}", usize::MAX)));
    assert!(message.contains("outside configured player count 1"));
    assert!(!message.contains("P0"));

    const ORDINARY: &[ActionBinding] =
        &[ActionBinding::player("p2", PlayerId::P2, PlayerButton::A)];
    let ordinary = InputConfig::default()
        .with_actions(ORDINARY)
        .validate()
        .unwrap_err();
    assert!(format!("{ordinary:#}").contains("player id P2 is outside configured player count 1"));
}

#[test]
fn input_config_defaults_and_bounds_player_count() {
    assert_eq!(InputConfig::default().player_count(), 1);
    assert_eq!(InputConfig::default().validate().unwrap().player_count(), 1);
    assert_eq!(
        InputConfig::default()
            .with_player_count(MAX_PLAYERS)
            .player_count(),
        MAX_PLAYERS
    );
}

#[test]
fn input_config_rejects_zero_players_on_validation() {
    let error = InputConfig::default()
        .with_player_count(0)
        .validate()
        .unwrap_err();
    assert!(error.to_string().contains("player count"));
}

#[test]
fn input_config_rejects_too_many_players_on_validation() {
    let error = InputConfig::default()
        .with_player_count(MAX_PLAYERS + 1)
        .validate()
        .unwrap_err();
    assert!(error.to_string().contains("player count"));
}

#[test]
fn default_input_snapshots_are_empty() {
    let input = SampledInputs::default();
    assert_eq!(input.players().len(), 1);
    assert!(!input.system().back().is_down());
    assert!(!input.players().p1().up().is_down());
    assert!(!input.pointer().is_inside());
    assert_eq!(input.pointer().position(), None);
    assert!(input.text().is_empty());
    assert!(!input.action("missing").is_down());
}

#[test]
fn configured_empty_inputs_have_declared_player_count() {
    let config = InputConfig::default()
        .with_player_count(3)
        .validate()
        .unwrap();
    let input = SampledInputs::empty_for_host_config(&config);
    assert_eq!(input.players().len(), 3);
    assert!(input.players().player(PlayerId::P3).is_some());
    assert!(input.players().player(PlayerId::P4).is_none());
}

#[test]
fn player_sets_are_bounded_by_configured_count() {
    let config = InputConfig::default()
        .with_player_count(2)
        .validate()
        .unwrap();
    let players = PlayerInputSet::empty_for_host_config(&config);
    assert!(players.player(PlayerId::P1).is_some());
    assert!(players.player(PlayerId::P2).is_some());
    assert!(players.player(PlayerId::P3).is_none());
    assert_eq!(
        players.iter().map(|(id, _)| id).collect::<Vec<_>>(),
        vec![PlayerId::P1, PlayerId::P2]
    );
}

#[test]
fn pointer_snapshot_clears_outside_position_and_delta() {
    let pointer = PointerInputSnapshot::from_state_for_host(
        false,
        Some(vec2(10.0, 20.0)),
        vec2(3.0, 4.0),
        ButtonState::from_down_transition(true, false),
    );
    assert!(!pointer.is_inside());
    assert_eq!(pointer.position(), None);
    assert_eq!(pointer.delta(), Vec2::ZERO);
    assert!(pointer.primary().released());
}

struct Sampler {
    host: host::input::HostInput,
    bindings: InputBindings,
}

impl Sampler {
    fn new(config: &ValidatedInputConfig) -> Self {
        Self {
            host: host::input::HostInput::new(config),
            bindings: InputBindings::for_host_config(config),
        }
    }

    fn sample(&mut self, time_ms: u64, inputs: &mut SampledInputs) {
        self.host.sample_into(
            std::time::Duration::from_millis(time_ms),
            PointerInputSnapshot::default(),
            &self.bindings,
            inputs,
        );
    }
}

#[test]
fn action_resolver_aggregates_controls_and_edges() {
    const KEYS: &[KeyboardBinding] = &[
        KeyboardBinding::player(KeyboardKey::KeyZ, PlayerId::P1, PlayerButton::A),
        KeyboardBinding::player(KeyboardKey::KeyX, PlayerId::P1, PlayerButton::B),
    ];
    const BINDINGS: &[ActionBinding] = &[
        ActionBinding::player("jump", PlayerId::P1, PlayerButton::A),
        ActionBinding::player("jump", PlayerId::P1, PlayerButton::B),
        ActionBinding::pointer("jump", PointerButton::Primary),
    ];

    let config = InputConfig::default()
        .with_keyboard(KEYS)
        .with_actions(BINDINGS)
        .validate()
        .unwrap();
    let mut sampler = Sampler::new(&config);
    let mut resolver = InputResolver::new(&config);
    let mut inputs = SampledInputs::empty_for_host_config(&config);
    let at = std::time::Duration::from_millis;

    sampler.host.key(KeyboardKey::KeyZ, true, at(1));
    sampler.sample(16, &mut inputs);
    resolver.resolve(&mut inputs);
    assert!(inputs.action("jump").is_down());
    assert!(inputs.action("jump").pressed());
    assert!(!inputs.action("missing").is_down());

    // A second control joining keeps the action held without a new press.
    sampler.host.key(KeyboardKey::KeyX, true, at(20));
    sampler.host.key(KeyboardKey::KeyZ, false, at(21));
    sampler.sample(32, &mut inputs);
    resolver.resolve(&mut inputs);
    assert!(inputs.action("jump").is_down());
    assert!(!inputs.action("jump").pressed());
    assert!(!inputs.action("jump").released());

    sampler.host.key(KeyboardKey::KeyX, false, at(40));
    sampler.sample(48, &mut inputs);
    resolver.resolve(&mut inputs);
    assert!(!inputs.action("jump").is_down());
    assert!(inputs.action("jump").released());

    // A tap between two frames reaches the action too.
    sampler.host.key(KeyboardKey::KeyZ, true, at(50));
    sampler.host.key(KeyboardKey::KeyZ, false, at(52));
    sampler.sample(64, &mut inputs);
    resolver.resolve(&mut inputs);
    let jump = inputs.action("jump");
    assert!(jump.pressed() && jump.released() && !jump.is_down());
}

#[test]
fn action_resolver_reuses_storage_after_warmup() {
    const BINDINGS: &[ActionBinding] = &[
        ActionBinding::player("p1_a", PlayerId::P1, PlayerButton::A),
        ActionBinding::player("p1_a", PlayerId::P1, PlayerButton::X),
        ActionBinding::player("p2_b", PlayerId::P2, PlayerButton::B),
        ActionBinding::player("p3_c", PlayerId::P3, PlayerButton::C),
        ActionBinding::player("p4_z", PlayerId::P4, PlayerButton::Z),
        ActionBinding::player(
            "p16_start",
            PlayerId::from_index(MAX_PLAYERS - 1),
            PlayerButton::Start,
        ),
        ActionBinding::pointer("pointer", PointerButton::Primary),
        ActionBinding::system("back", SystemButton::Back),
    ];
    const KEYS: &[KeyboardBinding] = &[KeyboardBinding::player(
        KeyboardKey::KeyZ,
        PlayerId::P1,
        PlayerButton::A,
    )];

    let config = InputConfig::default()
        .with_actions(BINDINGS)
        .with_keyboard(KEYS)
        .with_player_count(MAX_PLAYERS)
        .validate()
        .unwrap();
    let mut sampler = Sampler::new(&config);
    let mut resolver = InputResolver::new(&config);
    let mut inputs = SampledInputs::empty_for_host_config(&config);
    sampler
        .host
        .key(KeyboardKey::KeyZ, true, std::time::Duration::ZERO);
    sampler.sample(0, &mut inputs);
    resolver.resolve(&mut inputs);

    let allocations = crate::allocation_counter::count_allocations(|| {
        for frame in 1..17 {
            sampler.sample(frame * 16, &mut inputs);
            resolver.resolve(&mut inputs);
        }
    });

    assert_eq!(allocations, 0);
}

#[test]
fn keyboard_bindings_are_declared_and_validated() {
    const KEYS: &[KeyboardBinding] = &[
        KeyboardBinding::player(KeyboardKey::KeyA, PlayerId::P1, PlayerButton::A),
        KeyboardBinding::system(KeyboardKey::Escape, SystemButton::Back),
    ];

    let config = InputConfig::default()
        .with_keyboard(KEYS)
        .validate()
        .unwrap();
    assert_eq!(config.keyboard_bindings(), KEYS);
    assert_eq!(KeyboardKey::KeyA.index(), 4);
    assert_eq!(KeyboardKey::ALL.len(), KeyboardKey::COUNT);
}

#[test]
fn keyboard_keys_round_trip_through_their_w3c_codes() {
    for (index, key) in KeyboardKey::ALL.iter().enumerate() {
        assert_eq!(key.index(), index);
        assert_eq!(KeyboardKey::from_code(key.code()), Some(*key));
    }
    assert_eq!(
        KeyboardKey::ShiftRight.index(),
        44,
        "existing indices stay put"
    );
    assert_eq!(KeyboardKey::from_code("F12"), Some(KeyboardKey::F12));
    assert_eq!(
        KeyboardKey::from_code("NumpadEnter"),
        Some(KeyboardKey::NumpadEnter)
    );
    assert_eq!(KeyboardKey::Comma.code(), "Comma");
    assert_eq!(KeyboardKey::from_code("Fn"), None);
    assert!(KeyboardKey::COUNT > 100);
}

#[test]
fn out_of_range_keyboard_and_action_bindings_fail_validation() {
    const KEYS: &[KeyboardBinding] = &[KeyboardBinding::player(
        KeyboardKey::KeyA,
        PlayerId::P2,
        PlayerButton::A,
    )];
    const ACTIONS: &[ActionBinding] =
        &[ActionBinding::player("p2_a", PlayerId::P2, PlayerButton::A)];

    assert!(InputConfig::default()
        .with_keyboard(KEYS)
        .validate()
        .unwrap_err()
        .to_string()
        .contains("keyboard binding"));
    assert!(InputConfig::default()
        .with_actions(ACTIONS)
        .validate()
        .unwrap_err()
        .to_string()
        .contains("action binding"));
}

#[test]
fn binding_caps_fail_validation_at_one_over_max() {
    let too_many_keyboard =
        vec![
            KeyboardBinding::player(KeyboardKey::KeyA, PlayerId::P1, PlayerButton::A);
            MAX_KEYBOARD_BINDINGS + 1
        ];
    let too_many_actions =
        vec![ActionBinding::player("same", PlayerId::P1, PlayerButton::A); MAX_ACTION_BINDINGS + 1];
    let too_many_unique_actions: Vec<_> = (0..=MAX_ACTIONS)
        .map(|index| {
            ActionBinding::player(
                Box::leak(format!("action_{index}").into_boxed_str()),
                PlayerId::P1,
                PlayerButton::A,
            )
        })
        .collect();

    assert!(InputConfig::default()
        .with_keyboard(Box::leak(too_many_keyboard.into_boxed_slice()))
        .validate()
        .is_err());
    assert!(InputConfig::default()
        .with_actions(Box::leak(too_many_actions.into_boxed_slice()))
        .validate()
        .is_err());
    assert!(InputConfig::default()
        .with_actions(Box::leak(too_many_unique_actions.into_boxed_slice()))
        .validate()
        .is_err());
}
