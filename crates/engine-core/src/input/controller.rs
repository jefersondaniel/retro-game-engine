//! Raw controller vocabulary and per-slot controller snapshots.
//!
//! Every host reports its pads in one physical layout (the W3C standard
//! gamepad, which matches XInput, gilrs, and the RetroPad): face buttons by
//! position, shoulders, digital triggers, Select/Start, stick clicks, and
//! the d-pad, plus two sticks normalized to `-1.0..=1.0` with Y growing
//! downward. Games read them through `ctx.input.controllers()` to build their
//! own mappings or "press a button" capture screens. The default mapping into
//! `PlayerButton`s lives in `host::controller`; slot-to-player assignment is
//! runtime data on `SampledInputs`.

use super::ButtonState;

/// Most controller slots a host reports.
pub const MAX_CONTROLLERS: usize = 16;

/// A host controller slot: a desktop, Android or iOS pad, a browser gamepad
/// index, or a libretro port. Slots are stable while a pad stays connected and are never
/// compacted when another pad disconnects.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ControllerSlot(usize);

impl ControllerSlot {
    /// The slot with this zero-based index. Indices at or above
    /// [`MAX_CONTROLLERS`] are never connected.
    pub const fn from_index(index: usize) -> Self {
        Self(index)
    }

    /// The slot's zero-based index.
    pub const fn index(self) -> usize {
        self.0
    }
}

macro_rules! controller_buttons {
    ($($(#[$doc:meta])* $button:ident,)*) => {
        /// A physical controller button, named by position on a standard pad.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        #[repr(u8)]
        pub enum ControllerButton {
            $($(#[$doc])* $button,)*
        }

        impl ControllerButton {
            /// Every button, in index order.
            pub const ALL: &'static [Self] = &[$(Self::$button,)*];
            /// How many buttons there are.
            pub const COUNT: usize = Self::ALL.len();
        }
    };
}

controller_buttons! {
    /// Bottom face button (Xbox A, PlayStation Cross, RetroPad B).
    South,
    /// Right face button (Xbox B, PlayStation Circle, RetroPad A).
    East,
    /// Left face button (Xbox X, PlayStation Square, RetroPad Y).
    West,
    /// Top face button (Xbox Y, PlayStation Triangle, RetroPad X).
    North,
    /// Upper left shoulder button (L1, LB).
    LeftShoulder,
    /// Upper right shoulder button (R1, RB).
    RightShoulder,
    /// Read as pressed past the host's trigger threshold.
    LeftTrigger,
    /// Read as pressed past the host's trigger threshold.
    RightTrigger,
    /// Left center button (Back, View, Share, Select).
    Select,
    /// Right center button (Start, Menu, Options).
    Start,
    /// Pressing the left stick in.
    LeftStick,
    /// Pressing the right stick in.
    RightStick,
    /// D-pad up.
    DpadUp,
    /// D-pad down.
    DpadDown,
    /// D-pad left.
    DpadLeft,
    /// D-pad right.
    DpadRight,
}

impl ControllerButton {
    /// Dense zero-based position in [`ControllerButton::ALL`].
    pub const fn index(self) -> usize {
        self as usize
    }

    pub(crate) const fn bit(self) -> u32 {
        1 << self.index()
    }
}

const _: () = assert!(ControllerButton::COUNT <= 32);

/// A controller stick axis, normalized to `-1.0..=1.0`. X grows rightward
/// and Y grows downward on every host.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum ControllerAxis {
    /// Left stick, negative left and positive right.
    LeftX,
    /// Left stick, negative up and positive down.
    LeftY,
    /// Right stick, negative left and positive right.
    RightX,
    /// Right stick, negative up and positive down.
    RightY,
}

impl ControllerAxis {
    /// Every axis, in index order.
    pub const ALL: &'static [Self] = &[Self::LeftX, Self::LeftY, Self::RightX, Self::RightY];
    /// How many axes there are.
    pub const COUNT: usize = Self::ALL.len();

    /// Dense zero-based position in [`ControllerAxis::ALL`].
    pub const fn index(self) -> usize {
        self as usize
    }
}

/// One controller slot as sampled for this frame.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct ControllerSnapshot {
    pub(crate) connected: bool,
    pub(crate) name: String,
    pub(crate) rumble: bool,
    pub(crate) down: u32,
    pub(crate) pressed: u32,
    pub(crate) released: u32,
    pub(crate) axes: [f32; ControllerAxis::COUNT],
}

impl ControllerSnapshot {
    /// True while a pad occupies this slot.
    pub fn is_connected(&self) -> bool {
        self.connected
    }

    /// The name the host reports, such as the browser's `Gamepad.id` or the
    /// desktop driver's product name. Empty when the host has none. Names
    /// identify a model, not one physical pad.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// True when the host can rumble this pad through `ctx.rumble`. False
    /// for pads without motors, on hosts without rumble (iOS, macOS,
    /// browsers without the Gamepad haptics API), and for empty slots.
    /// Libretro reports true for every connected port when the frontend
    /// offers rumble, because it cannot tell which pads have motors.
    pub fn has_rumble(&self) -> bool {
        self.rumble
    }

    /// The button's state this frame. If the host observes both ends of a
    /// tap, it reads as pressed and released but not down. Polling can
    /// miss a tap between samples.
    pub fn button(&self, button: ControllerButton) -> ButtonState {
        let bit = button.bit();
        ButtonState::from_edges(
            self.down & bit != 0,
            self.pressed & bit != 0,
            self.released & bit != 0,
        )
    }

    /// The stick axis in `-1.0..=1.0` with no deadzone applied.
    pub fn axis(&self, axis: ControllerAxis) -> f32 {
        self.axes[axis.index()]
    }

    /// The first button pressed this frame, in [`ControllerButton::ALL`]
    /// order. Useful for "press a button" capture.
    pub fn first_pressed(&self) -> Option<ControllerButton> {
        ControllerButton::ALL
            .iter()
            .copied()
            .find(|button| self.pressed & button.bit() != 0)
    }
}

/// Every controller slot, connected or not.
#[derive(Debug, Clone, PartialEq)]
pub struct ControllerSet {
    pub(crate) slots: Vec<ControllerSnapshot>,
}

impl Default for ControllerSet {
    fn default() -> Self {
        Self {
            slots: vec![ControllerSnapshot::default(); MAX_CONTROLLERS],
        }
    }
}

impl ControllerSet {
    /// The slot's snapshot; slots past [`MAX_CONTROLLERS`] read as
    /// disconnected.
    pub fn slot(&self, slot: ControllerSlot) -> &ControllerSnapshot {
        static DISCONNECTED: ControllerSnapshot = ControllerSnapshot {
            connected: false,
            name: String::new(),
            rumble: false,
            down: 0,
            pressed: 0,
            released: 0,
            axes: [0.0; ControllerAxis::COUNT],
        };
        self.slots.get(slot.index()).unwrap_or(&DISCONNECTED)
    }

    /// Connected slots in slot order.
    pub fn connected(&self) -> impl Iterator<Item = (ControllerSlot, &ControllerSnapshot)> {
        self.slots
            .iter()
            .enumerate()
            .filter(|(_, controller)| controller.connected)
            .map(|(index, controller)| (ControllerSlot::from_index(index), controller))
    }
}
