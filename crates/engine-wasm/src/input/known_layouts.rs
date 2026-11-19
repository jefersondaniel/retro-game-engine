//! The web host's tables of known pads, and finding a pad in them.
//!
//! A browser that has no standard mapping for a pad hands over its buttons
//! and axes in the order the system's driver gives them, which is the order
//! SDL's mappings describe. The tables in `known_layouts/` are generated
//! from SDL_GameControllerDB and SDL's built-in list by
//! `scripts/update_controller_mappings.py`, the same pinned sources as the
//! desktop host's tables (ADR 0077). Its docstring has the rules that build
//! them; the directory's README has the sources and the licences.
//!
//! - There is one table per desktop system (`DesktopSystem`), all compiled
//!   in, because the browser's system is only known at run time.
//! - A pad is found by its USB vendor and product (`DeviceIds`), which is
//!   all a browser gives; SDL's GUID also holds a bus and a version.
//! - Each table is sorted by vendor, then product, for a binary search, and
//!   names each pad's layout by its index in `layouts.rs`, a pool shared by
//!   the three tables, since many pads share a layout.
//!
//! A layout says which SDL element each engine button and each half of each
//! stick axis is bound to. What those elements are in a browser's `buttons`
//! and `axes` on each system is decided in `known_gamepad.rs`. Everything
//! here is constant data: nothing is parsed at run time.

use super::browser_system::DesktopSystem;
use super::gamepad_ids::DeviceIds;
use super::hat_directions::HatDirections;
use engine_core::{ControllerAxis, ControllerButton};

#[rustfmt::skip]
mod layouts;
#[rustfmt::skip]
mod linux;
#[rustfmt::skip]
mod macos;
#[rustfmt::skip]
mod windows;

/// The negative and the positive half of each stick axis.
pub(super) const STICK_HALVES: usize = 2 * ControllerAxis::COUNT;

/// One pad of a table.
#[derive(Debug)]
pub(super) struct KnownPad {
    pub(super) vendor: u16,
    pub(super) product: u16,
    /// Index of the pad's layout in `layouts::LAYOUTS`.
    pub(super) layout: u16,
}

impl KnownPad {
    fn ids(&self) -> DeviceIds {
        DeviceIds {
            vendor: self.vendor,
            product: self.product,
        }
    }
}

/// Which SDL element drives each of the engine's buttons and stick halves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct KnownLayout {
    /// Sources of the buttons, in `ControllerButton::ALL` order.
    pub(super) buttons: [ElementSource; ControllerButton::COUNT],
    /// Sources of the negative, then the positive half of each stick axis,
    /// in `ControllerAxis::ALL` order. A whole stick binding (`leftx:a0`)
    /// is its two halves (`-a0`, `+a0`).
    pub(super) stick_halves: [ElementSource; STICK_HALVES],
}

/// One SDL element, by SDL's number for it; the comments give SDL's form.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ElementSource {
    /// Nothing; reads as released.
    Unbound,
    /// `bN`.
    Button(u8),
    /// `aN`, from -1 to 1.
    Axis(u8),
    /// `aN~`, from 1 to -1.
    InvertedAxis(u8),
    /// `+aN`, from 0 to 1.
    PositiveHalf(u8),
    /// `-aN`, from 0 to -1.
    NegativeHalf(u8),
    /// `h0.M`: a direction of the pad's first hat. Other hats are left out.
    Hat(HatDirections),
}

impl ElementSource {
    /// The SDL axis the source reads, if it reads one.
    pub(super) fn axis(self) -> Option<u32> {
        match self {
            Self::Axis(index)
            | Self::InvertedAxis(index)
            | Self::PositiveHalf(index)
            | Self::NegativeHalf(index) => Some(index.into()),
            Self::Unbound | Self::Button(_) | Self::Hat(_) => None,
        }
    }
}

impl KnownLayout {
    /// Every source of the layout.
    pub(super) fn sources(&self) -> impl Iterator<Item = ElementSource> + '_ {
        self.buttons.iter().chain(&self.stick_halves).copied()
    }
}

/// The layout the tables have for a pad on `system`, if any.
pub(super) fn find_layout(system: DesktopSystem, ids: DeviceIds) -> Option<&'static KnownLayout> {
    let pads = pads_of(system);
    let index = pads.binary_search_by(|pad| pad.ids().cmp(&ids)).ok()?;
    layouts::LAYOUTS.get(usize::from(pads[index].layout))
}

fn pads_of(system: DesktopSystem) -> &'static [KnownPad] {
    match system {
        DesktopSystem::Linux => &linux::PADS,
        DesktopSystem::Windows => &windows::PADS,
        DesktopSystem::MacOs => &macos::PADS,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SYSTEMS: [DesktopSystem; 3] = [
        DesktopSystem::Linux,
        DesktopSystem::Windows,
        DesktopSystem::MacOs,
    ];

    #[test]
    fn tables_are_sorted_without_repeats_and_name_real_layouts() {
        for system in SYSTEMS {
            let pads = pads_of(system);
            assert!(!pads.is_empty(), "{system}");
            for pair in pads.windows(2) {
                assert!(pair[0].ids() < pair[1].ids(), "{system}: {pair:?}");
            }
            for pad in pads {
                assert!(
                    usize::from(pad.layout) < layouts::LAYOUTS.len(),
                    "{system}: {pad:?}"
                );
            }
        }
    }

    #[test]
    fn every_layout_in_the_pool_is_used() {
        let mut used = vec![false; layouts::LAYOUTS.len()];
        for system in SYSTEMS {
            for pad in pads_of(system) {
                used[usize::from(pad.layout)] = true;
            }
        }
        assert!(used.iter().all(|&used| used));
    }

    #[test]
    fn the_sega_six_button_pad_has_its_linux_layout() {
        // SDL's built-in entry 03000000a30c00002400000011010000: a:b2, b:b1,
        // x:b3, y:b0, leftshoulder:b6, rightshoulder:b4, lefttrigger:b7,
        // righttrigger:b5, start:b9, leftx:a0, lefty:a1.
        let ids = DeviceIds {
            vendor: 0x0ca3,
            product: 0x0024,
        };
        let layout = find_layout(DesktopSystem::Linux, ids).expect("known on Linux");
        let source = |button: ControllerButton| layout.buttons[button.index()];
        assert_eq!(source(ControllerButton::South), ElementSource::Button(2));
        assert_eq!(source(ControllerButton::East), ElementSource::Button(1));
        assert_eq!(source(ControllerButton::West), ElementSource::Button(3));
        assert_eq!(source(ControllerButton::North), ElementSource::Button(0));
        assert_eq!(
            source(ControllerButton::LeftShoulder),
            ElementSource::Button(6)
        );
        assert_eq!(
            source(ControllerButton::RightTrigger),
            ElementSource::Button(5)
        );
        assert_eq!(source(ControllerButton::Start), ElementSource::Button(9));
        assert_eq!(source(ControllerButton::Select), ElementSource::Unbound);
        assert_eq!(
            layout.stick_halves[..4],
            [
                ElementSource::NegativeHalf(0),
                ElementSource::PositiveHalf(0),
                ElementSource::NegativeHalf(1),
                ElementSource::PositiveHalf(1),
            ]
        );
    }

    #[test]
    fn a_pad_missing_from_a_table_has_no_layout() {
        let unknown = DeviceIds {
            vendor: 0xffff,
            product: 0xfffe,
        };
        for system in SYSTEMS {
            assert_eq!(find_layout(system, unknown), None);
        }
    }

    #[test]
    fn a_pad_whose_entries_disagree_is_left_out() {
        // On Windows SDL_GameControllerDB maps `0e8f:3013` as one adapter and
        // SDL's list as another, under the same versionless GUID.
        let adapter = DeviceIds {
            vendor: 0x0e8f,
            product: 0x3013,
        };
        assert_eq!(find_layout(DesktopSystem::Windows, adapter), None);
    }
}
