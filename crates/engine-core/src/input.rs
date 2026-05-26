//! Portable input snapshots and action resolution.
//!
//! Host runners translate platform input into these host-neutral snapshots.
//! Game code reads snapshots and configured actions; raw keyboard, pointer, and
//! controller APIs stay outside the framework core.

use std::collections::HashMap;

#[derive(Debug, Default, Clone, PartialEq)]
pub struct SampledInputs {
    system: SystemInputSnapshot,
    players: PlayerInputSet,
    pointer: PointerInputSnapshot,
    text: TextInputSnapshot,
    actions: ActionInputSnapshot,
}

impl SampledInputs {
    pub fn from_snapshots(
        system: SystemInputSnapshot,
        players: PlayerInputSet,
        pointer: PointerInputSnapshot,
        text: TextInputSnapshot,
    ) -> Self {
        Self {
            system,
            players,
            pointer,
            text,
            actions: ActionInputSnapshot::default(),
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
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ButtonState {
    is_down: bool,
    pressed: bool,
    released: bool,
}

impl ButtonState {
    pub const fn new(is_down: bool, pressed: bool, released: bool) -> Self {
        Self {
            is_down,
            pressed,
            released,
        }
    }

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
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct SystemInputSnapshot {
    start: ButtonState,
    back: ButtonState,
    menu: ButtonState,
}

impl SystemInputSnapshot {
    pub const fn new(start: ButtonState, back: ButtonState, menu: ButtonState) -> Self {
        Self { start, back, menu }
    }

    pub fn button(&self, button: SystemButton) -> ButtonState {
        match button {
            SystemButton::Start => self.start,
            SystemButton::Back => self.back,
            SystemButton::Menu => self.menu,
        }
    }

    pub fn start(&self) -> ButtonState {
        self.start
    }

    pub fn back(&self) -> ButtonState {
        self.back
    }

    pub fn menu(&self) -> ButtonState {
        self.menu
    }

    pub fn start_pressed(&self) -> bool {
        self.start.pressed()
    }

    pub fn set_start_pressed(&mut self, pressed: bool) {
        self.start = ButtonState::new(pressed, pressed, false);
    }
}

pub const PLAYER_SLOTS: usize = 4;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerInputSet {
    players: [PlayerInputSnapshot; PLAYER_SLOTS],
}

impl Default for PlayerInputSet {
    fn default() -> Self {
        Self {
            players: [PlayerInputSnapshot::default(); PLAYER_SLOTS],
        }
    }
}

impl PlayerInputSet {
    pub fn new(players: [PlayerInputSnapshot; PLAYER_SLOTS]) -> Self {
        Self { players }
    }

    pub fn player(&self, index: usize) -> Option<&PlayerInputSnapshot> {
        self.players.get(index)
    }

    pub fn player0(&self) -> &PlayerInputSnapshot {
        &self.players[0]
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct PlayerInputSnapshot {
    up: ButtonState,
    down: ButtonState,
    left: ButtonState,
    right: ButtonState,
    action_south: ButtonState,
    action_east: ButtonState,
    action_west: ButtonState,
    action_north: ButtonState,
}

impl PlayerInputSnapshot {
    pub const fn new() -> Self {
        Self {
            up: ButtonState::new(false, false, false),
            down: ButtonState::new(false, false, false),
            left: ButtonState::new(false, false, false),
            right: ButtonState::new(false, false, false),
            action_south: ButtonState::new(false, false, false),
            action_east: ButtonState::new(false, false, false),
            action_west: ButtonState::new(false, false, false),
            action_north: ButtonState::new(false, false, false),
        }
    }

    pub fn with_button(mut self, button: PlayerButton, state: ButtonState) -> Self {
        self.set_button(button, state);
        self
    }

    pub fn set_button(&mut self, button: PlayerButton, state: ButtonState) {
        match button {
            PlayerButton::Up => self.up = state,
            PlayerButton::Down => self.down = state,
            PlayerButton::Left => self.left = state,
            PlayerButton::Right => self.right = state,
            PlayerButton::ActionSouth => self.action_south = state,
            PlayerButton::ActionEast => self.action_east = state,
            PlayerButton::ActionWest => self.action_west = state,
            PlayerButton::ActionNorth => self.action_north = state,
        }
    }

    pub fn button(&self, button: PlayerButton) -> ButtonState {
        match button {
            PlayerButton::Up => self.up,
            PlayerButton::Down => self.down,
            PlayerButton::Left => self.left,
            PlayerButton::Right => self.right,
            PlayerButton::ActionSouth => self.action_south,
            PlayerButton::ActionEast => self.action_east,
            PlayerButton::ActionWest => self.action_west,
            PlayerButton::ActionNorth => self.action_north,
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

    pub fn action_south(&self) -> ButtonState {
        self.action_south
    }

    pub fn action_east(&self) -> ButtonState {
        self.action_east
    }

    pub fn action_west(&self) -> ButtonState {
        self.action_west
    }

    pub fn action_north(&self) -> ButtonState {
        self.action_north
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SystemButton {
    Start,
    Back,
    Menu,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PlayerButton {
    Up,
    Down,
    Left,
    Right,
    ActionSouth,
    ActionEast,
    ActionWest,
    ActionNorth,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PointerButton {
    Primary,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PortableControl {
    System(SystemButton),
    Player { player: usize, button: PlayerButton },
    Pointer(PointerButton),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InputBinding {
    pub action: &'static str,
    pub control: PortableControl,
}

impl InputBinding {
    pub const fn new(action: &'static str, control: PortableControl) -> Self {
        Self { action, control }
    }

    pub const fn system(action: &'static str, button: SystemButton) -> Self {
        Self::new(action, PortableControl::System(button))
    }

    pub const fn player(action: &'static str, player: usize, button: PlayerButton) -> Self {
        Self::new(action, PortableControl::Player { player, button })
    }

    pub const fn pointer(action: &'static str, button: PointerButton) -> Self {
        Self::new(action, PortableControl::Pointer(button))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InputConfig {
    pub bindings: &'static [InputBinding],
}

impl InputConfig {
    pub const fn new(bindings: &'static [InputBinding]) -> Self {
        Self { bindings }
    }
}

impl Default for InputConfig {
    fn default() -> Self {
        Self { bindings: &[] }
    }
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct PointerInputSnapshot {
    is_inside: bool,
    position: Option<(f32, f32)>,
    delta: (f32, f32),
    primary: ButtonState,
}

impl PointerInputSnapshot {
    pub fn new(
        is_inside: bool,
        position: Option<(f32, f32)>,
        delta: (f32, f32),
        primary: ButtonState,
    ) -> Self {
        Self {
            is_inside,
            position: position.filter(|_| is_inside),
            delta: if is_inside { delta } else { (0.0, 0.0) },
            primary,
        }
    }

    pub fn is_inside(&self) -> bool {
        self.is_inside
    }

    pub fn position(&self) -> Option<(f32, f32)> {
        self.position
    }

    pub fn delta(&self) -> (f32, f32) {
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
    pub fn is_empty(&self) -> bool {
        true
    }
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct ActionInputSnapshot {
    states: HashMap<&'static str, ButtonState>,
}

impl ActionInputSnapshot {
    pub fn action(&self, name: &str) -> ButtonState {
        self.states.get(name).copied().unwrap_or_default()
    }
}

#[derive(Debug, Clone)]
pub struct InputResolver {
    bindings: &'static [InputBinding],
    previous_action_down: HashMap<&'static str, bool>,
}

impl InputResolver {
    pub fn new(config: InputConfig) -> Self {
        Self {
            bindings: config.bindings,
            previous_action_down: HashMap::new(),
        }
    }

    pub fn resolve(&mut self, mut inputs: SampledInputs) -> SampledInputs {
        let mut current_action_down = HashMap::new();
        for binding in self.bindings {
            let is_down = control_state(&inputs, binding.control).is_down();
            current_action_down
                .entry(binding.action)
                .and_modify(|current| *current |= is_down)
                .or_insert(is_down);
        }

        let states = current_action_down
            .iter()
            .map(|(&action, &is_down)| {
                let previous_down = self
                    .previous_action_down
                    .get(action)
                    .copied()
                    .unwrap_or(false);
                (
                    action,
                    ButtonState::from_down_transition(previous_down, is_down),
                )
            })
            .collect();
        self.previous_action_down = current_action_down;
        inputs.actions = ActionInputSnapshot { states };
        inputs
    }
}

fn control_state(inputs: &SampledInputs, control: PortableControl) -> ButtonState {
    match control {
        PortableControl::System(button) => inputs.system.button(button),
        PortableControl::Player { player, button } => inputs
            .players
            .player(player)
            .map(|snapshot| snapshot.button(button))
            .unwrap_or_default(),
        PortableControl::Pointer(button) => inputs.pointer.button(button),
    }
}
