//! Reading a browser pad through its layout from the known-pad tables.
//!
//! A layout (`known_layouts.rs`) names SDL's elements: SDL's button, axis and
//! hat numbers on the system the entry was made for. This module holds the
//! rules that turn them into the browser's `buttons` and `axes` on that
//! system, applied once when the pad connects (`KnownGamepad::resolve`):
//!
//! - **Buttons** `bN` are the browser's `buttons[N]` on every system.
//!   Chromium and Firefox number a Linux pad's buttons as joydev does, which
//!   is SDL's order; on Windows and macOS both number HID buttons by usage,
//!   as SDL's DirectInput and IOKit backends do for pads with no gaps.
//! - **Axes** `aN` on Linux are the browser's `axes[N]`: joydev numbers every
//!   axis by its evdev code, as SDL does for axes before the hats. On Windows
//!   and macOS browsers index an axis by its HID usage (X is 0, Y 1, Z 2, Rx
//!   3, Ry 4, Rz 5), while SDL counts only the axes a pad has, so only `a0`
//!   and `a1` are the same there (`HID_MATCHING_AXES`); bindings on other
//!   axes are dropped. When that leaves the left stick unbound and nothing
//!   reads `a0` or `a1`, the left stick reads axes 0 and 1, as the generic
//!   layout does: some pads (`0079:0011`, a common USB pad) have their D-pad
//!   on SDL's `a3`/`a4` there, which are the browser's X and Y. An axis the
//!   generic layout has taken for a hat (below) reads centred.
//! - **Hat 0** (`h0.1` up, `h0.2` right, `h0.4` down, `h0.8` left):
//!   - On Windows and macOS browsers give a hat as one axis (usually 9),
//!     found as the generic layout finds it (`generic_gamepad.rs`).
//!   - On Linux joydev gives a hat as two axes, X then Y, reading -1, 0 or 1,
//!     after the axes with lower evdev codes. Hat 0 is read only when the
//!     pad's shape names one pair: exactly two axes past the highest axis
//!     the layout binds. Then a bound stick is never read as the hat; with
//!     more axes past it (a second hat, unbound sticks) more than one pair
//!     fits, and no hat is read. The pair is also ruled out, until the pad
//!     reconnects, the first time it reads a value a hat can't (an unbound
//!     stick where the entry expects a hat).
//!   - Without such a hat, hat bindings are dropped: the D-pad reads
//!     released, as the generic layout reads such a pad.
//! - A **button bound to an axis** is pressed once the axis is past the
//!   middle of the range it is bound to, as in SDL: beyond 0 for a whole
//!   axis, beyond half for a half axis. A **stick half** reads how far its
//!   source is pushed, from 0 to 1, and the stick is the positive half less
//!   the negative one.
//!
//! What a layout doesn't bind reads released or centred; the tables leave
//! out elements the engine has no button for. None of this is checked on
//! hardware yet, on any system (ADR 0078).
//!
//! Reading a frame allocates nothing and parses nothing, and reads each
//! browser axis at most once (`AxisReads`): a whole stick binding and a
//! D-pad on two halves of one axis read it once, not once per half, since
//! each read crosses from wasm into JavaScript.

use super::desktop_system::DesktopSystem;
use super::gamepad_ids::DeviceIds;
use super::generic_gamepad::GenericGamepad;
use super::hat_directions::HatDirections;
use super::known_layouts::{find_layout, ElementSource, KnownLayout, STICK_HALVES};
use engine_core::{host::controller::HostControllerFrame, ControllerAxis, ControllerButton};

/// Axes whose SDL number is their browser index on Windows and macOS: X and
/// Y, the first two HID usages, which a pad with sticks always has.
const HID_MATCHING_AXES: u32 = 2;

/// The left stick's halves as the generic layout reads them: axes 0 and 1.
const GENERIC_LEFT_STICK: [ElementSource; 4] = [
    ElementSource::NegativeHalf(0),
    ElementSource::PositiveHalf(0),
    ElementSource::NegativeHalf(1),
    ElementSource::PositiveHalf(1),
];

/// How far a source must be pushed, from 0 to 1, for a button bound to it
/// to be pressed: the middle of its range.
const PRESS_POINT: f32 = 0.5;

/// Axes `AxisReads` keeps a frame's value for. Browsers give a pad far fewer
/// (Chromium at most 16); one past this is read every time it is used.
const READ_ONCE_AXES: u32 = u32::BITS;

/// How far a Linux hat axis may be from -1, 0 or 1. Joydev reports a hat
/// at exactly those, while a moving stick passes between them.
const HAT_VALUE_TOLERANCE: f32 = 0.01;

/// A pad with a known layout, translated for the browser's system.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct KnownGamepad {
    system: DesktopSystem,
    ids: DeviceIds,
    buttons: [ElementSource; ControllerButton::COUNT],
    stick_halves: [ElementSource; STICK_HALVES],
    hat: HatInput,
}

/// Where hat 0 is read from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HatInput {
    /// The layout binds no hat, or the pad has nowhere to read it from.
    Absent,
    /// Linux: the two axes right after the bound ones, X then Y; ruled out
    /// once one reads a value no hat does.
    AxisPair { x: u32, y: u32, ruled_out: bool },
    /// Windows and macOS: the axis the generic layout takes for a hat.
    HatAxis,
}

impl KnownGamepad {
    /// The pad's layout on `system`, for a pad with `axis_count` axes, or
    /// `None` when the tables don't know it.
    pub(super) fn resolve(system: DesktopSystem, ids: DeviceIds, axis_count: u32) -> Option<Self> {
        find_layout(system, ids).map(|layout| Self::from_layout(system, ids, layout, axis_count))
    }

    fn from_layout(
        system: DesktopSystem,
        ids: DeviceIds,
        layout: &KnownLayout,
        axis_count: u32,
    ) -> Self {
        let binds_hat = layout
            .sources()
            .any(|source| matches!(source, ElementSource::Hat(_)));
        let hat = match system {
            _ if !binds_hat => HatInput::Absent,
            DesktopSystem::Linux => {
                let first_free = layout
                    .sources()
                    .filter_map(ElementSource::axis)
                    .max()
                    .map_or(0, |highest| highest + 1);
                if axis_count == first_free + 2 {
                    HatInput::AxisPair {
                        x: first_free,
                        y: first_free + 1,
                        ruled_out: false,
                    }
                } else {
                    HatInput::Absent
                }
            }
            DesktopSystem::Windows | DesktopSystem::MacOs => HatInput::HatAxis,
        };
        let readable = |source: ElementSource| match source {
            ElementSource::Hat(_) if hat == HatInput::Absent => ElementSource::Unbound,
            _ if system != DesktopSystem::Linux
                && source.axis().is_some_and(|axis| axis >= HID_MATCHING_AXES) =>
            {
                ElementSource::Unbound
            }
            _ => source,
        };
        let mut known = Self {
            system,
            ids,
            buttons: layout.buttons.map(readable),
            stick_halves: layout.stick_halves.map(readable),
            hat,
        };
        // On Windows and macOS only axes 0 and 1 are left; see the module
        // docs for when they become the left stick.
        let reads_an_axis = known
            .buttons
            .iter()
            .chain(&known.stick_halves)
            .any(|source| source.axis().is_some());
        let left_stick = &mut known.stick_halves[..GENERIC_LEFT_STICK.len()];
        if system != DesktopSystem::Linux
            && !reads_an_axis
            && left_stick
                .iter()
                .all(|&source| source == ElementSource::Unbound)
        {
            left_stick.copy_from_slice(&GENERIC_LEFT_STICK);
        }
        known
    }

    pub(super) fn system(&self) -> DesktopSystem {
        self.system
    }

    pub(super) fn ids(&self) -> DeviceIds {
        self.ids
    }

    /// One frame of the pad, from its button and axis readers and its axis
    /// count. `generic` is the slot's hat detection, used on Windows and
    /// macOS.
    pub(super) fn frame(
        &mut self,
        generic: &mut GenericGamepad,
        mut button_pressed: impl FnMut(u32) -> bool,
        axis_value: impl FnMut(u32) -> f32,
        axis_count: u32,
    ) -> HostControllerFrame {
        let mut axes = AxisReads::new(axis_value);
        let hat = match &mut self.hat {
            HatInput::Absent => HatDirections::NONE,
            HatInput::AxisPair { x, y, ruled_out } => {
                let (x, y) = (axes.value(*x), axes.value(*y));
                *ruled_out |= !is_hat_value(x) || !is_hat_value(y);
                if *ruled_out {
                    HatDirections::NONE
                } else {
                    axis_pair_directions(x, y)
                }
            }
            HatInput::HatAxis => generic.hat_directions(|index| axes.value(index), axis_count),
        };
        let mut axis_value = |index| {
            if generic.is_hat(index) {
                0.0
            } else {
                axes.value(index)
            }
        };
        let mut pushed = |source| magnitude(source, &mut button_pressed, &mut axis_value, hat);

        let mut frame = HostControllerFrame::new();
        for (&button, &source) in ControllerButton::ALL.iter().zip(&self.buttons) {
            frame.set_button(button, pushed(source) > PRESS_POINT);
        }
        for (&axis, halves) in ControllerAxis::ALL
            .iter()
            .zip(self.stick_halves.chunks_exact(2))
        {
            frame.set_normalized_axis(axis, pushed(halves[1]) - pushed(halves[0]));
        }
        frame
    }
}

/// One frame's axis values, each read from the browser the first time it is
/// asked for.
struct AxisReads<Read> {
    read: Read,
    values: [f32; READ_ONCE_AXES as usize],
    /// One bit per axis in `values` that has been read.
    read_axes: u32,
}

impl<Read: FnMut(u32) -> f32> AxisReads<Read> {
    fn new(read: Read) -> Self {
        Self {
            read,
            values: [0.0; READ_ONCE_AXES as usize],
            read_axes: 0,
        }
    }

    fn value(&mut self, index: u32) -> f32 {
        if index >= READ_ONCE_AXES {
            return (self.read)(index);
        }
        let bit = 1 << index;
        if self.read_axes & bit == 0 {
            self.values[index as usize] = (self.read)(index);
            self.read_axes |= bit;
        }
        self.values[index as usize]
    }
}

/// How far `source` is pushed, from 0 (at rest) to 1 (fully).
fn magnitude(
    source: ElementSource,
    button_pressed: &mut impl FnMut(u32) -> bool,
    axis_value: &mut impl FnMut(u32) -> f32,
    hat: HatDirections,
) -> f32 {
    let held = |held: bool| if held { 1.0 } else { 0.0 };
    match source {
        ElementSource::Unbound => 0.0,
        ElementSource::Button(index) => held(button_pressed(index.into())),
        ElementSource::Axis(index) => (axis_value(index.into()) + 1.0) / 2.0,
        ElementSource::InvertedAxis(index) => (1.0 - axis_value(index.into())) / 2.0,
        ElementSource::PositiveHalf(index) => axis_value(index.into()).clamp(0.0, 1.0),
        ElementSource::NegativeHalf(index) => (-axis_value(index.into())).clamp(0.0, 1.0),
        ElementSource::Hat(direction) => held(hat.contains(direction)),
    }
}

fn is_hat_value(value: f32) -> bool {
    (value.round() - value).abs() <= HAT_VALUE_TOLERANCE && value.abs() <= 1.0 + HAT_VALUE_TOLERANCE
}

/// The directions of a hat given as two axes: X negative left, Y negative up.
fn axis_pair_directions(x: f32, y: f32) -> HatDirections {
    let mut directions = HatDirections::NONE;
    for (value, negative, positive) in [
        (x, HatDirections::LEFT, HatDirections::RIGHT),
        (y, HatDirections::UP, HatDirections::DOWN),
    ] {
        if value <= -PRESS_POINT {
            directions = directions.union(negative);
        } else if value >= PRESS_POINT {
            directions = directions.union(positive);
        }
    }
    directions
}

#[cfg(test)]
mod tests {
    use super::*;
    use ElementSource::{Button, Hat, InvertedAxis, NegativeHalf, PositiveHalf, Unbound};

    /// Chromium's value for a released hat axis, above 1.
    const RELEASED_HAT: f32 = 9.0 / 7.0;
    /// Chromium's hat axis pressed right: its third step from up.
    const HAT_RIGHT: f32 = -1.0 + 2.0 * 2.0 / 7.0;
    const IDS: DeviceIds = DeviceIds {
        vendor: 0x1234,
        product: 0x5678,
    };

    /// A layout with the D-pad on hat 0, the left stick on `a0`/`a1` and the
    /// right one on `a2`/`a3~`; the triggers on half axes `+a4` and `-a4`.
    fn layout() -> KnownLayout {
        let mut buttons = [Unbound; ControllerButton::COUNT];
        let mut bind = |button: ControllerButton, source| buttons[button.index()] = source;
        bind(ControllerButton::South, Button(2));
        bind(ControllerButton::East, Button(1));
        bind(ControllerButton::LeftTrigger, PositiveHalf(4));
        bind(ControllerButton::RightTrigger, NegativeHalf(4));
        bind(ControllerButton::DpadUp, Hat(HatDirections::UP));
        bind(ControllerButton::DpadRight, Hat(HatDirections::RIGHT));
        bind(ControllerButton::DpadDown, Hat(HatDirections::DOWN));
        bind(ControllerButton::DpadLeft, Hat(HatDirections::LEFT));
        KnownLayout {
            buttons,
            stick_halves: [
                NegativeHalf(0),
                PositiveHalf(0),
                NegativeHalf(1),
                PositiveHalf(1),
                NegativeHalf(2),
                PositiveHalf(2),
                PositiveHalf(3),
                NegativeHalf(3),
            ],
        }
    }

    /// A layout with the D-pad on the two halves of axes 0 and 1, as many
    /// arcade sticks report it.
    fn half_axis_dpad() -> KnownLayout {
        let mut buttons = [Unbound; ControllerButton::COUNT];
        buttons[ControllerButton::DpadLeft.index()] = NegativeHalf(0);
        buttons[ControllerButton::DpadRight.index()] = PositiveHalf(0);
        buttons[ControllerButton::DpadUp.index()] = NegativeHalf(1);
        buttons[ControllerButton::DpadDown.index()] = PositiveHalf(1);
        buttons[ControllerButton::Select.index()] = InvertedAxis(2);
        KnownLayout {
            buttons,
            stick_halves: [Unbound; STICK_HALVES],
        }
    }

    fn read(
        pad: &mut KnownGamepad,
        generic: &mut GenericGamepad,
        buttons: &[u32],
        axes: &[f32],
    ) -> HostControllerFrame {
        pad.frame(
            generic,
            |index| buttons.contains(&index),
            |index| axes.get(index as usize).copied().unwrap_or(0.0),
            axes.len() as u32,
        )
    }

    fn pad(system: DesktopSystem, layout: &KnownLayout, axis_count: usize) -> KnownGamepad {
        KnownGamepad::from_layout(system, IDS, layout, axis_count as u32)
    }

    #[test]
    fn buttons_follow_the_layout() {
        let axes = [0.0; 7];
        let mut pad = pad(DesktopSystem::Linux, &layout(), axes.len());
        let mut generic = GenericGamepad::default();
        let frame = read(&mut pad, &mut generic, &[2], &axes);
        assert!(frame.button(ControllerButton::South));
        assert!(!frame.button(ControllerButton::East));
        let frame = read(&mut pad, &mut generic, &[0, 1], &axes);
        assert!(frame.button(ControllerButton::East));
        assert!(!frame.button(ControllerButton::West), "unbound");
        assert!(!frame.button(ControllerButton::South));
    }

    #[test]
    fn a_dpad_on_half_axes_presses_past_the_middle() {
        let mut pad = pad(DesktopSystem::Linux, &half_axis_dpad(), 3);
        let mut generic = GenericGamepad::default();
        let frame = read(&mut pad, &mut generic, &[], &[-1.0, 1.0, 0.0]);
        assert!(frame.button(ControllerButton::DpadLeft));
        assert!(frame.button(ControllerButton::DpadDown));
        assert!(!frame.button(ControllerButton::DpadRight));
        assert!(!frame.button(ControllerButton::DpadUp));
        let frame = read(&mut pad, &mut generic, &[], &[-0.4, 0.4, 0.0]);
        assert!(!frame.button(ControllerButton::DpadLeft), "not past half");
        assert!(!frame.button(ControllerButton::DpadDown));
        assert!(!frame.button(ControllerButton::Select), "a resting axis");
        let frame = read(&mut pad, &mut generic, &[], &[0.0, 0.0, -0.5]);
        assert!(frame.button(ControllerButton::Select), "inverted, past 0");
    }

    #[test]
    fn sticks_read_their_halves_and_an_inverted_axis_flips() {
        let axes = [-0.75, 0.5, 0.25, 0.6, 0.0, 0.0, 0.0];
        let mut pad = pad(DesktopSystem::Linux, &layout(), axes.len());
        let frame = read(&mut pad, &mut GenericGamepad::default(), &[], &axes);
        assert_eq!(frame.axis(ControllerAxis::LeftX), -0.75);
        assert_eq!(frame.axis(ControllerAxis::LeftY), 0.5);
        assert_eq!(frame.axis(ControllerAxis::RightX), 0.25);
        assert_eq!(frame.axis(ControllerAxis::RightY), -0.6, "a3~");
    }

    #[test]
    fn half_axis_triggers_press_past_half() {
        let mut axes = [0.0; 7];
        let mut pad = pad(DesktopSystem::Linux, &layout(), axes.len());
        let mut generic = GenericGamepad::default();
        axes[4] = 0.9;
        let frame = read(&mut pad, &mut generic, &[], &axes);
        assert!(frame.button(ControllerButton::LeftTrigger));
        assert!(!frame.button(ControllerButton::RightTrigger));
        axes[4] = -0.9;
        let frame = read(&mut pad, &mut generic, &[], &axes);
        assert!(frame.button(ControllerButton::RightTrigger));
    }

    #[test]
    fn a_linux_hat_is_the_pair_after_the_bound_axes() {
        // Axes 0-4 are bound; joydev puts the hat's X and Y at 5 and 6.
        let mut axes = [0.0; 7];
        let mut pad = pad(DesktopSystem::Linux, &layout(), axes.len());
        let mut generic = GenericGamepad::default();
        axes[5] = 1.0;
        axes[6] = -1.0;
        let frame = read(&mut pad, &mut generic, &[], &axes);
        assert!(frame.button(ControllerButton::DpadRight));
        assert!(frame.button(ControllerButton::DpadUp));
        assert!(!frame.button(ControllerButton::DpadLeft));
        axes[5] = 0.0;
        axes[6] = 1.0;
        let frame = read(&mut pad, &mut generic, &[], &axes);
        assert_eq!(
            [
                frame.button(ControllerButton::DpadDown),
                frame.button(ControllerButton::DpadRight)
            ],
            [true, false]
        );
    }

    #[test]
    fn a_linux_pad_with_two_hats_reads_neither() {
        // Sticks on axes 0 and 1, then hat 0 at 2 and 3 and hat 1 at 4 and
        // 5: more than one pair fits past the bound axes.
        let mut buttons = [Unbound; ControllerButton::COUNT];
        buttons[ControllerButton::DpadUp.index()] = Hat(HatDirections::UP);
        buttons[ControllerButton::DpadRight.index()] = Hat(HatDirections::RIGHT);
        let mut stick_halves = [Unbound; STICK_HALVES];
        stick_halves[..4].copy_from_slice(&GENERIC_LEFT_STICK);
        let layout = KnownLayout {
            buttons,
            stick_halves,
        };
        let mut axes = [0.0; 6];
        let mut pad = pad(DesktopSystem::Linux, &layout, axes.len());
        let mut generic = GenericGamepad::default();
        for hat_x in [2, 4] {
            axes = [0.0; 6];
            axes[hat_x] = 1.0;
            axes[hat_x + 1] = -1.0;
            let frame = read(&mut pad, &mut generic, &[], &axes);
            assert!(!frame.button(ControllerButton::DpadRight), "hat at {hat_x}");
            assert!(!frame.button(ControllerButton::DpadUp), "hat at {hat_x}");
        }
    }

    #[test]
    fn each_axis_is_read_once_a_frame() {
        // Whole sticks on axes 0-3, a D-pad on the halves of axis 6.
        let mut layout = layout();
        layout.buttons[ControllerButton::DpadLeft.index()] = NegativeHalf(6);
        layout.buttons[ControllerButton::DpadRight.index()] = PositiveHalf(6);
        let axes = [0.5, -0.5, 0.25, 0.0, 0.0, 0.0, -1.0];
        let mut pad = pad(DesktopSystem::Linux, &layout, axes.len());
        let mut reads = [0; 7];
        let frame = pad.frame(
            &mut GenericGamepad::default(),
            |_| false,
            |index| {
                reads[index as usize] += 1;
                axes[index as usize]
            },
            axes.len() as u32,
        );
        assert!(frame.button(ControllerButton::DpadLeft));
        assert_eq!(frame.axis(ControllerAxis::LeftX), 0.5);
        assert_eq!(reads, [1, 1, 1, 1, 1, 0, 1]);
    }

    #[test]
    fn a_linux_pad_with_no_room_for_the_hat_reads_no_hat() {
        // Only the bound axes: the last two are the right stick and a
        // trigger axis, never the hat.
        let mut axes = [0.0; 5];
        let mut pad = pad(DesktopSystem::Linux, &layout(), axes.len());
        axes[3] = -1.0;
        axes[4] = 1.0;
        let frame = read(&mut pad, &mut GenericGamepad::default(), &[], &axes);
        assert!(!frame.button(ControllerButton::DpadUp));
        assert!(!frame.button(ControllerButton::DpadLeft));
        assert!(!frame.button(ControllerButton::DpadRight));
    }

    #[test]
    fn a_linux_stick_in_the_hats_place_is_ruled_out() {
        let mut axes = [0.0; 7];
        let mut pad = pad(DesktopSystem::Linux, &layout(), axes.len());
        let mut generic = GenericGamepad::default();
        axes[5] = 0.3;
        read(&mut pad, &mut generic, &[], &axes);
        axes[5] = 1.0;
        let frame = read(&mut pad, &mut generic, &[], &axes);
        assert!(!frame.button(ControllerButton::DpadRight), "a stick");
    }

    #[test]
    fn a_windows_hat_axis_is_found_as_the_generic_layout_finds_it() {
        let mut axes = [0.0; 10];
        let mut pad = pad(DesktopSystem::Windows, &layout(), axes.len());
        let mut generic = GenericGamepad::default();
        axes[9] = RELEASED_HAT;
        assert_eq!(
            read(&mut pad, &mut generic, &[], &axes),
            HostControllerFrame::new()
        );
        axes[9] = HAT_RIGHT;
        let frame = read(&mut pad, &mut generic, &[], &axes);
        assert!(frame.button(ControllerButton::DpadRight));
        assert!(!frame.button(ControllerButton::DpadUp));
    }

    #[test]
    fn windows_and_macos_drop_axes_past_y() {
        let axes = [-0.75, 0.5, 0.25, 0.6, 0.9, 0.0, 0.0, 0.0, 0.0, RELEASED_HAT];
        for system in [DesktopSystem::Windows, DesktopSystem::MacOs] {
            let mut pad = pad(system, &layout(), axes.len());
            let frame = read(&mut pad, &mut GenericGamepad::default(), &[], &axes);
            assert_eq!(frame.axis(ControllerAxis::LeftX), -0.75, "{system}");
            assert_eq!(frame.axis(ControllerAxis::LeftY), 0.5, "{system}");
            assert_eq!(frame.axis(ControllerAxis::RightX), 0.0, "{system}");
            assert_eq!(frame.axis(ControllerAxis::RightY), 0.0, "{system}");
            assert!(!frame.button(ControllerButton::LeftTrigger), "{system}");
        }
    }

    #[test]
    fn a_dpad_on_dropped_axes_leaves_x_and_y_to_the_left_stick() {
        // As SDL maps 0079:0011 on Windows: the D-pad on `a3`/`a4`, which a
        // browser gives as X and Y, and no stick.
        let mut buttons = [Unbound; ControllerButton::COUNT];
        buttons[ControllerButton::South.index()] = Button(1);
        buttons[ControllerButton::DpadLeft.index()] = NegativeHalf(3);
        buttons[ControllerButton::DpadRight.index()] = PositiveHalf(3);
        let layout = KnownLayout {
            buttons,
            stick_halves: [Unbound; STICK_HALVES],
        };
        let axes = [-1.0, 1.0, 0.0, 0.0, 0.0];
        let mut windows = pad(DesktopSystem::Windows, &layout, axes.len());
        let frame = read(&mut windows, &mut GenericGamepad::default(), &[], &axes);
        assert_eq!(frame.axis(ControllerAxis::LeftX), -1.0);
        assert_eq!(frame.axis(ControllerAxis::LeftY), 1.0);
        assert!(!frame.button(ControllerButton::DpadLeft), "dropped");

        let mut linux = pad(DesktopSystem::Linux, &layout, axes.len());
        let frame = read(&mut linux, &mut GenericGamepad::default(), &[], &axes);
        assert_eq!(frame.axis(ControllerAxis::LeftX), 0.0, "SDL's axes");
    }

    #[test]
    fn an_axis_taken_for_a_hat_reads_centred() {
        let mut pad = pad(DesktopSystem::Windows, &layout(), 2);
        let mut generic = GenericGamepad::default();
        read(&mut pad, &mut generic, &[], &[RELEASED_HAT, 0.0]);
        let frame = read(&mut pad, &mut generic, &[], &[HAT_RIGHT, 0.0]);
        assert_eq!(frame.axis(ControllerAxis::LeftX), 0.0);
        assert!(frame.button(ControllerButton::DpadRight));
    }

    #[test]
    fn hat_values_are_minus_one_zero_and_one() {
        for value in [-1.0, 0.0, 1.0, 0.005] {
            assert!(is_hat_value(value), "{value}");
        }
        for value in [0.5, -0.3, 1.5, f32::NAN] {
            assert!(!is_hat_value(value), "{value}");
        }
    }
}
