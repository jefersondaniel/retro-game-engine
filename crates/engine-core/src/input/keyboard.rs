//! Raw keyboard snapshot: every `KeyboardKey`, bound or not.
//!
//! `KeySet` is the 128-bit key mask shared by the snapshot and the host
//! input collector; `KeyboardKey::COUNT <= 128` is asserted here.

use super::{ButtonState, KeyboardKey};

const _: () = assert!(KeyboardKey::COUNT <= 128);

/// A set of keyboard keys as a 128-bit mask.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct KeySet(u128);

impl KeySet {
    pub(crate) const EMPTY: Self = Self(0);

    const fn bit(key: KeyboardKey) -> u128 {
        1 << key.index()
    }

    pub(crate) const fn contains(self, key: KeyboardKey) -> bool {
        self.0 & Self::bit(key) != 0
    }

    pub(crate) fn set(&mut self, key: KeyboardKey, present: bool) {
        if present {
            self.0 |= Self::bit(key);
        } else {
            self.0 &= !Self::bit(key);
        }
    }

    pub(crate) const fn intersects(self, other: Self) -> bool {
        self.0 & other.0 != 0
    }

    pub(crate) const fn without(self, other: Self) -> Self {
        Self(self.0 & !other.0)
    }

    pub(crate) fn keys(self) -> impl Iterator<Item = KeyboardKey> {
        KeyboardKey::ALL
            .iter()
            .copied()
            .filter(move |&key| self.contains(key))
    }
}

/// Every keyboard key's state this frame, whether or not a binding uses it.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct KeyboardSnapshot {
    pub(crate) down: KeySet,
    pub(crate) pressed: KeySet,
    pub(crate) released: KeySet,
}

impl KeyboardSnapshot {
    /// The key's state this frame. If the host observes a press followed
    /// by a release between frames, it reads as pressed and released
    /// but not down.
    pub fn key(&self, key: KeyboardKey) -> ButtonState {
        ButtonState::from_edges(
            self.down.contains(key),
            self.pressed.contains(key),
            self.released.contains(key),
        )
    }

    /// Keys pressed this frame, in [`KeyboardKey::ALL`] order. Use
    /// `ctx.input.device_events()` when the order of presses matters.
    pub fn pressed_keys(&self) -> impl Iterator<Item = KeyboardKey> {
        self.pressed.keys()
    }

    /// Keys held down at this frame's sample, in [`KeyboardKey::ALL`] order.
    pub fn down_keys(&self) -> impl Iterator<Item = KeyboardKey> {
        self.down.keys()
    }
}
