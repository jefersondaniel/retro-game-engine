//! Where a pad keeps its right stick, triggers and face buttons, for pads
//! Android's own layout files don't settle (ADR 0054).
//!
//! A pad with no layout file keeps its kernel's axes and buttons. Some of those
//! have all of `Z`, `RZ`, `RX` and `RY` and no trigger axes, with the stick on
//! one pair and the triggers on the other, and nothing Android reports says
//! which. This follows SDL: `RX`/`RY` is the stick unless the pad is listed. An
//! unlisted pad is then corrected by watching where its axes settle after they
//! move, because a stick returns to 0 and a trigger to -1.
//!
//! The lists are the Android entries of SDL's `SDL_gamepad_db.h` (d6fbbbe, zlib
//! licence, Copyright (C) Sam Lantinga) that differ from these defaults.

use std::time::Duration;

use super::{axis, AxisSet, DeviceInfo};

/// Pads with the stick on `Z`/`RZ` and triggers on `RX`/`RY`.
const STICK_ON_Z_PADS: [((u16, u16), KeyLayout); 5] = [
    ((0x02d6, 0x89e5), KeyLayout::Standard), // GPD XD Plus
    ((0x0955, 0x7214), KeyLayout::Standard), // NVIDIA Controller v01.04
    ((0x054c, 0x05c4), KeyLayout::RawPs4),   // PS4 Controller
    ((0x054c, 0x09cc), KeyLayout::RawPs4),   // PS4 Controller
    ((0x054c, 0x0ce6), KeyLayout::RawPs5),   // PS5 Controller
];

/// Pads that name their face buttons by label, with `BUTTON_B` at the south.
const FACES_BY_LABEL_PADS: [(u16, u16); 16] = [
    (0x0583, 0x2060), // iBuffalo SNES Controller
    (0x2002, 0x9000), // 8BitDo NES30 Pro
    (0x2820, 0x0009), // 8BitDo SNES30 Gamepad
    (0x2dc8, 0x0651), // 8BitDo M30 Gamepad
    (0x2dc8, 0x2862), // 8BitDo SN30 Gamepad
    (0x2dc8, 0x2865), // 8BitDo N30 Pro 2
    (0x2dc8, 0x3230), // 8BitDo Zero 2
    (0x2dc8, 0x5006), // 8BitDo M30 Gamepad
    (0x2dc8, 0x6000), // 8BitDo SF30 Pro
    (0x2dc8, 0x6001), // 8BitDo SN30 Pro
    (0x2dc8, 0x6002), // 8BitDo SN30 Pro+
    (0x2dc8, 0x6100), // 8BitDo SF30 Pro
    (0x2dc8, 0x9012), // 8BitDo SN30 Gamepad
    (0x2dc8, 0x9015), // 8BitDo N30 Pro 2
    (0x2dc8, 0x9018), // 8BitDo Zero 2
    (0x3820, 0x0009), // 8BitDo NES30 Pro
];

// android.view.KeyEvent key codes this file moves around.
const A: u32 = 96;
const B: u32 = 97;
const C: u32 = 98;
const X: u32 = 99;
const Y: u32 = 100;
const Z: u32 = 101;
const L1: u32 = 102;
const R1: u32 = 103;
const L2: u32 = 104;
const R2: u32 = 105;
const THUMB_L: u32 = 106;
const THUMB_R: u32 = 107;
const START: u32 = 108;
const SELECT: u32 = 109;

/// How a pad's key codes differ from Android's standard layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum KeyLayout {
    Standard,
    FacesByLabel,
    /// A Sony pad with no layout file: its HID buttons in order, as `Generic.kl`
    /// names them. Square, Cross, Circle and Triangle are A, B, C and X, and it
    /// continues from there. Only with the axes that show there is no layout file.
    RawPs4,
    /// As `RawPs4`, but SDL lists the face buttons in the standard order.
    RawPs5,
}

impl KeyLayout {
    /// The key code a pad with Android's standard layout would have sent.
    pub(super) fn standard_key(self, keycode: u32) -> u32 {
        let raw_rest = |keycode| match keycode {
            Y => L1,
            Z => R1,
            L1 => L2,
            R1 => R2,
            L2 => SELECT,
            R2 => START,
            SELECT => THUMB_L,
            START => THUMB_R,
            other => other,
        };
        match self {
            Self::Standard => keycode,
            Self::FacesByLabel => match keycode {
                A => B,
                B => A,
                X => Y,
                Y => X,
                other => other,
            },
            Self::RawPs4 => match keycode {
                A => X,
                B => A,
                C => B,
                X => Y,
                other => raw_rest(other),
            },
            Self::RawPs5 => match keycode {
                C => Y,
                other => raw_rest(other),
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct PadLayout {
    pub(super) keys: KeyLayout,
    pub(super) right_stick: (i32, i32),
    /// Trigger axes that rest at -1, not at the 0 of proper trigger axes.
    pub(super) centered_triggers: Option<(i32, i32)>,
    /// Nothing has told the two axis pairs apart yet: see `AxisWatch`.
    pub(super) undecided: bool,
}

const RX_RY: (i32, i32) = (axis::RX, axis::RY);
const Z_RZ: (i32, i32) = (axis::Z, axis::RZ);

impl PadLayout {
    pub(super) fn of(info: &DeviceInfo) -> Self {
        let id = (info.vendor_id, info.product_id);
        let keys = if FACES_BY_LABEL_PADS.contains(&id) {
            KeyLayout::FacesByLabel
        } else {
            KeyLayout::Standard
        };
        let axes = info.axes;
        let has = |axes: AxisSet, pair: (i32, i32)| axes.has(pair.0) && axes.has(pair.1);
        let has_trigger_axes = [axis::LTRIGGER, axis::RTRIGGER, axis::GAS, axis::BRAKE]
            .iter()
            .any(|&axis| axes.has(axis));
        if has(axes, Z_RZ) && has(axes, RX_RY) && !has_trigger_axes {
            let known = STICK_ON_Z_PADS.iter().find(|(pad, _)| *pad == id);
            return match known {
                Some(&(_, keys)) => Self {
                    keys,
                    right_stick: Z_RZ,
                    centered_triggers: Some(RX_RY),
                    undecided: false,
                },
                None => Self {
                    keys,
                    right_stick: RX_RY,
                    centered_triggers: Some(Z_RZ),
                    undecided: true,
                },
            };
        }
        Self {
            keys,
            right_stick: if !has(axes, Z_RZ) && has(axes, RX_RY) {
                RX_RY
            } else {
                Z_RZ
            },
            centered_triggers: None,
            undecided: false,
        }
    }

    fn with_stick_on(self, pair: (i32, i32)) -> Self {
        let (right_stick, triggers) = if pair == Z_RZ {
            (Z_RZ, RX_RY)
        } else {
            (RX_RY, Z_RZ)
        };
        Self {
            right_stick,
            centered_triggers: Some(triggers),
            ..self
        }
    }
}

/// How far an axis must travel to count as used: android reads an untouched
/// trigger as 0, not -1, so resting at 0 means nothing until it has moved.
const MOVED: f32 = 0.5;
const AT_CENTER: f32 = 0.15;
const AT_MINUS_ONE: f32 = -0.95;
/// A stick returning to center is close to proof, and a half-pressed trigger
/// rarely rests there, so this settles the layout for good.
const CENTER_SETTLE: Duration = Duration::from_millis(500);
/// A stick can be held hard over, so this one only changes the guess. A stick
/// wrongly taken for a trigger still proves itself when it next returns to center.
const MINUS_ONE_SETTLE: Duration = Duration::from_secs(1);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Rest {
    #[default]
    Center,
    MinusOne,
    Elsewhere,
}

#[derive(Debug, Clone, Copy, Default)]
struct WatchedAxis {
    value: f32,
    rest: Rest,
    since: Duration,
    moved: bool,
}

/// Watches `Z`, `RZ`, `RX` and `RY` of an undecided pad.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct AxisWatch {
    axes: [WatchedAxis; 4],
}

const WATCHED: [i32; 4] = [axis::Z, axis::RZ, axis::RX, axis::RY];

impl AxisWatch {
    pub(super) fn observe(&mut self, read: &impl Fn(i32) -> f32, time: Duration) {
        for (watched, axis) in self.axes.iter_mut().zip(WATCHED) {
            let value = read(axis);
            let rest = if value.abs() < AT_CENTER {
                Rest::Center
            } else if value < AT_MINUS_ONE {
                Rest::MinusOne
            } else {
                Rest::Elsewhere
            };
            if rest != watched.rest {
                watched.rest = rest;
                watched.since = time;
            }
            watched.value = value;
            watched.moved |= value.abs() > MOVED;
        }
    }

    /// The latest value of a watched axis.
    pub(super) fn value(&self, axis: i32) -> f32 {
        WATCHED
            .iter()
            .position(|&watched| watched == axis)
            .map_or(0.0, |index| self.axes[index].value)
    }

    /// Apply what the axes have shown so far. Returns whether the stick moved.
    pub(super) fn update(&self, layout: &mut PadLayout, now: Duration) -> bool {
        let settled = |index: usize, rest: Rest, wait: Duration| {
            let watched = self.axes[index];
            watched.moved && watched.rest == rest && now.saturating_sub(watched.since) >= wait
        };
        let pair_settled = |first: usize, rest: Rest, wait: Duration| {
            settled(first, rest, wait) || settled(first + 1, rest, wait)
        };
        let stick = if pair_settled(0, Rest::Center, CENTER_SETTLE) {
            layout.undecided = false;
            Z_RZ
        } else if pair_settled(2, Rest::Center, CENTER_SETTLE) {
            layout.undecided = false;
            RX_RY
        } else if pair_settled(0, Rest::MinusOne, MINUS_ONE_SETTLE) {
            RX_RY
        } else if pair_settled(2, Rest::MinusOne, MINUS_ONE_SETTLE) {
            Z_RZ
        } else {
            return false;
        };
        let changed = layout.right_stick != stick;
        *layout = layout.with_stick_on(stick);
        changed
    }
}
