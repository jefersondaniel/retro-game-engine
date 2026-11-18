//! The directions a hat switch presses, as SDL's mappings number them.
//!
//! SDL writes a hat binding as `hN.M`, where `M` is one of the bits below:
//! up 1, right 2, down 4, left 8. The generated known-pad tables
//! (`known_layouts/`) keep that numbering. The generic layout
//! (`generic_gamepad.rs`) turns what a hat axis reads into these directions
//! and presses the D-pad with them; a known layout (`known_gamepad.rs`) tests
//! the direction each of its bindings names.

use engine_core::{host::controller::HostControllerFrame, ControllerButton};

/// A set of hat directions; a diagonal holds two.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct HatDirections(u8);

impl HatDirections {
    pub(super) const NONE: Self = Self(0);
    pub(super) const UP: Self = Self(1);
    pub(super) const RIGHT: Self = Self(2);
    pub(super) const DOWN: Self = Self(4);
    pub(super) const LEFT: Self = Self(8);

    /// Each direction with the D-pad button it presses.
    const DPAD: [(Self, ControllerButton); 4] = [
        (Self::UP, ControllerButton::DpadUp),
        (Self::RIGHT, ControllerButton::DpadRight),
        (Self::DOWN, ControllerButton::DpadDown),
        (Self::LEFT, ControllerButton::DpadLeft),
    ];

    pub(super) const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    /// Whether every direction of `other` is held; never for `NONE`.
    pub(super) const fn contains(self, other: Self) -> bool {
        other.0 != 0 && self.0 & other.0 == other.0
    }

    /// Presses the D-pad buttons of the held directions; releases none.
    pub(super) fn press_dpad(self, frame: &mut HostControllerFrame) {
        for (direction, button) in Self::DPAD {
            if self.contains(direction) {
                frame.set_button(button, true);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_diagonal_holds_both_directions() {
        let up_right = HatDirections::UP.union(HatDirections::RIGHT);
        assert!(up_right.contains(HatDirections::UP));
        assert!(up_right.contains(HatDirections::RIGHT));
        assert!(!up_right.contains(HatDirections::DOWN));
        assert!(!up_right.contains(HatDirections::NONE));

        let mut frame = HostControllerFrame::new();
        up_right.press_dpad(&mut frame);
        assert!(frame.button(ControllerButton::DpadUp));
        assert!(frame.button(ControllerButton::DpadRight));
        assert!(!frame.button(ControllerButton::DpadLeft));
    }
}
