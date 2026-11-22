//! Wasm input sampler tests grouped by browser input source.

use super::*;
use engine_core::{
    uvec2, vec2, ActionBinding, InputConfig, InputResolver, KeyboardBinding, PlayerButton,
    PlayerId, SystemButton, Vec2, MAX_PLAYERS,
};

/// Test shorthand: unmodified key events at time zero.
impl BrowserInputState {
    fn handle_key_down(&mut self, key: KeyboardKey, repeat: bool) -> bool {
        self.handle_key(key, true, repeat, false, Duration::ZERO)
    }

    fn handle_key_up(&mut self, key: KeyboardKey) -> bool {
        self.handle_key(key, false, false, false, Duration::ZERO)
    }
}

const FIGHTER_KEYS: &[KeyboardBinding] = &[
    KeyboardBinding::player(KeyboardKey::ArrowUp, PlayerId::P1, PlayerButton::Up),
    KeyboardBinding::player(KeyboardKey::ArrowDown, PlayerId::P1, PlayerButton::Down),
    KeyboardBinding::player(KeyboardKey::ArrowLeft, PlayerId::P1, PlayerButton::Left),
    KeyboardBinding::player(KeyboardKey::ArrowRight, PlayerId::P1, PlayerButton::Right),
    KeyboardBinding::player(KeyboardKey::KeyA, PlayerId::P1, PlayerButton::A),
    KeyboardBinding::player(KeyboardKey::KeyS, PlayerId::P1, PlayerButton::B),
    KeyboardBinding::player(KeyboardKey::KeyD, PlayerId::P1, PlayerButton::C),
    KeyboardBinding::player(KeyboardKey::KeyZ, PlayerId::P1, PlayerButton::X),
    KeyboardBinding::player(KeyboardKey::KeyX, PlayerId::P1, PlayerButton::Y),
    KeyboardBinding::player(KeyboardKey::KeyC, PlayerId::P1, PlayerButton::Z),
    KeyboardBinding::player(KeyboardKey::Enter, PlayerId::P1, PlayerButton::Start),
    KeyboardBinding::player(KeyboardKey::ShiftLeft, PlayerId::P1, PlayerButton::Select),
    KeyboardBinding::player(KeyboardKey::ShiftRight, PlayerId::P1, PlayerButton::Select),
    KeyboardBinding::system(KeyboardKey::Escape, SystemButton::Back),
];

fn fighter_config() -> ValidatedInputConfig {
    InputConfig::default()
        .with_keyboard(FIGHTER_KEYS)
        .validate()
        .unwrap()
}

mod keyboard {
    use super::*;

    #[test]
    fn control_edges_fire_once_for_held_key() {
        let config = fighter_config();
        let mut state = BrowserInputState::new(&config);
        let key = keyboard_key_from_code("KeyA").expect("A mapping");
        assert!(state.handle_key_down(key, false));

        let first = state.sample();
        assert!(first.players().p1().a().is_down());
        assert!(first.players().p1().a().pressed());

        assert!(state.handle_key_down(key, true));
        let held = state.sample();
        assert!(held.players().p1().a().is_down());
        assert!(!held.players().p1().a().pressed());

        assert!(state.handle_key_up(key));
        let released = state.sample();
        assert!(!released.players().p1().a().is_down());
        assert!(released.players().p1().a().released());
    }

    #[test]
    fn key_mapping_recognizes_physical_codes() {
        assert_eq!(
            keyboard_key_from_code("ArrowLeft"),
            Some(KeyboardKey::ArrowLeft)
        );
        assert_eq!(keyboard_key_from_code("Enter"), Some(KeyboardKey::Enter));
        assert_eq!(keyboard_key_from_code("Escape"), Some(KeyboardKey::Escape));
        assert_eq!(keyboard_key_from_code("Bogus"), None);
    }

    #[test]
    fn six_button_layout_maps_player_one() {
        let cases = [
            ("ArrowUp", PlayerButton::Up),
            ("ArrowDown", PlayerButton::Down),
            ("ArrowLeft", PlayerButton::Left),
            ("ArrowRight", PlayerButton::Right),
            ("KeyA", PlayerButton::A),
            ("KeyS", PlayerButton::B),
            ("KeyD", PlayerButton::C),
            ("KeyZ", PlayerButton::X),
            ("KeyX", PlayerButton::Y),
            ("KeyC", PlayerButton::Z),
            ("Enter", PlayerButton::Start),
            ("ShiftLeft", PlayerButton::Select),
            ("ShiftRight", PlayerButton::Select),
        ];

        for (code, button) in cases {
            let config = fighter_config();
            let mut state = BrowserInputState::new(&config);
            state.handle_key_down(keyboard_key_from_code(code).unwrap(), false);
            assert!(state.sample().players().p1().button(button).pressed());
        }
    }

    #[test]
    fn unbound_keys_are_raw_only() {
        let config = InputConfig::default().validate().unwrap();
        let mut state = BrowserInputState::new(&config);

        state.handle_key_down(KeyboardKey::KeyA, false);
        let sample = state.sample();
        assert!(!sample.players().p1().a().is_down());
        assert!(sample.keyboard().key(KeyboardKey::KeyA).pressed());
    }

    #[test]
    fn page_keeps_browser_shortcuts_tab_and_function_keys() {
        let config = fighter_config();
        let mut state = BrowserInputState::new(&config);
        let time = Duration::ZERO;
        // Unbound keys: kept unless modified, Tab, or F1-F12.
        assert!(state.handle_key(KeyboardKey::Space, true, false, false, time));
        assert!(!state.handle_key(KeyboardKey::KeyT, true, false, true, time));
        assert!(!state.handle_key(KeyboardKey::Tab, true, false, false, time));
        assert!(!state.handle_key(KeyboardKey::F5, true, false, false, time));
        // Bound keys are always kept, even with a modifier held.
        assert!(state.handle_key(KeyboardKey::KeyA, true, false, true, time));
        assert!(state.sample().keyboard().key(KeyboardKey::KeyT).is_down());
    }

    #[test]
    fn runtime_bindings_change_which_keys_drive_players() {
        let config = fighter_config();
        let mut state = BrowserInputState::new(&config);
        let mut inputs = SampledInputs::empty_for_host_config(&config);
        let mut bindings = InputBindings::for_host_config(&config);
        bindings
            .set_keyboard(&[KeyboardBinding::player(
                KeyboardKey::KeyQ,
                PlayerId::P1,
                PlayerButton::A,
            )])
            .unwrap();
        state.sample_into(&bindings, &mut inputs);
        assert!(state.handle_key_down(KeyboardKey::KeyQ, false));
        state.handle_key_down(KeyboardKey::KeyA, false);
        state.sample_into(&bindings, &mut inputs);
        assert!(inputs.players().p1().a().pressed());
        state.handle_key_up(KeyboardKey::KeyQ);
        state.sample_into(&bindings, &mut inputs);
        assert!(!inputs.players().p1().a().is_down(), "A is no longer bound");
    }

    #[test]
    fn tap_between_frames_reaches_the_player() {
        let config = fighter_config();
        let mut state = BrowserInputState::new(&config);
        state.handle_key(
            KeyboardKey::KeyA,
            true,
            false,
            false,
            Duration::from_millis(3),
        );
        state.handle_key(
            KeyboardKey::KeyA,
            false,
            false,
            false,
            Duration::from_millis(9),
        );
        let sample = state.sample();
        let a = sample.players().p1().a();
        assert!(a.pressed() && a.released() && !a.is_down());
        assert_eq!(sample.control_events().len(), 2);
        assert_eq!(sample.device_events().len(), 2);
    }

    #[test]
    fn both_shift_keys_do_not_release_select_early() {
        let config = fighter_config();
        let mut state = BrowserInputState::new(&config);
        state.handle_key_down(KeyboardKey::ShiftLeft, false);
        state.handle_key_down(KeyboardKey::ShiftRight, false);
        assert!(state.sample().players().p1().select().pressed());

        state.handle_key_up(KeyboardKey::ShiftLeft);
        let still_down = state.sample();
        assert!(still_down.players().p1().select().is_down());
        assert!(!still_down.players().p1().select().released());

        state.handle_key_up(KeyboardKey::ShiftRight);
        assert!(state.sample().players().p1().select().released());
    }

    #[test]
    fn configured_extra_players_are_default_empty() {
        let config = InputConfig::default()
            .with_keyboard(FIGHTER_KEYS)
            .with_player_count(3)
            .validate()
            .unwrap();
        let mut state = BrowserInputState::new(&config);
        state.handle_key_down(KeyboardKey::KeyA, false);
        let sample = state.sample();
        assert_eq!(sample.players().len(), 3);
        assert!(sample.players().player(PlayerId::P1).unwrap().a().pressed());
        assert!(!sample.players().player(PlayerId::P2).unwrap().a().is_down());
        assert!(!sample.players().player(PlayerId::P3).unwrap().a().is_down());
    }
}

mod pointer {
    use super::*;

    #[test]
    fn primary_sample_clears_on_cancelled_state() {
        let mut state = BrowserInputState {
            active_pointer_id: Some(7),
            pointer_down: true,
            pointer_inside: true,
            pointer_position: Some(vec2(32.0, 48.0)),
            ..BrowserInputState::default()
        };

        let pressed = state.sample();
        assert_eq!(pressed.pointer().position(), Some(vec2(32.0, 48.0)));
        assert!(pressed.pointer().primary().pressed());

        state.active_pointer_id = None;
        state.pointer_down = false;
        state.pointer_inside = false;
        state.pointer_position = None;
        let cancelled = state.sample();
        assert_eq!(cancelled.pointer().position(), None);
        assert!(cancelled.pointer().primary().released());
    }

    #[test]
    fn press_started_in_bar_is_suppressed_until_release() {
        let mut state = BrowserInputState::default();
        state.active_pointer_id = Some(7);
        state.set_pointer_position(None);
        state.pointer_down = state.pointer_inside;

        let bar_press = state.sample();
        assert!(!bar_press.pointer().is_inside());
        assert!(!bar_press.pointer().primary().is_down());
        assert!(!bar_press.pointer().primary().pressed());

        state.set_pointer_position(Some(vec2(16.0, 24.0)));
        let moved_into_content = state.sample();
        assert!(moved_into_content.pointer().is_inside());
        assert_eq!(
            moved_into_content.pointer().position(),
            Some(vec2(16.0, 24.0))
        );
        assert!(!moved_into_content.pointer().primary().is_down());
        assert!(!moved_into_content.pointer().primary().pressed());

        state.active_pointer_id = None;
        state.pointer_down = false;
        let released = state.sample();
        assert!(!released.pointer().primary().released());
    }

    #[test]
    fn content_started_press_releases_after_dragging_into_bar() {
        let mut state = BrowserInputState::default();
        state.active_pointer_id = Some(7);
        state.set_pointer_position(Some(vec2(32.0, 48.0)));
        state.pointer_down = state.pointer_inside;

        let pressed = state.sample();
        assert!(pressed.pointer().is_inside());
        assert!(pressed.pointer().primary().pressed());

        state.set_pointer_position(None);
        let dragged_to_bar = state.sample();
        assert!(!dragged_to_bar.pointer().is_inside());
        assert_eq!(dragged_to_bar.pointer().position(), None);
        assert_eq!(dragged_to_bar.pointer().delta(), Vec2::ZERO);
        assert!(dragged_to_bar.pointer().primary().is_down());

        state.active_pointer_id = None;
        state.pointer_down = false;
        let released = state.sample();
        assert!(!released.pointer().is_inside());
        assert!(released.pointer().primary().released());
    }

    #[test]
    fn raw_position_reprojects_after_viewport_change_without_pointermove() {
        let mut state = BrowserInputState::with_viewport(
            &engine_core::InputConfig::default().validate().unwrap(),
            ViewportConfig::letterbox(uvec2(320, 240)),
        );
        state.set_pointer_context(PointerProjectionContext {
            presentation_position: vec2(50.0, 300.0),
            output_snapshot: CanvasOutputSnapshot {
                presentation_rect: PresentationRect {
                    origin_presentation: Vec2::ZERO,
                    size_presentation: vec2(1000.0, 600.0),
                },
                physical_output_size: uvec2(1000, 600),
            },
        });

        let letterboxed = state.sample();
        assert!(!letterboxed.pointer().is_inside());
        assert_eq!(letterboxed.pointer().position(), None);

        state.set_viewport(ViewportConfig::stretch(uvec2(320, 240)));
        let stretched = state.sample();
        assert!(stretched.pointer().is_inside());
        assert_eq!(stretched.pointer().position(), Some(vec2(16.0, 120.0)));
    }

    #[test]
    fn raw_position_reprojects_after_output_snapshot_change_without_pointermove() {
        let mut state = BrowserInputState::with_viewport(
            &engine_core::InputConfig::default().validate().unwrap(),
            ViewportConfig::letterbox(uvec2(320, 240)),
        );
        state.set_pointer_context(PointerProjectionContext {
            presentation_position: vec2(510.0, 320.0),
            output_snapshot: CanvasOutputSnapshot {
                presentation_rect: PresentationRect {
                    origin_presentation: vec2(10.0, 20.0),
                    size_presentation: vec2(1000.0, 600.0),
                },
                physical_output_size: uvec2(1000, 600),
            },
        });
        assert_eq!(
            state.sample().pointer().position(),
            Some(vec2(160.0, 120.0))
        );

        state.set_output_snapshot(CanvasOutputSnapshot {
            presentation_rect: PresentationRect {
                origin_presentation: vec2(10.0, 20.0),
                size_presentation: vec2(1000.0, 600.0),
            },
            physical_output_size: uvec2(2000, 1200),
        });

        assert_eq!(
            state.sample().pointer().position(),
            Some(vec2(160.0, 120.0))
        );
    }
}

mod lifecycle {
    use super::*;

    #[test]
    fn invalidated_held_inputs_emit_one_release_edge() {
        let config = fighter_config();
        let mut state = BrowserInputState::new(&config);
        state.handle_key_down(KeyboardKey::KeyA, false);
        state.handle_key_down(KeyboardKey::Enter, false);
        state.pointer_down = true;
        state.pointer_inside = true;
        state.pointer_position = Some(vec2(10.0, 20.0));
        let pressed = state.sample();
        assert!(pressed.players().p1().a().pressed());
        assert!(pressed.players().p1().start().pressed());
        assert!(pressed.pointer().primary().pressed());

        state.invalidate_held_inputs();
        let released = state.sample();
        assert!(released.players().p1().a().released());
        assert!(released.players().p1().start().released());
        assert!(released.pointer().primary().released());

        let idle = state.sample();
        assert!(!idle.players().p1().a().released());
        assert!(!idle.players().p1().start().released());
        assert!(!idle.pointer().primary().released());
    }
}

mod gamepad {
    use super::*;
    use browser_system::DesktopSystem;

    fn desktop(system: DesktopSystem) -> BrowserSystem {
        BrowserSystem::Desktop(system)
    }

    /// What Chrome 102 on Android 9 was seen to give a pad it has no mapping
    /// for: the standard layout's 17 buttons and 4 axes.
    const PHONE_PAD_BUTTONS: usize = 17;
    const PHONE_PAD_AXES: usize = 4;

    #[test]
    fn connection_events_are_registered_for_browser_activation() {
        assert_eq!(
            GAMEPAD_CONNECTION_EVENTS,
            ["gamepadconnected", "gamepaddisconnected"]
        );
    }

    #[test]
    fn pads_are_polled_every_frame_only_while_one_is_connected() {
        let at = Duration::from_millis;
        let config = fighter_config();
        let mut state = BrowserInputState::new(&config);
        assert!(state.gamepad_poll_due(at(0)), "the first frame polls");
        state.sample_with_synthetic_gamepads(&[]);
        assert!(!state.gamepad_poll_due(at(16)));

        // A connection event, for a slot the host reads or not, polls the
        // next frame, which finds the pad.
        state.gamepad_connection_event(Some(0), true);
        assert!(state.gamepad_poll_due(at(32)));
        state.sample_with_synthetic_gamepads(&[Some(SyntheticGamepad::standard())]);
        assert!(state.gamepad_poll_due(at(48)));
        assert!(state.gamepad_poll_due(at(64)));

        // A disconnection is seen by the poll the connected pad keeps
        // making; then the polls stop.
        state.gamepad_connection_event(Some(0), false);
        assert!(state.gamepad_poll_due(at(80)));
        state.sample_with_synthetic_gamepads(&[]);
        assert!(!state.gamepad_poll_due(at(96)));

        // An event without a pad still polls.
        state.gamepad_connection_event(None, true);
        assert!(state.gamepad_poll_due(at(112)));
        // And with no event, the fallback poll comes half a second on.
        assert!(!state.gamepad_poll_due(at(128)));
        assert!(state.gamepad_poll_due(at(612)));
    }

    #[test]
    fn a_connection_event_still_marks_the_slot_for_the_next_poll() {
        let config = fighter_config();
        let mut state = BrowserInputState::new(&config);
        let pad = SyntheticGamepad::standard().with_id("pad one");
        state.sample_with_synthetic_gamepads(&[Some(pad)]);
        // Replugged between two polls: the slot's connection ends and a
        // new one begins, as when the events went straight to the layouts.
        state.gamepad_connection_event(Some(0), false);
        state.gamepad_connection_event(Some(0), true);
        state.sample_with_synthetic_gamepads(&[Some(pad)]);
        assert_eq!(state.gamepad_diagnostics.reading_messages(), 2);
    }

    #[test]
    fn browser_standard_extra_buttons_and_right_stick_are_raw() {
        let config = fighter_config();
        let mut state = BrowserInputState::new(&config);
        let sample = state.sample_with_synthetic_gamepads(&[Some(
            SyntheticGamepad::standard()
                .with_button(6, true)
                .with_button(11, true)
                .with_axis(2, 0.5)
                .with_axis(3, -0.25),
        )]);
        let pad = sample
            .controllers()
            .slot(engine_core::ControllerSlot::from_index(0));
        assert!(pad.is_connected());
        assert!(pad
            .button(engine_core::ControllerButton::LeftTrigger)
            .pressed());
        assert!(pad
            .button(engine_core::ControllerButton::RightStick)
            .pressed());
        assert_eq!(pad.axis(engine_core::ControllerAxis::RightX), 0.5);
        assert_eq!(pad.axis(engine_core::ControllerAxis::RightY), -0.25);
        for &button in PlayerButton::ALL {
            assert!(
                !sample.players().p1().button(button).is_down(),
                "{button:?}"
            );
        }
    }

    #[test]
    fn browser_standard_button_indices_map_to_player_buttons() {
        let cases = [
            (0, PlayerButton::A),
            (1, PlayerButton::B),
            (2, PlayerButton::X),
            (3, PlayerButton::Y),
            (4, PlayerButton::C),
            (5, PlayerButton::Z),
            (8, PlayerButton::Select),
            (9, PlayerButton::Start),
            (12, PlayerButton::Up),
            (13, PlayerButton::Down),
            (14, PlayerButton::Left),
            (15, PlayerButton::Right),
        ];

        for (button_index, player_button) in cases {
            let config = fighter_config();
            let mut state = BrowserInputState::new(&config);
            let sample = state.sample_with_synthetic_gamepads(&[Some(
                SyntheticGamepad::standard().with_button(button_index, true),
            )]);
            assert!(sample.players().p1().button(player_button).pressed());
        }
    }

    #[test]
    fn browser_standard_left_stick_maps_directions() {
        let config = fighter_config();
        let mut state = BrowserInputState::new(&config);
        let sample = state.sample_with_synthetic_gamepads(&[Some(
            SyntheticGamepad::standard()
                .with_axis(0, -0.8)
                .with_axis(1, 0.8),
        )]);
        assert!(sample.players().p1().left().pressed());
        assert!(sample.players().p1().down().pressed());
    }

    #[test]
    fn sparse_non_standard_and_excess_slots_do_not_compact() {
        let config = InputConfig::default()
            .with_player_count(2)
            .validate()
            .unwrap();
        let mut state = BrowserInputState::new(&config);
        let sample = state.sample_with_synthetic_gamepads(&[
            None,
            Some(SyntheticGamepad::standard().with_button(0, true)),
            Some(SyntheticGamepad::standard().with_button(1, true)),
        ]);
        assert!(!sample.players().p1().a().is_down());
        assert!(sample.players().p2().unwrap().a().pressed());
        assert!(!sample.players().p2().unwrap().b().is_down());

        let sample = state.sample_with_synthetic_gamepads(&[
            Some(SyntheticGamepad::non_standard().with_button(1, true)),
            None,
        ]);
        assert!(
            sample.players().p1().a().pressed(),
            "connected, generic layout"
        );
        assert!(!sample.players().p2().unwrap().a().is_down(), "slot 1 left");
        assert!(state.gamepad_diagnostics.non_standard_logged());
    }

    #[test]
    fn a_pad_without_the_standard_mapping_reads_with_the_generic_layout() {
        /// Chromium's released hat value, above 1.
        const RELEASED_HAT: f32 = 9.0 / 7.0;
        /// The hat pressed right: its third step from up.
        const HAT_RIGHT: f32 = -1.0 + 2.0 * 2.0 / 7.0;
        let config = fighter_config();
        let mut state = BrowserInputState::new(&config);
        let arcade_stick = SyntheticGamepad::non_standard().with_axis(9, RELEASED_HAT);
        let sample = state.sample_with_synthetic_gamepads(&[Some(arcade_stick)]);
        let pad = sample
            .controllers()
            .slot(engine_core::ControllerSlot::from_index(0));
        assert!(pad.is_connected());

        // Cross (button 1) is South, Square (button 0) West, as most such
        // pads number them.
        let sample = state.sample_with_synthetic_gamepads(&[Some(
            arcade_stick
                .with_button(0, true)
                .with_button(1, true)
                .with_axis(9, HAT_RIGHT),
        )]);
        let pad = sample
            .controllers()
            .slot(engine_core::ControllerSlot::from_index(0));
        assert!(pad.button(engine_core::ControllerButton::South).pressed());
        assert!(pad.button(engine_core::ControllerButton::West).pressed());
        assert!(pad
            .button(engine_core::ControllerButton::DpadRight)
            .pressed());
        assert!(
            sample.players().p1().right().pressed(),
            "the hat moves the player"
        );
        assert!(sample.players().p1().a().pressed());

        // Unplugged, then another pad in the slot: it learns its own hats.
        state.sample_with_synthetic_gamepads(&[]);
        let sample = state.sample_with_synthetic_gamepads(&[Some(
            SyntheticGamepad::non_standard().with_axis(9, HAT_RIGHT),
        )]);
        assert!(!sample.players().p1().right().is_down());
    }

    #[test]
    fn a_known_pad_reads_with_its_layout() {
        // The Sega 6-button pad as Chromium names it on Linux. Its SDL
        // layout has A (South) on button 2 and B (East) on button 1, the
        // other way round from the generic layout.
        const SEGA_PAD: &str = "6B controller (Vendor: 0ca3 Product: 0024)";
        let config = fighter_config();
        let mut state = BrowserInputState::new(&config);
        state
            .gamepad_layouts
            .set_system_for_test(desktop(DesktopSystem::Linux));
        let pad = SyntheticGamepad::non_standard().with_id(SEGA_PAD);
        let sample = state.sample_with_synthetic_gamepads(&[Some(pad.with_button(2, true))]);
        let slot = sample
            .controllers()
            .slot(engine_core::ControllerSlot::from_index(0));
        assert!(slot.button(engine_core::ControllerButton::South).pressed());
        assert!(!slot.button(engine_core::ControllerButton::East).is_down());
        assert!(sample.players().p1().a().pressed());

        let sample = state.sample_with_synthetic_gamepads(&[Some(pad.with_button(1, true))]);
        assert!(sample.players().p1().b().pressed());
        assert!(sample.players().p1().a().released());
        assert_eq!(state.gamepad_diagnostics.reading_messages(), 1);
        assert!(!state.gamepad_diagnostics.non_standard_logged());
    }

    #[test]
    fn a_pad_replaced_between_polls_is_settled_again() {
        const SEGA_PAD: &str = "6B controller (Vendor: 0ca3 Product: 0024)";
        let config = fighter_config();
        let mut state = BrowserInputState::new(&config);
        state
            .gamepad_layouts
            .set_system_for_test(desktop(DesktopSystem::Linux));
        let known = SyntheticGamepad::non_standard().with_id(SEGA_PAD);
        state.sample_with_synthetic_gamepads(&[Some(known)]);

        // The pad leaves and a standard pad takes slot 0 with no poll
        // between; only the connection events say so.
        state.gamepad_layouts.pad_disconnected(0);
        state.gamepad_layouts.pad_connected(0);
        let standard = SyntheticGamepad::standard().with_button(0, true);
        let sample = state.sample_with_synthetic_gamepads(&[Some(standard)]);
        let slot = sample
            .controllers()
            .slot(engine_core::ControllerSlot::from_index(0));
        assert!(slot.button(engine_core::ControllerButton::South).pressed());
        assert!(!slot.button(engine_core::ControllerButton::North).is_down());
        assert!(sample.players().p1().a().pressed());
        assert_eq!(state.gamepad_diagnostics.reading_messages(), 2);

        // An event for the same pad (a late `gamepadconnected`) changes
        // nothing: no new connection, and the button stays held.
        state.gamepad_layouts.pad_connected(0);
        let sample = state.sample_with_synthetic_gamepads(&[Some(standard)]);
        assert!(sample.players().p1().a().is_down());
        assert!(!sample.players().p1().a().pressed());
        assert_eq!(state.gamepad_diagnostics.reading_messages(), 2);
    }

    #[test]
    fn a_pad_replugged_between_polls_is_a_new_connection() {
        /// Chromium's released hat value, and the hat pressed right.
        const RELEASED_HAT: f32 = 9.0 / 7.0;
        const HAT_RIGHT: f32 = -1.0 + 2.0 * 2.0 / 7.0;
        let config = fighter_config();
        let mut state = BrowserInputState::new(&config);
        let pad = SyntheticGamepad::non_standard()
            .with_id("USB Gamepad (Vendor: ffff Product: fffe)")
            .with_button(1, true);
        let sample = state.sample_with_synthetic_gamepads(&[Some(pad.with_axis(9, RELEASED_HAT))]);
        assert!(sample.players().p1().a().pressed(), "South held");

        // Unplugged and another pad of the same model plugged in, South
        // held throughout, with no poll between.
        state.gamepad_layouts.pad_disconnected(0);
        state.gamepad_layouts.pad_connected(0);
        let sample = state.sample_with_synthetic_gamepads(&[Some(pad.with_axis(9, HAT_RIGHT))]);
        let a = sample.players().p1().a();
        assert!(a.released() && a.pressed() && a.is_down(), "{a:?}");
        assert!(
            !sample.players().p1().right().is_down(),
            "the new pad's hat isn't known yet"
        );
        assert_eq!(state.gamepad_diagnostics.reading_messages(), 2);
    }

    #[test]
    fn a_windows_pad_whose_entries_disagree_keeps_the_generic_layout() {
        // SDL_GameControllerDB and SDL's list map `0e8f:3013` on Windows as
        // two different devices, so the table leaves it out.
        let config = fighter_config();
        let mut state = BrowserInputState::new(&config);
        state
            .gamepad_layouts
            .set_system_for_test(desktop(DesktopSystem::Windows));
        let pad = SyntheticGamepad::non_standard()
            .with_id("USB Gamepad (Vendor: 0e8f Product: 3013)")
            .with_button(8, true);
        let sample = state.sample_with_synthetic_gamepads(&[Some(pad)]);
        let slot = sample
            .controllers()
            .slot(engine_core::ControllerSlot::from_index(0));
        assert!(slot.button(engine_core::ControllerButton::Select).pressed());
        assert!(!slot
            .button(engine_core::ControllerButton::LeftTrigger)
            .is_down());
        assert!(state.gamepad_diagnostics.non_standard_logged());
    }

    #[test]
    fn a_pad_missing_from_the_table_keeps_the_generic_layout() {
        let config = fighter_config();
        let mut state = BrowserInputState::new(&config);
        state
            .gamepad_layouts
            .set_system_for_test(desktop(DesktopSystem::Linux));
        let pad = SyntheticGamepad::non_standard()
            .with_id("Unknown pad (Vendor: ffff Product: fffe)")
            .with_button(1, true);
        let sample = state.sample_with_synthetic_gamepads(&[Some(pad)]);
        assert!(sample.players().p1().a().pressed(), "button 1 is South");
        assert!(state.gamepad_diagnostics.non_standard_logged());
    }

    #[test]
    fn an_android_pad_without_the_standard_mapping_reads_in_the_standard_order() {
        // A pad Chromium on Android has not checked by hand, as Chrome 102
        // on Android 9 was seen to hand it over: no `STANDARD GAMEPAD` in
        // its id and an empty `mapping`, yet A, B, X and Y on buttons 0 to
        // 3 and the D-pad on 12 to 15, as in the standard layout. The
        // generic layout read its B as South and no D-pad.
        const PHONE_PAD: &str = "GameSir-X5 Lite (Vendor: 3537 Product: 1116)";
        const BUTTONS: [(usize, engine_core::ControllerButton); 16] = [
            (0, engine_core::ControllerButton::South),
            (1, engine_core::ControllerButton::East),
            (2, engine_core::ControllerButton::West),
            (3, engine_core::ControllerButton::North),
            (4, engine_core::ControllerButton::LeftShoulder),
            (5, engine_core::ControllerButton::RightShoulder),
            (6, engine_core::ControllerButton::LeftTrigger),
            (7, engine_core::ControllerButton::RightTrigger),
            (8, engine_core::ControllerButton::Select),
            (9, engine_core::ControllerButton::Start),
            (10, engine_core::ControllerButton::LeftStick),
            (11, engine_core::ControllerButton::RightStick),
            (12, engine_core::ControllerButton::DpadUp),
            (13, engine_core::ControllerButton::DpadDown),
            (14, engine_core::ControllerButton::DpadLeft),
            (15, engine_core::ControllerButton::DpadRight),
        ];
        let config = fighter_config();
        let mut state = BrowserInputState::new(&config);
        state
            .gamepad_layouts
            .set_system_for_test(BrowserSystem::Android);
        let pad = SyntheticGamepad::non_standard()
            .with_id(PHONE_PAD)
            .with_shape(PHONE_PAD_BUTTONS, PHONE_PAD_AXES);
        let slot_zero = engine_core::ControllerSlot::from_index(0);
        for (index, button) in BUTTONS {
            state.sample_with_synthetic_gamepads(&[Some(pad)]);
            let sample =
                state.sample_with_synthetic_gamepads(&[Some(pad.with_button(index, true))]);
            let slot = sample.controllers().slot(slot_zero);
            assert!(slot.button(button).pressed(), "button {index}: {button:?}");
            let down = engine_core::ControllerButton::ALL
                .iter()
                .filter(|other| slot.button(**other).is_down());
            assert_eq!(down.count(), 1, "button {index} presses nothing else");
        }

        state.sample_with_synthetic_gamepads(&[Some(pad)]);
        let sample = state.sample_with_synthetic_gamepads(&[Some(
            pad.with_button(0, true)
                .with_button(13, true)
                .with_axis(2, 0.5)
                .with_axis(3, -0.25),
        )]);
        assert!(sample.players().p1().a().pressed(), "A confirms");
        assert!(!sample.players().p1().x().is_down());
        assert!(sample.players().p1().down().pressed(), "the D-pad moves");
        let slot = sample.controllers().slot(slot_zero);
        assert_eq!(slot.axis(engine_core::ControllerAxis::RightX), 0.5);
        assert_eq!(slot.axis(engine_core::ControllerAxis::RightY), -0.25);
        assert_eq!(state.gamepad_diagnostics.reading_messages(), 1);
        assert!(!state.gamepad_diagnostics.non_standard_logged());
    }

    #[test]
    fn a_raw_pad_behind_an_android_user_agent_keeps_the_generic_layout() {
        // A desktop browser told to call itself Android (a device emulator,
        // an extension) still hands a DirectInput pad over its own way:
        // twelve buttons with South on button 1, and a hat on its tenth
        // axis. That is not the shape of Android's arrays, so the pad reads
        // as it did before Android had a reading of its own.
        const RELEASED_HAT: f32 = 9.0 / 7.0;
        const HAT_RIGHT: f32 = -1.0 + 2.0 * 2.0 / 7.0;
        let config = fighter_config();
        let mut state = BrowserInputState::new(&config);
        state
            .gamepad_layouts
            .set_system_for_test(BrowserSystem::Android);
        let pad = SyntheticGamepad::non_standard()
            .with_id("USB Gamepad (Vendor: ffff Product: fffe)")
            .with_shape(12, 10);
        state.sample_with_synthetic_gamepads(&[Some(pad.with_axis(9, RELEASED_HAT))]);
        let sample = state.sample_with_synthetic_gamepads(&[Some(
            pad.with_button(1, true).with_axis(9, HAT_RIGHT),
        )]);
        let slot = sample
            .controllers()
            .slot(engine_core::ControllerSlot::from_index(0));
        assert!(slot.button(engine_core::ControllerButton::South).pressed());
        assert!(!slot.button(engine_core::ControllerButton::East).is_down());
        assert!(slot
            .button(engine_core::ControllerButton::DpadRight)
            .pressed());
        assert!(sample.players().p1().a().pressed(), "button 1 confirms");
        assert!(sample.players().p1().right().pressed(), "the hat moves");
        assert!(state.gamepad_diagnostics.non_standard_logged());
    }

    #[test]
    fn only_the_shape_of_androids_arrays_reads_in_the_standard_order() {
        // Buttons, axes, and whether button 0 is South (the standard order)
        // or West (the generic layout).
        let cases = [
            (17, 4, true),
            (16, 4, true),
            (17, 6, true),
            (16, 10, true),
            (15, 4, false),
            (12, 4, false),
            (17, 3, false),
            (17, 2, false),
        ];
        for (buttons, axes, standard_order) in cases {
            let config = fighter_config();
            let mut state = BrowserInputState::new(&config);
            state
                .gamepad_layouts
                .set_system_for_test(BrowserSystem::Android);
            let pad = SyntheticGamepad::non_standard()
                .with_id("Pad (Vendor: ffff Product: fffe)")
                .with_shape(buttons, axes)
                .with_button(0, true);
            let sample = state.sample_with_synthetic_gamepads(&[Some(pad)]);
            let slot = sample
                .controllers()
                .slot(engine_core::ControllerSlot::from_index(0));
            let expected = if standard_order {
                engine_core::ControllerButton::South
            } else {
                engine_core::ControllerButton::West
            };
            assert!(
                slot.button(expected).pressed(),
                "{buttons} buttons, {axes} axes"
            );
            assert_eq!(
                state.gamepad_diagnostics.non_standard_logged(),
                !standard_order,
                "{buttons} buttons, {axes} axes"
            );
        }
    }

    #[test]
    fn android_uses_no_desktop_table() {
        // The Sega pad's Linux layout has South on button 2; on Android the
        // browser has already put it on button 0.
        const SEGA_PAD: &str = "6B controller (Vendor: 0ca3 Product: 0024)";
        let config = fighter_config();
        let mut state = BrowserInputState::new(&config);
        state
            .gamepad_layouts
            .set_system_for_test(BrowserSystem::Android);
        let pad = SyntheticGamepad::non_standard()
            .with_id(SEGA_PAD)
            .with_shape(PHONE_PAD_BUTTONS, PHONE_PAD_AXES);
        let sample = state.sample_with_synthetic_gamepads(&[Some(pad.with_button(2, true))]);
        let slot = sample
            .controllers()
            .slot(engine_core::ControllerSlot::from_index(0));
        assert!(slot.button(engine_core::ControllerButton::West).pressed());
        assert!(!slot.button(engine_core::ControllerButton::South).is_down());
    }

    #[test]
    fn an_android_pad_the_browser_starts_calling_standard_is_another_connection() {
        const PHONE_PAD: &str = "GameSir-X5 Lite (Vendor: 3537 Product: 1116)";
        let config = fighter_config();
        let mut state = BrowserInputState::new(&config);
        state
            .gamepad_layouts
            .set_system_for_test(BrowserSystem::Android);
        let unlabelled = SyntheticGamepad::non_standard()
            .with_id(PHONE_PAD)
            .with_shape(PHONE_PAD_BUTTONS, PHONE_PAD_AXES);
        state.sample_with_synthetic_gamepads(&[Some(unlabelled)]);

        // A late `gamepadconnected` for the pad already settled changes
        // nothing: it is still the same id and still without the mapping.
        state.gamepad_layouts.pad_connected(0);
        state.sample_with_synthetic_gamepads(&[Some(unlabelled)]);
        assert_eq!(state.gamepad_diagnostics.reading_messages(), 1);

        // The same id with the mapping is another pad in the slot.
        state.gamepad_layouts.pad_connected(0);
        let labelled = SyntheticGamepad::standard().with_id(PHONE_PAD);
        state.sample_with_synthetic_gamepads(&[Some(labelled)]);
        assert_eq!(state.gamepad_diagnostics.reading_messages(), 2);
    }

    #[test]
    fn ios_and_unnamed_systems_keep_the_generic_layout() {
        let config = fighter_config();
        let mut state = BrowserInputState::new(&config);
        state
            .gamepad_layouts
            .set_system_for_test(BrowserSystem::Other);
        let pad = SyntheticGamepad::non_standard()
            .with_id("6B controller (Vendor: 0ca3 Product: 0024)")
            .with_button(1, true);
        let sample = state.sample_with_synthetic_gamepads(&[Some(pad)]);
        assert!(sample.players().p1().a().pressed(), "button 1 is South");
        assert!(state.gamepad_diagnostics.non_standard_logged());
    }

    #[test]
    fn empty_pre_gesture_list_is_idle_not_diagnostic() {
        let config = fighter_config();
        let mut state = BrowserInputState::new(&config);
        let sample = state.sample_with_synthetic_gamepads(&[]);
        assert!(!sample.players().p1().a().is_down());
        assert!(!state.gamepad_diagnostics.non_standard_logged());
    }

    #[test]
    fn keyboard_and_gamepad_are_aggregated_before_edges() {
        let config = fighter_config();
        let mut state = BrowserInputState::new(&config);
        state.handle_key_down(KeyboardKey::KeyA, false);
        let keyboard_press = state.sample_with_synthetic_gamepads(&[]);
        assert!(keyboard_press.players().p1().a().pressed());

        let pad_while_key_held = state.sample_with_synthetic_gamepads(&[Some(
            SyntheticGamepad::standard().with_button(0, true),
        )]);
        assert!(pad_while_key_held.players().p1().a().is_down());
        assert!(!pad_while_key_held.players().p1().a().pressed());

        state.handle_key_up(KeyboardKey::KeyA);
        let pad_still_held = state.sample_with_synthetic_gamepads(&[Some(
            SyntheticGamepad::standard().with_button(0, true),
        )]);
        assert!(pad_still_held.players().p1().a().is_down());
        assert!(!pad_still_held.players().p1().a().released());

        let released = state.sample_with_synthetic_gamepads(&[]);
        assert!(released.players().p1().a().released());
    }

    #[test]
    fn direct_and_action_paths_share_edges() {
        const ACTIONS: &[ActionBinding] = &[ActionBinding::player(
            "attack",
            PlayerId::P1,
            PlayerButton::A,
        )];
        let config = InputConfig::default()
            .with_actions(ACTIONS)
            .validate()
            .unwrap();
        let mut state = BrowserInputState::new(&config);
        let mut resolver = InputResolver::new(&config);
        let mut inputs = state.sample_with_synthetic_gamepads(&[Some(
            SyntheticGamepad::standard().with_button(0, true),
        )]);
        resolver.resolve(&mut inputs);
        assert!(inputs.players().p1().a().pressed());
        assert!(inputs.action("attack").pressed());
    }

    #[test]
    fn held_blur_and_disconnect_emit_one_release_edge() {
        let config = fighter_config();
        let mut state = BrowserInputState::new(&config);
        let pressed = state.sample_with_synthetic_gamepads(&[Some(
            SyntheticGamepad::standard().with_button(0, true),
        )]);
        assert!(pressed.players().p1().a().pressed());

        state.invalidate_held_inputs();
        let release_after_blur = state.sample_with_synthetic_gamepads(&[Some(
            SyntheticGamepad::standard().with_button(0, true),
        )]);
        assert!(release_after_blur.players().p1().a().released());

        let suppressed_held = state.sample_with_synthetic_gamepads(&[Some(
            SyntheticGamepad::standard().with_button(0, true),
        )]);
        assert!(!suppressed_held.players().p1().a().is_down());
        assert!(!suppressed_held.players().p1().a().released());

        let raw_released = state.sample_with_synthetic_gamepads(&[]);
        assert!(!raw_released.players().p1().a().is_down());
        let repressed = state.sample_with_synthetic_gamepads(&[Some(
            SyntheticGamepad::standard().with_button(0, true),
        )]);
        assert!(repressed.players().p1().a().pressed());
    }

    #[test]
    fn held_disconnect_releases_once() {
        let config = fighter_config();
        let mut state = BrowserInputState::new(&config);
        let pressed = state.sample_with_synthetic_gamepads(&[Some(
            SyntheticGamepad::standard().with_button(0, true),
        )]);
        assert!(pressed.players().p1().a().pressed());

        let disconnected = state.sample_with_synthetic_gamepads(&[]);
        assert!(disconnected.players().p1().a().released());
        let idle = state.sample_with_synthetic_gamepads(&[]);
        assert!(!idle.players().p1().a().released());
    }

    #[test]
    fn denied_and_throwing_diagnostics_are_distinct_and_throttled() {
        let mut diagnostics = BrowserGamepadDiagnostics::default();
        diagnostics.record_poll_error_for_test("SecurityError");
        diagnostics.record_poll_error_for_test("SecurityError");
        assert!(diagnostics.denied_logged());
        assert!(!diagnostics.other_error_logged());

        diagnostics.record_poll_error_for_test("TypeError");
        diagnostics.record_poll_error_for_test("TypeError");
        assert!(diagnostics.other_error_logged());
    }
}

mod allocation {
    use super::*;

    #[test]
    fn retained_sample_and_resolve_path_reuses_storage_after_warmup() {
        const BINDINGS: &[ActionBinding] = &[
            ActionBinding::player("p1_a", PlayerId::P1, PlayerButton::A),
            ActionBinding::player("p1_a", PlayerId::P1, PlayerButton::X),
            ActionBinding::player(
                "p16_start",
                PlayerId::from_index(MAX_PLAYERS - 1),
                PlayerButton::Start,
            ),
            ActionBinding::system("back", SystemButton::Back),
        ];

        let keys = Box::leak(
            [
                FIGHTER_KEYS,
                &[KeyboardBinding::player(
                    KeyboardKey::Enter,
                    PlayerId::from_index(MAX_PLAYERS - 1),
                    PlayerButton::Start,
                )],
            ]
            .concat()
            .into_boxed_slice(),
        );
        let config = InputConfig::default()
            .with_keyboard(keys)
            .with_actions(BINDINGS)
            .with_player_count(MAX_PLAYERS)
            .validate()
            .unwrap();
        let mut state = BrowserInputState::new(&config);
        let mut resolver = InputResolver::new(&config);
        let mut inputs = SampledInputs::empty_for_host_config(&config);
        let pads = [
            Some(SyntheticGamepad::standard().with_button(0, true)),
            Some(SyntheticGamepad::standard().with_button(9, true)),
        ];
        state.handle_key_down(KeyboardKey::KeyA, false);
        state.handle_key_down(KeyboardKey::Enter, false);
        poll_synthetic_gamepads_for_frame(
            &pads,
            &mut state.host,
            &mut state.gamepad_diagnostics,
            &mut state.gamepad_layouts,
            Duration::ZERO,
        );
        let bindings = InputBindings::for_host_config(&config);
        state.finish_sample(Duration::ZERO, &bindings, &mut inputs);
        resolver.resolve(&mut inputs);

        let allocations = crate::allocation_counter::count_allocations(|| {
            for frame in 1..17u64 {
                let time = Duration::from_millis(frame * 16);
                state.handle_key(KeyboardKey::KeyA, frame % 2 == 0, false, false, time);
                poll_synthetic_gamepads_for_frame(
                    &pads,
                    &mut state.host,
                    &mut state.gamepad_diagnostics,
                    &mut state.gamepad_layouts,
                    time,
                );
                state.finish_sample(time, &bindings, &mut inputs);
                resolver.resolve(&mut inputs);
            }
        });

        assert_eq!(allocations, 0);
        assert!(inputs.action("p1_a").is_down());
        assert!(inputs.action("p16_start").is_down());
    }
}
