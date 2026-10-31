//! Ordered input events observed between two frames.
//!
//! Level snapshots answer "what is held now"; events answer "what happened,
//! in which order, and when". A game that runs its own fixed tick, or matches
//! button sequences, reads `ctx.input.events()` to see taps shorter than a
//! frame and the order of presses within one. The host input collector
//! fills the list; the engine adds no tick of its own.

use std::time::Duration;

use super::{ControllerButton, ControllerSlot, KeyboardKey, PlayerButton, PlayerId, SystemButton};

/// Most events kept for one frame. Past it the frame's list is cut short
/// and `ctx.input.events_overflowed()` is true; snapshots stay correct.
pub const MAX_INPUT_EVENTS: usize = 512;

/// One input transition, in the order the host observed it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InputEvent {
    /// Increases by one per event for the whole run, so events from several
    /// frames can be merged and still sorted.
    pub sequence: u64,
    /// When the host observed it, on the same clock as
    /// `ctx.input.sample_time()`. Browser gamepads use the pad's own
    /// timestamp and libretro uses frame time, so their changes within one
    /// frame share a time.
    pub time: Duration,
    /// What changed.
    pub kind: InputEventKind,
}

/// What changed. Raw device events come first; a `Player` or `System` event
/// follows when the change moves a mapped control.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputEventKind {
    /// A physical key went down or up. Auto-repeat is not reported.
    Key {
        /// The key.
        key: KeyboardKey,
        /// True when it went down.
        down: bool,
    },
    /// A controller button went down or up.
    ControllerButton {
        /// The pad's slot.
        slot: ControllerSlot,
        /// The button.
        button: ControllerButton,
        /// True when it went down.
        down: bool,
    },
    /// A pad connected to or left a slot. Its held buttons are released
    /// first when it leaves.
    ControllerConnected {
        /// The slot.
        slot: ControllerSlot,
        /// True when a pad arrived.
        connected: bool,
    },
    /// A player button changed after keyboard bindings, controller
    /// assignment, and the default controller mapping.
    Player {
        /// The player.
        player: PlayerId,
        /// The button.
        button: PlayerButton,
        /// True when it went down.
        down: bool,
    },
    /// A system button changed, from a bound key or a host key such as
    /// Android's Back.
    System {
        /// The button.
        button: SystemButton,
        /// True when it went down.
        down: bool,
    },
}
