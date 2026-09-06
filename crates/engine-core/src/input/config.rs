//! Declarative, game-facing portable input configuration.
//!
//! This module contains the public control vocabulary, keyboard/default action
//! binding declarations, and the opaque validated configuration that host
//! runners use before allocating input storage or resolving actions.

use std::collections::HashSet;

use anyhow::{anyhow, bail};

/// Maximum configured player slots supported by portable input snapshots.
pub const MAX_PLAYERS: usize = 16;
/// Maximum unique named actions resolved by the optional action layer.
pub const MAX_ACTIONS: usize = 64;
/// Maximum raw keyboard binding entries accepted during startup validation.
pub const MAX_KEYBOARD_BINDINGS: usize = 256;
/// Maximum raw action binding entries accepted during startup validation.
pub const MAX_ACTION_BINDINGS: usize = 256;

/// Zero-based portable player slot identifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PlayerId(usize);

impl PlayerId {
    pub const P1: Self = Self(0);
    pub const P2: Self = Self(1);
    pub const P3: Self = Self(2);
    pub const P4: Self = Self(3);

    /// Creates a player id from a zero-based slot index.
    pub const fn from_index(index: usize) -> Self {
        Self(index)
    }

    /// Returns this player id's zero-based slot index.
    pub const fn index(self) -> usize {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SystemButton {
    Back,
    Menu,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PlayerButton {
    Up,
    Down,
    Left,
    Right,
    /// Portable arcade/fighter action A; not a physical gamepad-face label.
    A,
    /// Portable arcade/fighter action B; not a physical gamepad-face label.
    B,
    /// Portable arcade/fighter action C; not a physical gamepad-face label.
    C,
    /// Portable arcade/fighter action X; not a physical gamepad-face label.
    X,
    /// Portable arcade/fighter action Y; not a physical gamepad-face label.
    Y,
    /// Portable arcade/fighter action Z; not a physical gamepad-face label.
    Z,
    Start,
    Select,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PointerButton {
    Primary,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PortableControl {
    System(SystemButton),
    Player {
        player: PlayerId,
        button: PlayerButton,
    },
    Pointer(PointerButton),
}

/// Portable physical keyboard positions supported by host keyboard mapping.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum KeyboardKey {
    ArrowUp,
    ArrowDown,
    ArrowLeft,
    ArrowRight,
    KeyA,
    KeyB,
    KeyC,
    KeyD,
    KeyE,
    KeyF,
    KeyG,
    KeyH,
    KeyI,
    KeyJ,
    KeyK,
    KeyL,
    KeyM,
    KeyN,
    KeyO,
    KeyP,
    KeyQ,
    KeyR,
    KeyS,
    KeyT,
    KeyU,
    KeyV,
    KeyW,
    KeyX,
    KeyY,
    KeyZ,
    Digit0,
    Digit1,
    Digit2,
    Digit3,
    Digit4,
    Digit5,
    Digit6,
    Digit7,
    Digit8,
    Digit9,
    Enter,
    Escape,
    Space,
    ShiftLeft,
    ShiftRight,
}

impl KeyboardKey {
    pub const COUNT: usize = 45;
    pub const ALL: [Self; Self::COUNT] = [
        Self::ArrowUp,
        Self::ArrowDown,
        Self::ArrowLeft,
        Self::ArrowRight,
        Self::KeyA,
        Self::KeyB,
        Self::KeyC,
        Self::KeyD,
        Self::KeyE,
        Self::KeyF,
        Self::KeyG,
        Self::KeyH,
        Self::KeyI,
        Self::KeyJ,
        Self::KeyK,
        Self::KeyL,
        Self::KeyM,
        Self::KeyN,
        Self::KeyO,
        Self::KeyP,
        Self::KeyQ,
        Self::KeyR,
        Self::KeyS,
        Self::KeyT,
        Self::KeyU,
        Self::KeyV,
        Self::KeyW,
        Self::KeyX,
        Self::KeyY,
        Self::KeyZ,
        Self::Digit0,
        Self::Digit1,
        Self::Digit2,
        Self::Digit3,
        Self::Digit4,
        Self::Digit5,
        Self::Digit6,
        Self::Digit7,
        Self::Digit8,
        Self::Digit9,
        Self::Enter,
        Self::Escape,
        Self::Space,
        Self::ShiftLeft,
        Self::ShiftRight,
    ];

    pub const fn index(self) -> usize {
        self as usize
    }
}

/// Static mapping from a physical keyboard key to a portable control.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyboardBinding {
    pub key: KeyboardKey,
    pub control: PortableControl,
}

impl KeyboardBinding {
    pub const fn new(key: KeyboardKey, control: PortableControl) -> Self {
        Self { key, control }
    }

    pub const fn player(key: KeyboardKey, player: PlayerId, button: PlayerButton) -> Self {
        Self::new(key, PortableControl::Player { player, button })
    }

    pub const fn system(key: KeyboardKey, button: SystemButton) -> Self {
        Self::new(key, PortableControl::System(button))
    }
}

/// Static mapping from a named game action to a portable control.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActionBinding {
    pub action: &'static str,
    pub control: PortableControl,
}

impl ActionBinding {
    pub const fn new(action: &'static str, control: PortableControl) -> Self {
        Self { action, control }
    }

    pub const fn system(action: &'static str, button: SystemButton) -> Self {
        Self::new(action, PortableControl::System(button))
    }

    pub const fn player(action: &'static str, player: PlayerId, button: PlayerButton) -> Self {
        Self::new(action, PortableControl::Player { player, button })
    }

    pub const fn pointer(action: &'static str, button: PointerButton) -> Self {
        Self::new(action, PortableControl::Pointer(button))
    }
}

/// Static input configuration returned from `Game::config()`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InputConfig {
    pub keyboard_bindings: &'static [KeyboardBinding],
    pub action_bindings: &'static [ActionBinding],
    player_count: usize,
}

impl InputConfig {
    pub const fn with_player_count(mut self, count: usize) -> Self {
        self.player_count = count;
        self
    }

    pub const fn player_count(self) -> usize {
        self.player_count
    }

    pub const fn with_keyboard(mut self, bindings: &'static [KeyboardBinding]) -> Self {
        self.keyboard_bindings = bindings;
        self
    }

    pub const fn keyboard_bindings(self) -> &'static [KeyboardBinding] {
        self.keyboard_bindings
    }

    pub const fn with_actions(mut self, bindings: &'static [ActionBinding]) -> Self {
        self.action_bindings = bindings;
        self
    }

    pub const fn action_bindings(self) -> &'static [ActionBinding] {
        self.action_bindings
    }

    pub fn validate(self) -> anyhow::Result<ValidatedInputConfig> {
        validate_player_count(self.player_count)?;
        if self.keyboard_bindings.len() > MAX_KEYBOARD_BINDINGS {
            bail!(
                "input config has {} keyboard bindings, maximum is {}",
                self.keyboard_bindings.len(),
                MAX_KEYBOARD_BINDINGS
            );
        }
        if self.action_bindings.len() > MAX_ACTION_BINDINGS {
            bail!(
                "input config has {} action bindings, maximum is {}",
                self.action_bindings.len(),
                MAX_ACTION_BINDINGS
            );
        }

        for binding in self.keyboard_bindings {
            validate_control(binding.control, self.player_count).map_err(|error| {
                anyhow!(
                    "keyboard binding {:?} -> {:?} is invalid: {error}",
                    binding.key,
                    binding.control
                )
            })?;
        }

        let mut unique_actions = HashSet::with_capacity(self.action_bindings.len());
        for binding in self.action_bindings {
            unique_actions.insert(binding.action);
            validate_control(binding.control, self.player_count).map_err(|error| {
                anyhow!(
                    "action binding {:?} -> {:?} is invalid: {error}",
                    binding.action,
                    binding.control
                )
            })?;
        }
        if unique_actions.len() > MAX_ACTIONS {
            bail!(
                "input config has {} unique actions, maximum is {}",
                unique_actions.len(),
                MAX_ACTIONS
            );
        }

        Ok(ValidatedInputConfig {
            player_count: self.player_count,
            keyboard_bindings: self.keyboard_bindings,
            action_bindings: self.action_bindings,
            action_count: unique_actions.len(),
        })
    }
}

impl Default for InputConfig {
    fn default() -> Self {
        Self {
            keyboard_bindings: &[],
            action_bindings: &[],
            player_count: 1,
        }
    }
}

/// Validated input configuration prepared at host startup.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ValidatedInputConfig {
    player_count: usize,
    keyboard_bindings: &'static [KeyboardBinding],
    action_bindings: &'static [ActionBinding],
    action_count: usize,
}

impl ValidatedInputConfig {
    pub const fn player_count(self) -> usize {
        self.player_count
    }

    pub const fn keyboard_bindings(self) -> &'static [KeyboardBinding] {
        self.keyboard_bindings
    }

    pub(crate) const fn action_bindings(self) -> &'static [ActionBinding] {
        self.action_bindings
    }

    pub(crate) const fn action_count(self) -> usize {
        self.action_count
    }
}

pub(crate) fn validate_player_count(player_count: usize) -> anyhow::Result<()> {
    if !(1..=MAX_PLAYERS).contains(&player_count) {
        bail!("player count must be in 1..={MAX_PLAYERS}, got {player_count}");
    }
    Ok(())
}

fn validate_control(control: PortableControl, player_count: usize) -> anyhow::Result<()> {
    if let PortableControl::Player { player, .. } = control {
        if player.index() >= player_count {
            let Some(one_based) = player.index().checked_add(1) else {
                bail!(
                    "player id with zero-based index {} is outside configured player count {}",
                    player.index(),
                    player_count
                );
            };
            bail!(
                "player id P{} is outside configured player count {}",
                one_based,
                player_count
            );
        }
    }
    Ok(())
}
