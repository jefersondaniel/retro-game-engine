//! Ordered input events observed between two frames.
//!
//! Level snapshots answer "what is held now"; events answer "what happened,
//! in which order, and when". A game that runs its own fixed tick, or matches
//! button sequences, reads events to see taps shorter than a frame and the
//! order of presses within one. The host input collector fills both lists;
//! the engine adds no tick of its own.
//!
//! Events come in the same two levels as snapshots:
//! - `ctx.input.control_events()`: player and system buttons, after
//!   bindings. What gameplay and menus read, whatever device and binding
//!   moved them.
//! - `ctx.input.device_events()`: physical keys, pad buttons, and pad
//!   connections, before bindings. What controls screens and developer
//!   shortcuts read.
//!
//! Both lists draw `sequence` from one counter, so code that needs both
//! (a replay recorder, an input display) can merge them in the order the
//! host observed them; a device event comes before the control events it
//! caused.

use std::time::Duration;

use super::{ControllerButton, ControllerSlot, KeyboardKey, PlayerButton, PlayerId, SystemButton};

/// Most events kept per list for one frame. Past it that list is cut short
/// and its overflow flag (`ctx.input.control_events_overflowed()` or
/// `device_events_overflowed()`) is true; snapshots stay correct.
pub const MAX_INPUT_EVENTS: usize = 512;

/// A player or system button change, in the order the host observed it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ControlEvent {
    /// Increases by one per event, shared with [`DeviceEvent::sequence`],
    /// for the whole run, so events from both lists and several frames can
    /// be merged and still sorted.
    pub sequence: u64,
    /// When the host observed it, on the same clock as
    /// `ctx.input.sample_time()`. Browser gamepads use the pad's own
    /// timestamp and libretro uses frame time, so their changes within one
    /// frame share a time.
    pub time: Duration,
    /// What changed.
    pub kind: ControlEventKind,
}

/// A player or system button that went down or up, after keyboard
/// bindings, controller assignment, and the default controller mapping.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControlEventKind {
    /// A player button changed.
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

/// A physical keyboard or controller change, in the order the host
/// observed it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DeviceEvent {
    /// Increases by one per event, shared with [`ControlEvent::sequence`].
    pub sequence: u64,
    /// When the host observed it, on the same clock as
    /// `ctx.input.sample_time()` (see [`ControlEvent::time`]).
    pub time: Duration,
    /// What changed.
    pub kind: DeviceEventKind,
}

/// What a keyboard or controller did, before any binding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceEventKind {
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
}
