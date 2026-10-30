//! Native input sampling facade for desktop, Android, and iOS.
//!
//! Winit keyboard/pointer/touch events and host controllers (gilrs on
//! desktop, gamepad key events on Android) update
//! host-private level state. Each engine frame snapshots that state into
//! portable `SampledInputs`, then `InputResolver` derives named actions from
//! the game's declared bindings.

use engine_core::{
    host::InputSource, ButtonState, PlayerButton, PlayerId, PlayerInputSet, SampledInputs,
    SystemButton, SystemInputSnapshot, TextInputSnapshot, UVec2, ValidatedInputConfig,
    ViewportConfig,
};
use winit::event::WindowEvent;

#[cfg(not(any(target_os = "android", target_os = "ios")))]
mod controller;
#[cfg(target_os = "android")]
#[path = "controller_android.rs"]
mod controller;
#[cfg(target_os = "ios")]
#[path = "controller_none.rs"]
mod controller;
mod keyboard;
mod pointer;

use controller::NativeControllerInput;
use keyboard::NativeKeyboardInput;
use pointer::NativePointerInput;

const SYSTEM_BUTTON_COUNT: usize = 2;
const PLAYER_BUTTON_COUNT: usize = 12;
const PLAYER_BUTTONS: [PlayerButton; PLAYER_BUTTON_COUNT] = [
    PlayerButton::Up,
    PlayerButton::Down,
    PlayerButton::Left,
    PlayerButton::Right,
    PlayerButton::A,
    PlayerButton::B,
    PlayerButton::C,
    PlayerButton::X,
    PlayerButton::Y,
    PlayerButton::Z,
    PlayerButton::Start,
    PlayerButton::Select,
];

pub(crate) struct NativeInput {
    config: ValidatedInputConfig,
    keyboard: NativeKeyboardInput,
    pointer: NativePointerInput,
    controller: NativeControllerInput,
    players: PlayerInputSet,
    player_previous_down: Vec<[bool; PLAYER_BUTTON_COUNT]>,
    player_current_down: Vec<[bool; PLAYER_BUTTON_COUNT]>,
}

impl NativeInput {
    pub(crate) fn new(config: &ValidatedInputConfig) -> anyhow::Result<Self> {
        Ok(Self {
            config: *config,
            keyboard: NativeKeyboardInput::new(config),
            pointer: NativePointerInput::new(),
            controller: NativeControllerInput::new(config)?,
            players: PlayerInputSet::empty_for_host_config(config),
            player_previous_down: vec![[false; PLAYER_BUTTON_COUNT]; config.player_count()],
            player_current_down: vec![[false; PLAYER_BUTTON_COUNT]; config.player_count()],
        })
    }

    pub(crate) fn handle_window_event(&mut self, event: &WindowEvent) {
        self.keyboard.handle_window_event(event);
        self.pointer.handle_window_event(event);
        #[cfg(target_os = "android")]
        self.controller.handle_window_event(event);
        if matches!(event, WindowEvent::Focused(false)) {
            self.controller.invalidate_current();
        }
    }

    pub(crate) fn sample_into_for_viewport(
        &mut self,
        viewport: ViewportConfig,
        physical_output_size: UVec2,
        out: &mut SampledInputs,
    ) {
        self.players.reset_to_empty_for_host(&self.config);
        self.player_previous_down.fill([false; PLAYER_BUTTON_COUNT]);
        self.player_current_down.fill([false; PLAYER_BUTTON_COUNT]);
        let mut system_previous_down = [false; SYSTEM_BUTTON_COUNT];
        let mut system_current_down = [false; SYSTEM_BUTTON_COUNT];

        self.keyboard.accumulate(
            &mut system_previous_down,
            &mut system_current_down,
            &mut self.player_previous_down,
            &mut self.player_current_down,
        );
        self.controller.accumulate(
            &mut self.player_previous_down,
            &mut self.player_current_down,
        );
        #[cfg(target_os = "android")]
        self.controller
            .accumulate_system(&mut system_previous_down, &mut system_current_down);

        let system_back = ButtonState::from_down_transition(
            system_previous_down[system_button_index(SystemButton::Back)],
            system_current_down[system_button_index(SystemButton::Back)],
        );
        let system_menu = ButtonState::from_down_transition(
            system_previous_down[system_button_index(SystemButton::Menu)],
            system_current_down[system_button_index(SystemButton::Menu)],
        );
        for player_index in 0..self.config.player_count() {
            let Some(snapshot) = self
                .players
                .player_mut_for_host(PlayerId::from_index(player_index))
            else {
                continue;
            };
            for button in PLAYER_BUTTONS {
                let button_index = player_button_index(button);
                snapshot.set_button_for_host(
                    button,
                    ButtonState::from_down_transition(
                        self.player_previous_down[player_index][button_index],
                        self.player_current_down[player_index][button_index],
                    ),
                );
            }
        }

        let pointer = self.pointer.sample(viewport, physical_output_size);
        out.set_raw_snapshots_for_host(
            SystemInputSnapshot::from_buttons_for_host(system_back, system_menu),
            &self.players,
            pointer,
            TextInputSnapshot::empty_for_host(),
        );

        self.keyboard.advance_frame();
        self.controller.advance_frame();
    }
}

impl InputSource for NativeInput {
    fn sample_into(&mut self, out: &mut SampledInputs) {
        self.sample_into_for_viewport(ViewportConfig::default(), UVec2::ZERO, out);
    }
}

fn system_button_index(button: SystemButton) -> usize {
    match button {
        SystemButton::Back => 0,
        SystemButton::Menu => 1,
    }
}

fn player_button_index(button: PlayerButton) -> usize {
    match button {
        PlayerButton::Up => 0,
        PlayerButton::Down => 1,
        PlayerButton::Left => 2,
        PlayerButton::Right => 3,
        PlayerButton::A => 4,
        PlayerButton::B => 5,
        PlayerButton::C => 6,
        PlayerButton::X => 7,
        PlayerButton::Y => 8,
        PlayerButton::Z => 9,
        PlayerButton::Start => 10,
        PlayerButton::Select => 11,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine_core::{InputConfig, KeyboardBinding, KeyboardKey};

    #[test]
    fn duplicate_keyboard_bindings_are_aggregated() {
        static BINDINGS: &[KeyboardBinding] = &[
            KeyboardBinding::player(KeyboardKey::ShiftLeft, PlayerId::P1, PlayerButton::Select),
            KeyboardBinding::player(KeyboardKey::ShiftRight, PlayerId::P1, PlayerButton::Select),
        ];
        let config = InputConfig::default()
            .with_keyboard(BINDINGS)
            .validate()
            .unwrap();
        let mut input = NativeInput::new_for_test(&config);
        let mut out = SampledInputs::empty_for_host_config(&config);

        input
            .keyboard
            .set_key_for_test(KeyboardKey::ShiftLeft, true);
        input
            .keyboard
            .set_key_for_test(KeyboardKey::ShiftRight, true);
        input.sample_into(&mut out);
        assert!(out.players().p1().select().pressed());

        input
            .keyboard
            .set_key_for_test(KeyboardKey::ShiftLeft, false);
        input
            .keyboard
            .set_key_for_test(KeyboardKey::ShiftRight, true);
        input.sample_into(&mut out);
        assert!(out.players().p1().select().is_down());
        assert!(!out.players().p1().select().released());
    }

    #[test]
    fn keyboard_and_controller_sources_aggregate_without_early_release() {
        static BINDINGS: &[KeyboardBinding] = &[KeyboardBinding::player(
            KeyboardKey::Space,
            PlayerId::P1,
            PlayerButton::A,
        )];
        let config = InputConfig::default()
            .with_keyboard(BINDINGS)
            .validate()
            .unwrap();
        let mut input = NativeInput::new_for_test(&config);
        let mut out = SampledInputs::empty_for_host_config(&config);

        input.keyboard.set_key_for_test(KeyboardKey::Space, true);
        input.controller.set_button_for_test(
            PlayerId::P1,
            engine_core::host::controller::HostControllerButton::South,
            true,
        );
        input.sample_into(&mut out);
        assert!(out.players().p1().a().pressed());

        input.keyboard.set_key_for_test(KeyboardKey::Space, false);
        input.sample_into(&mut out);
        assert!(out.players().p1().a().is_down());
        assert!(!out.players().p1().a().released());
    }

    #[test]
    fn focus_loss_releases_keyboard_and_controller_without_stuck_repress() {
        static BINDINGS: &[KeyboardBinding] = &[KeyboardBinding::player(
            KeyboardKey::Space,
            PlayerId::P1,
            PlayerButton::A,
        )];
        let config = InputConfig::default()
            .with_keyboard(BINDINGS)
            .validate()
            .unwrap();
        let mut input = NativeInput::new_for_test(&config);
        let mut out = SampledInputs::empty_for_host_config(&config);

        input.keyboard.set_key_for_test(KeyboardKey::Space, true);
        input.controller.set_button_for_test(
            PlayerId::P1,
            engine_core::host::controller::HostControllerButton::South,
            true,
        );
        input.sample_into(&mut out);
        assert!(out.players().p1().a().pressed());

        input.handle_window_event(&WindowEvent::Focused(false));
        input.sample_into(&mut out);
        assert!(out.players().p1().a().released());
        assert!(!out.players().p1().a().is_down());

        input.sample_into(&mut out);
        assert!(!out.players().p1().a().pressed());
        assert!(!out.players().p1().a().is_down());

        input.controller.set_button_for_test(
            PlayerId::P1,
            engine_core::host::controller::HostControllerButton::South,
            false,
        );
        input.sample_into(&mut out);
        input.controller.set_button_for_test(
            PlayerId::P1,
            engine_core::host::controller::HostControllerButton::South,
            true,
        );
        input.sample_into(&mut out);
        assert!(out.players().p1().a().pressed());
    }

    impl NativeInput {
        fn new_for_test(config: &ValidatedInputConfig) -> Self {
            Self {
                config: *config,
                keyboard: NativeKeyboardInput::new(config),
                pointer: NativePointerInput::new(),
                controller: NativeControllerInput::new_for_test(config),
                players: PlayerInputSet::empty_for_host_config(config),
                player_previous_down: vec![[false; PLAYER_BUTTON_COUNT]; config.player_count()],
                player_current_down: vec![[false; PLAYER_BUTTON_COUNT]; config.player_count()],
            }
        }
    }
}
