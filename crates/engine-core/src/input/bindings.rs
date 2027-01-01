//! Runtime input bindings: `ctx.input_bindings`.
//!
//! The game's `InputConfig` supplies the starting keyboard bindings; while it
//! runs, the game may replace them and reassign controller slots to players,
//! for example from a controls screen. Changes take effect at the next
//! frame's input sample. The host collector (`host::input::HostInput`)
//! recompiles when a generation moves. Saving bindings is the
//! game's job (for example through `ctx.storage`, with `KeyboardKey::code`
//! names).

use super::config::{validate_control, validate_keyboard_bindings};
use super::{
    ControllerSlot, KeyboardBinding, PlayerButton, PlayerId, PortableControl, ValidatedInputConfig,
    MAX_CONTROLLERS, MAX_KEYBOARD_BINDINGS,
};

/// Keyboard bindings and controller-to-player assignment the game can change
/// while it runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputBindings {
    player_count: usize,
    defaults: &'static [KeyboardBinding],
    keyboard: Vec<KeyboardBinding>,
    controller_players: [Option<PlayerId>; MAX_CONTROLLERS],
    /// Move on every change so the host collector knows what to recompile.
    pub(crate) keyboard_generation: u64,
    pub(crate) controller_generation: u64,
}

impl InputBindings {
    /// The bindings a game starts with: `InputConfig`'s keyboard bindings and
    /// slot 0 driving P1, slot 1 P2, and so on up to the declared players.
    pub fn for_host_config(config: &ValidatedInputConfig) -> Self {
        let mut keyboard = Vec::with_capacity(MAX_KEYBOARD_BINDINGS);
        keyboard.extend_from_slice(config.keyboard_bindings());
        Self {
            player_count: config.player_count(),
            defaults: config.keyboard_bindings(),
            keyboard,
            controller_players: default_controller_players(config.player_count()),
            keyboard_generation: 0,
            controller_generation: 0,
        }
    }

    /// The keyboard bindings in use.
    pub fn keyboard(&self) -> &[KeyboardBinding] {
        &self.keyboard
    }

    /// Replace the keyboard bindings, validated like `InputConfig`. Keys
    /// held when the change takes effect drive no control until released.
    pub fn set_keyboard(&mut self, bindings: &[KeyboardBinding]) -> anyhow::Result<()> {
        validate_keyboard_bindings(bindings, self.player_count)?;
        self.keyboard.clear();
        self.keyboard.extend_from_slice(bindings);
        self.keyboard_generation += 1;
        Ok(())
    }

    /// Restore the keyboard bindings declared in `InputConfig`.
    pub fn reset_keyboard(&mut self) {
        self.keyboard.clear();
        self.keyboard.extend_from_slice(self.defaults);
        self.keyboard_generation += 1;
    }

    /// The player a controller slot drives through the default controller
    /// mapping, if any.
    pub fn controller_player(&self, slot: ControllerSlot) -> Option<PlayerId> {
        self.controller_players.get(slot.index()).copied().flatten()
    }

    /// Make a controller slot drive another player, or none. Several slots
    /// may drive one player. The slot drives nothing until its buttons and
    /// sticks are released.
    pub fn set_controller_player(
        &mut self,
        slot: ControllerSlot,
        player: Option<PlayerId>,
    ) -> anyhow::Result<()> {
        if slot.index() >= MAX_CONTROLLERS {
            anyhow::bail!(
                "controller slot {} is outside the {MAX_CONTROLLERS} supported slots",
                slot.index()
            );
        }
        if let Some(player) = player {
            let control = PortableControl::Player {
                player,
                button: PlayerButton::A,
            };
            validate_control(control, self.player_count)?;
        }
        self.controller_players[slot.index()] = player;
        self.controller_generation += 1;
        Ok(())
    }

    /// Restore slot 0 driving P1, slot 1 driving P2, and so on up to
    /// the declared player count. Leave extra slots unassigned.
    pub fn reset_controller_players(&mut self) {
        self.controller_players = default_controller_players(self.player_count);
        self.controller_generation += 1;
    }

    pub(crate) fn controller_players(&self) -> &[Option<PlayerId>; MAX_CONTROLLERS] {
        &self.controller_players
    }
}

/// Slot 0 drives P1, slot 1 P2, for as many players as the game declares.
fn default_controller_players(player_count: usize) -> [Option<PlayerId>; MAX_CONTROLLERS] {
    std::array::from_fn(|index| (index < player_count).then(|| PlayerId::from_index(index)))
}
