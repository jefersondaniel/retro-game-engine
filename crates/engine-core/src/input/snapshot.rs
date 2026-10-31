//! Input snapshots games read through `ctx.input`, plus host-named write
//! seams.
//!
//! `SampledInputs` holds one frame's sample: player and system buttons after
//! bindings, the pointer, every keyboard key, every controller slot, and the
//! ordered events since the previous frame. The host collector
//! (`host::input::HostInput`) writes it; games only read it.

use std::collections::HashMap;
use std::time::Duration;

use glam::Vec2;

use super::{
    ControlEvent, ControllerSet, DeviceEvent, InputCapabilities, KeyboardSnapshot, PlayerButton,
    PlayerId, PointerButton, SystemButton, ValidatedInputConfig,
};

#[derive(Debug, Clone, PartialEq)]
pub struct SampledInputs {
    pub(crate) system: SystemInputSnapshot,
    pub(crate) players: PlayerInputSet,
    pub(crate) pointer: PointerInputSnapshot,
    pub(crate) text: TextInputSnapshot,
    pub(crate) keyboard: KeyboardSnapshot,
    pub(crate) controllers: ControllerSet,
    pub(crate) control_events: Vec<ControlEvent>,
    pub(crate) control_events_overflowed: bool,
    pub(crate) device_events: Vec<DeviceEvent>,
    pub(crate) device_events_overflowed: bool,
    pub(crate) sample_time: Duration,
    pub(crate) capabilities: InputCapabilities,
    pub(crate) actions: ActionInputSnapshot,
}

impl SampledInputs {
    pub fn empty_for_host_config(input_config: &ValidatedInputConfig) -> Self {
        Self {
            system: SystemInputSnapshot::default(),
            players: PlayerInputSet::empty_for_host_config(input_config),
            pointer: PointerInputSnapshot::default(),
            text: TextInputSnapshot::default(),
            keyboard: KeyboardSnapshot::default(),
            controllers: ControllerSet::default(),
            control_events: Vec::with_capacity(super::MAX_INPUT_EVENTS),
            control_events_overflowed: false,
            device_events: Vec::with_capacity(super::MAX_INPUT_EVENTS),
            device_events_overflowed: false,
            sample_time: Duration::ZERO,
            capabilities: InputCapabilities::new_for_host(),
            actions: ActionInputSnapshot::with_capacity(input_config.action_count()),
        }
    }

    pub fn system(&self) -> &SystemInputSnapshot {
        &self.system
    }

    pub fn players(&self) -> &PlayerInputSet {
        &self.players
    }

    pub fn pointer(&self) -> &PointerInputSnapshot {
        &self.pointer
    }

    pub fn text(&self) -> &TextInputSnapshot {
        &self.text
    }

    pub fn action(&self, name: &str) -> ButtonState {
        self.actions.action(name)
    }

    /// Every keyboard key, bound or not.
    pub fn keyboard(&self) -> &KeyboardSnapshot {
        &self.keyboard
    }

    /// Every controller slot, with raw buttons and sticks.
    pub fn controllers(&self) -> &ControllerSet {
        &self.controllers
    }

    /// Player and system button changes since the previous frame, oldest
    /// first, whatever key or pad moved them. Read these for gameplay and
    /// menus when order or timing within a frame matters (button
    /// sequences, a fixed tick). A tap shorter than a frame appears as a
    /// press and a release.
    pub fn control_events(&self) -> &[ControlEvent] {
        &self.control_events
    }

    /// True when more than [`MAX_INPUT_EVENTS`](super::MAX_INPUT_EVENTS)
    /// player and system events happened since the previous frame and
    /// [`control_events`](Self::control_events) was cut short.
    pub fn control_events_overflowed(&self) -> bool {
        self.control_events_overflowed
    }

    /// Physical key and controller changes since the previous frame,
    /// oldest first, before any binding: keys, pad buttons, and pads
    /// connecting or leaving. Read these for controls screens and
    /// developer shortcuts, where the device matters rather than the
    /// player.
    pub fn device_events(&self) -> &[DeviceEvent] {
        &self.device_events
    }

    /// True when more than [`MAX_INPUT_EVENTS`](super::MAX_INPUT_EVENTS)
    /// device events happened since the previous frame and
    /// [`device_events`](Self::device_events) was cut short.
    pub fn device_events_overflowed(&self) -> bool {
        self.device_events_overflowed
    }

    /// When the host took this sample, on the clock event times use. Only
    /// differences between times are meaningful.
    pub fn sample_time(&self) -> Duration {
        self.sample_time
    }

    /// What this host's input offers, such as whether it has a keyboard.
    pub fn capabilities(&self) -> InputCapabilities {
        self.capabilities
    }
}

impl Default for SampledInputs {
    fn default() -> Self {
        Self::empty_for_host_config(
            &super::InputConfig::default()
                .validate()
                .expect("valid default input config"),
        )
    }
}

/// One control's state this frame. `pressed` and `released` report any
/// press or release since the previous frame, so a tap shorter than a frame
/// reads as pressed and released while not down, and a quick release and
/// re-press reads as both while down.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ButtonState {
    is_down: bool,
    pressed: bool,
    released: bool,
}

impl ButtonState {
    pub const fn from_down_transition(previous_down: bool, current_down: bool) -> Self {
        Self {
            is_down: current_down,
            pressed: !previous_down && current_down,
            released: previous_down && !current_down,
        }
    }

    pub fn is_down(self) -> bool {
        self.is_down
    }

    pub fn pressed(self) -> bool {
        self.pressed
    }

    pub fn released(self) -> bool {
        self.released
    }

    pub(crate) const fn from_edges(is_down: bool, pressed: bool, released: bool) -> Self {
        Self {
            is_down,
            pressed,
            released,
        }
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct SystemInputSnapshot {
    back: ButtonState,
    menu: ButtonState,
}

impl SystemInputSnapshot {
    pub(crate) const fn from_buttons_for_host(back: ButtonState, menu: ButtonState) -> Self {
        Self { back, menu }
    }

    pub fn button(&self, button: SystemButton) -> ButtonState {
        match button {
            SystemButton::Back => self.back,
            SystemButton::Menu => self.menu,
        }
    }

    pub fn back(&self) -> ButtonState {
        self.back
    }

    pub fn menu(&self) -> ButtonState {
        self.menu
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerInputSet {
    players: Vec<PlayerInputSnapshot>,
}

impl Default for PlayerInputSet {
    fn default() -> Self {
        Self::empty_for_host_config(
            &super::InputConfig::default()
                .validate()
                .expect("valid default input config"),
        )
    }
}

impl PlayerInputSet {
    pub fn empty_for_host_config(input_config: &ValidatedInputConfig) -> Self {
        Self {
            players: vec![PlayerInputSnapshot::default(); input_config.player_count()],
        }
    }

    pub fn player(&self, player: PlayerId) -> Option<&PlayerInputSnapshot> {
        self.players.get(player.index())
    }

    pub fn p1(&self) -> &PlayerInputSnapshot {
        &self.players[0]
    }

    pub fn p2(&self) -> Option<&PlayerInputSnapshot> {
        self.player(PlayerId::P2)
    }

    pub fn p3(&self) -> Option<&PlayerInputSnapshot> {
        self.player(PlayerId::P3)
    }

    pub fn p4(&self) -> Option<&PlayerInputSnapshot> {
        self.player(PlayerId::P4)
    }

    pub fn len(&self) -> usize {
        self.players.len()
    }

    pub fn iter(&self) -> impl Iterator<Item = (PlayerId, &PlayerInputSnapshot)> {
        self.players
            .iter()
            .enumerate()
            .map(|(index, player)| (PlayerId::from_index(index), player))
    }

    pub(crate) fn player_mut_for_host(
        &mut self,
        player: PlayerId,
    ) -> Option<&mut PlayerInputSnapshot> {
        self.players.get_mut(player.index())
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct PlayerInputSnapshot {
    up: ButtonState,
    down: ButtonState,
    left: ButtonState,
    right: ButtonState,
    a: ButtonState,
    b: ButtonState,
    c: ButtonState,
    x: ButtonState,
    y: ButtonState,
    z: ButtonState,
    start: ButtonState,
    select: ButtonState,
}

impl PlayerInputSnapshot {
    #[cfg(test)]
    pub(crate) fn with_button_for_host(mut self, button: PlayerButton, state: ButtonState) -> Self {
        self.set_button_for_host(button, state);
        self
    }

    pub(crate) fn set_button_for_host(&mut self, button: PlayerButton, state: ButtonState) {
        match button {
            PlayerButton::Up => self.up = state,
            PlayerButton::Down => self.down = state,
            PlayerButton::Left => self.left = state,
            PlayerButton::Right => self.right = state,
            PlayerButton::A => self.a = state,
            PlayerButton::B => self.b = state,
            PlayerButton::C => self.c = state,
            PlayerButton::X => self.x = state,
            PlayerButton::Y => self.y = state,
            PlayerButton::Z => self.z = state,
            PlayerButton::Start => self.start = state,
            PlayerButton::Select => self.select = state,
        }
    }

    pub fn button(&self, button: PlayerButton) -> ButtonState {
        match button {
            PlayerButton::Up => self.up,
            PlayerButton::Down => self.down,
            PlayerButton::Left => self.left,
            PlayerButton::Right => self.right,
            PlayerButton::A => self.a,
            PlayerButton::B => self.b,
            PlayerButton::C => self.c,
            PlayerButton::X => self.x,
            PlayerButton::Y => self.y,
            PlayerButton::Z => self.z,
            PlayerButton::Start => self.start,
            PlayerButton::Select => self.select,
        }
    }

    pub fn up(&self) -> ButtonState {
        self.up
    }
    pub fn down(&self) -> ButtonState {
        self.down
    }
    pub fn left(&self) -> ButtonState {
        self.left
    }
    pub fn right(&self) -> ButtonState {
        self.right
    }
    pub fn a(&self) -> ButtonState {
        self.a
    }
    pub fn b(&self) -> ButtonState {
        self.b
    }
    pub fn c(&self) -> ButtonState {
        self.c
    }
    pub fn x(&self) -> ButtonState {
        self.x
    }
    pub fn y(&self) -> ButtonState {
        self.y
    }
    pub fn z(&self) -> ButtonState {
        self.z
    }
    pub fn start(&self) -> ButtonState {
        self.start
    }
    pub fn select(&self) -> ButtonState {
        self.select
    }
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct PointerInputSnapshot {
    is_inside: bool,
    position: Option<Vec2>,
    delta: Vec2,
    primary: ButtonState,
}

impl PointerInputSnapshot {
    pub fn from_state_for_host(
        is_inside: bool,
        position: Option<Vec2>,
        delta: Vec2,
        primary: ButtonState,
    ) -> Self {
        Self {
            is_inside,
            position: position.filter(|_| is_inside),
            delta: if is_inside { delta } else { Vec2::ZERO },
            primary,
        }
    }

    pub fn is_inside(&self) -> bool {
        self.is_inside
    }

    pub fn position(&self) -> Option<Vec2> {
        self.position
    }

    pub fn delta(&self) -> Vec2 {
        self.delta
    }

    pub fn primary(&self) -> ButtonState {
        self.primary
    }

    pub fn button(&self, button: PointerButton) -> ButtonState {
        match button {
            PointerButton::Primary => self.primary,
        }
    }
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct TextInputSnapshot;

impl TextInputSnapshot {
    pub(crate) fn empty_for_host() -> Self {
        Self
    }

    pub fn is_empty(&self) -> bool {
        true
    }
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct ActionInputSnapshot {
    pub(crate) states: HashMap<&'static str, ButtonState>,
}

impl ActionInputSnapshot {
    pub(crate) fn with_capacity(capacity: usize) -> Self {
        Self {
            states: HashMap::with_capacity(capacity),
        }
    }

    pub fn action(&self, name: &str) -> ButtonState {
        self.states.get(name).copied().unwrap_or_default()
    }
}
