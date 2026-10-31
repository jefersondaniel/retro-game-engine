//! Portable input API split into config, snapshots, and action resolution.
//!
//! Game code declares host-neutral input configuration and reads immutable
//! snapshots. Host runners validate configuration once, sample platform devices,
//! and write snapshots through explicitly host-named APIs.

mod config;
mod keyboard_key;
mod resolver;
mod snapshot;

pub use config::{
    ActionBinding, InputConfig, KeyboardBinding, PlayerButton, PlayerId, PointerButton,
    PortableControl, SystemButton, ValidatedInputConfig, MAX_ACTIONS, MAX_ACTION_BINDINGS,
    MAX_KEYBOARD_BINDINGS, MAX_PLAYERS,
};
pub use keyboard_key::KeyboardKey;
pub use resolver::InputResolver;
pub use snapshot::{
    ActionInputSnapshot, ButtonState, PlayerInputSet, PlayerInputSnapshot, PointerInputSnapshot,
    SampledInputs, SystemInputSnapshot, TextInputSnapshot,
};

#[cfg(test)]
pub(crate) const PLAYER_BUTTONS: &[PlayerButton] = &[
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
