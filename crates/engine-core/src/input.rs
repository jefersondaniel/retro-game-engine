//! Portable input API: config, runtime bindings, snapshots, events, action
//! resolution, and controller rumble.
//!
//! Game code declares default bindings in `InputConfig`, reads snapshots and
//! ordered events through `ctx.input`, may replace keyboard bindings or
//! controller assignment through `ctx.input_bindings`, and rumbles controllers
//! through `ctx.rumble`. Host runners feed raw device changes to
//! `host::input::HostInput`, which writes the snapshots, and take rumble
//! requests through `host::rumble`.

mod bindings;
mod capabilities;
mod config;
mod controller;
mod events;
mod keyboard;
mod keyboard_key;
mod resolver;
mod rumble;
mod snapshot;

pub use bindings::InputBindings;
pub use capabilities::InputCapabilities;
pub use config::{
    ActionBinding, InputConfig, KeyboardBinding, PlayerButton, PlayerId, PointerButton,
    PortableControl, SystemButton, ValidatedInputConfig, MAX_ACTIONS, MAX_ACTION_BINDINGS,
    MAX_KEYBOARD_BINDINGS, MAX_PLAYERS,
};
pub use controller::{
    ControllerAxis, ControllerButton, ControllerSet, ControllerSlot, ControllerSnapshot,
    MAX_CONTROLLERS,
};
pub use events::{ControlEvent, ControlEventKind, DeviceEvent, DeviceEventKind, MAX_INPUT_EVENTS};
pub(crate) use keyboard::KeySet;
pub use keyboard::KeyboardSnapshot;
pub use keyboard_key::KeyboardKey;
pub use resolver::InputResolver;
pub use rumble::{Rumble, RumbleEffect, RumbleRequest, MAX_RUMBLE_DURATION};
pub use snapshot::{
    ActionInputSnapshot, ButtonState, PlayerInputSet, PlayerInputSnapshot, PointerInputSnapshot,
    SampledInputs, SystemInputSnapshot,
};
