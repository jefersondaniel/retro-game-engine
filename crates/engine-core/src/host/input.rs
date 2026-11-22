//! Host input collector: raw device transitions in, one `SampledInputs` out.
//!
//! Every host feeds `HostInput` the same raw material: physical key changes
//! with a timestamp, controller frames per slot (as events arrive, or once
//! per frame when the platform only polls), connections, and host-only
//! system keys such as Android's Back. At each frame the host calls
//! `sample_into` with the game's `InputBindings`, which replays the
//! transitions since the previous sample in time order and produces:
//!
//! - the raw keyboard and controller snapshots, with taps shorter than a
//!   frame kept as pressed-and-released;
//! - player and system buttons through the game's runtime keyboard bindings,
//!   its controller-to-player assignment, and the default controller
//!   mapping (`host::controller`);
//! - the ordered event list, raw transitions followed by the control
//!   transitions they caused.
//!
//! Mapping lives here, not in hosts, so bindings changed by the game apply
//! the same way everywhere. Platform event capture (winit, DOM listeners,
//! gilrs, libretro polling) stays in the host crates. Storage is fixed at
//! construction, so steady-state frames do not allocate.
//!
//! Timestamps come from the host, on any monotonic clock it likes; only
//! their order and differences matter. Polling hosts stamp with the sample
//! time.

use std::time::Duration;

use super::controller::HostControllerFrame;
use crate::input::{ControllerSet, KeySet, KeyboardSnapshot};
use crate::{
    ButtonState, ControlEvent, ControlEventKind, ControllerButton, ControllerSlot, DeviceEvent,
    DeviceEventKind, InputBindings, InputCapabilities, KeyboardKey, PlayerButton, PlayerId,
    PointerInputSnapshot, PortableControl, SampledInputs, SystemButton, SystemInputSnapshot,
    ValidatedInputConfig, MAX_CONTROLLERS, MAX_INPUT_EVENTS,
};

/// Raw transitions kept between two samples. Past this the oldest stay, the
/// rest are folded into the sample as if they happened at sample time, and
/// the frame reports both overflow flags.
const MAX_PENDING: usize = 256;
const PLAYER_BUTTON_COUNT: usize = PlayerButton::ALL.len();
const SYSTEM_BUTTON_COUNT: usize = SystemButton::ALL.len();

/// Device levels at one moment: the latest the host reported, the last
/// sample, or the replay cursor between the two.
#[derive(Debug, Clone, Copy, PartialEq)]
struct DeviceLevels {
    keys: KeySet,
    connected: u32,
    frames: [HostControllerFrame; MAX_CONTROLLERS],
    /// Host-only system keys (Android Back/Menu), separate from bindings.
    system: [bool; SYSTEM_BUTTON_COUNT],
}

impl DeviceLevels {
    const EMPTY: Self = Self {
        keys: KeySet::EMPTY,
        connected: 0,
        frames: [HostControllerFrame::new(); MAX_CONTROLLERS],
        system: [false; SYSTEM_BUTTON_COUNT],
    };

    fn is_connected(&self, slot: usize) -> bool {
        self.connected & (1 << slot) != 0
    }
}

#[derive(Debug, Clone, Copy)]
enum PendingKind {
    Key {
        key: KeyboardKey,
        down: bool,
    },
    Controller {
        slot: usize,
        frame: HostControllerFrame,
    },
    Connected {
        slot: usize,
        connected: bool,
    },
    System {
        button: SystemButton,
        down: bool,
    },
}

#[derive(Debug, Clone, Copy)]
struct Pending {
    time: Duration,
    /// Arrival order, to keep equal timestamps stable.
    order: u64,
    kind: PendingKind,
}

/// Bindings compiled into key masks, as of the generations they were read at.
#[derive(Debug, Clone)]
struct CompiledBindings {
    keyboard_generation: u64,
    controller_generation: u64,
    player_keys: Vec<[KeySet; PLAYER_BUTTON_COUNT]>,
    system_keys: [KeySet; SYSTEM_BUTTON_COUNT],
    bound_keys: KeySet,
    controller_players: [Option<PlayerId>; MAX_CONTROLLERS],
}

/// Edges and control levels accumulated while replaying one interval.
#[derive(Debug, Clone)]
struct Replay {
    levels: DeviceLevels,
    keys_pressed: KeySet,
    keys_released: KeySet,
    buttons_pressed: [u32; MAX_CONTROLLERS],
    buttons_released: [u32; MAX_CONTROLLERS],
    players_down: Vec<u16>,
    players_pressed: Vec<u16>,
    players_released: Vec<u16>,
    players_scratch: Vec<u16>,
    system_down: u8,
    system_pressed: u8,
    system_released: u8,
}

/// Host-side input state shared by every host runner.
#[derive(Debug, Clone)]
pub struct HostInput {
    player_count: usize,
    latest: DeviceLevels,
    sampled: DeviceLevels,
    sampled_players: Vec<u16>,
    sampled_system: u8,
    names: [String; MAX_CONTROLLERS],
    /// Slots whose pad the host can rumble, kept until the slot disconnects.
    rumble: u32,
    pending: Vec<Pending>,
    pending_dropped: bool,
    next_order: u64,
    next_sequence: u64,
    /// Buttons held when focus was lost read as up until released.
    focus_held_buttons: [u32; MAX_CONTROLLERS],
    /// Sticks pushed when focus was lost read as centered until released.
    focus_held_axes: [u8; MAX_CONTROLLERS],
    /// After a binding change, keys and slots that were held drive no
    /// control until released.
    rebind_held_keys: KeySet,
    rebind_held_slots: u32,
    bindings: CompiledBindings,
    replay: Replay,
    capabilities: InputCapabilities,
}

impl HostInput {
    pub fn new(config: &ValidatedInputConfig) -> Self {
        let player_count = config.player_count();
        let defaults = InputBindings::for_host_config(config);
        let mut bindings = CompiledBindings {
            keyboard_generation: defaults.keyboard_generation,
            controller_generation: defaults.controller_generation,
            player_keys: vec![[KeySet::EMPTY; PLAYER_BUTTON_COUNT]; player_count],
            system_keys: [KeySet::EMPTY; SYSTEM_BUTTON_COUNT],
            bound_keys: KeySet::EMPTY,
            controller_players: [None; MAX_CONTROLLERS],
        };
        bindings.compile_keyboard(&defaults);
        bindings.controller_players = *defaults.controller_players();
        Self {
            player_count,
            latest: DeviceLevels::EMPTY,
            sampled: DeviceLevels::EMPTY,
            sampled_players: vec![0; player_count],
            sampled_system: 0,
            names: std::array::from_fn(|_| String::new()),
            rumble: 0,
            pending: Vec::with_capacity(MAX_PENDING),
            pending_dropped: false,
            next_order: 0,
            next_sequence: 0,
            focus_held_buttons: [0; MAX_CONTROLLERS],
            focus_held_axes: [0; MAX_CONTROLLERS],
            rebind_held_keys: KeySet::EMPTY,
            rebind_held_slots: 0,
            bindings,
            replay: Replay {
                levels: DeviceLevels::EMPTY,
                keys_pressed: KeySet::EMPTY,
                keys_released: KeySet::EMPTY,
                buttons_pressed: [0; MAX_CONTROLLERS],
                buttons_released: [0; MAX_CONTROLLERS],
                players_down: vec![0; player_count],
                players_pressed: vec![0; player_count],
                players_released: vec![0; player_count],
                players_scratch: vec![0; player_count],
                system_down: 0,
                system_pressed: 0,
                system_released: 0,
            },
            capabilities: InputCapabilities::new_for_host(),
        }
    }

    /// Declare what this host's input offers; reported to the game on
    /// every sample.
    pub fn set_capabilities(&mut self, capabilities: InputCapabilities) {
        self.capabilities = capabilities;
    }

    /// Record a physical key change. Hosts drop auto-repeat; repeated
    /// levels are ignored here too.
    pub fn key(&mut self, key: KeyboardKey, down: bool, time: Duration) {
        if self.latest.keys.contains(key) == down {
            return;
        }
        self.latest.keys.set(key, down);
        self.push(time, PendingKind::Key { key, down });
    }

    /// True when the game's current keyboard bindings use this key. Browser
    /// hosts use it to decide which key events to keep from the page.
    pub fn is_key_bound(&self, key: KeyboardKey) -> bool {
        self.bindings.bound_keys.contains(key)
    }

    /// Mark a slot connected. `name` is kept until the slot disconnects.
    pub fn connect_controller(&mut self, slot: ControllerSlot, name: &str, time: Duration) {
        let index = slot.index();
        if index >= MAX_CONTROLLERS || self.latest.is_connected(index) {
            return;
        }
        self.latest.connected |= 1 << index;
        self.names[index].clear();
        self.names[index].push_str(name);
        self.push(
            time,
            PendingKind::Connected {
                slot: index,
                connected: true,
            },
        );
    }

    /// Say whether the host can rumble the pad in a connected slot; reported
    /// as `ControllerSnapshot::has_rumble`. It is cleared when the slot
    /// disconnects, so hosts set it after `connect_controller`.
    pub fn set_controller_rumble(&mut self, slot: ControllerSlot, supported: bool) {
        let index = slot.index();
        if index >= MAX_CONTROLLERS || !self.latest.is_connected(index) {
            return;
        }
        if supported {
            self.rumble |= 1 << index;
        } else {
            self.rumble &= !(1 << index);
        }
    }

    /// Mark a slot disconnected; its held buttons are released first.
    pub fn disconnect_controller(&mut self, slot: ControllerSlot, time: Duration) {
        let index = slot.index();
        if index >= MAX_CONTROLLERS || !self.latest.is_connected(index) {
            return;
        }
        self.latest.connected &= !(1 << index);
        self.rumble &= !(1 << index);
        self.latest.frames[index] = HostControllerFrame::new();
        self.focus_held_buttons[index] = 0;
        self.focus_held_axes[index] = 0;
        self.push(
            time,
            PendingKind::Connected {
                slot: index,
                connected: false,
            },
        );
    }

    pub fn is_controller_connected(&self, slot: ControllerSlot) -> bool {
        slot.index() < MAX_CONTROLLERS && self.latest.is_connected(slot.index())
    }

    /// Record a connected slot's physical state. Hosts may call this on
    /// every platform event or once per frame; frames that change no button
    /// or mapped direction only update the sticks.
    pub fn controller(&mut self, slot: ControllerSlot, frame: HostControllerFrame, time: Duration) {
        let index = slot.index();
        if index >= MAX_CONTROLLERS {
            return;
        }
        if !self.latest.is_connected(index) {
            self.connect_controller(slot, "", time);
        }
        let frame = self.without_focus_held(index, frame);
        let previous = self.latest.frames[index];
        self.latest.frames[index] = frame;
        if previous.buttons() != frame.buttons()
            || previous.default_player_buttons() != frame.default_player_buttons()
        {
            self.push(time, PendingKind::Controller { slot: index, frame });
        }
    }

    /// Record a host-only system key, such as Android's Back or Menu.
    pub fn system_button(&mut self, button: SystemButton, down: bool, time: Duration) {
        if self.latest.system[button.index()] == down {
            return;
        }
        self.latest.system[button.index()] = down;
        self.push(time, PendingKind::System { button, down });
    }

    /// Release everything, for focus loss or a hidden page. Controller
    /// buttons and sticks held now stay ignored until the player lets go,
    /// so polling after focus returns does not press them again.
    pub fn release_all(&mut self, time: Duration) {
        for key in self.latest.keys.keys() {
            self.key(key, false, time);
        }
        for index in 0..MAX_CONTROLLERS {
            if !self.latest.is_connected(index) {
                continue;
            }
            let frame = self.latest.frames[index];
            self.focus_held_buttons[index] |= frame.buttons();
            for (axis_index, value) in frame.axes().into_iter().enumerate() {
                if value.abs() > super::controller::LEFT_STICK_DEADZONE {
                    self.focus_held_axes[index] |= 1 << axis_index;
                }
            }
            // Not through `controller`, which would clear what was just held.
            let neutral = HostControllerFrame::new();
            if frame != neutral {
                self.latest.frames[index] = neutral;
                self.push(
                    time,
                    PendingKind::Controller {
                        slot: index,
                        frame: neutral,
                    },
                );
            }
        }
        for &button in SystemButton::ALL {
            self.system_button(button, false, time);
        }
    }

    /// Write this frame's sample into `out` through `bindings`, and start a
    /// new interval. `time` is now on the host's clock. Pass the same
    /// `InputBindings` every frame (the one lent as `ctx.input_bindings`):
    /// changes are detected by its generation counters.
    pub fn sample_into(
        &mut self,
        time: Duration,
        pointer: PointerInputSnapshot,
        bindings: &InputBindings,
        out: &mut SampledInputs,
    ) {
        self.apply_binding_changes(bindings);

        self.pending
            .sort_unstable_by_key(|pending| (pending.time, pending.order));
        out.control_events.clear();
        out.device_events.clear();
        out.control_events_overflowed = self.pending_dropped;
        out.device_events_overflowed = self.pending_dropped;
        self.begin_replay();
        for index in 0..self.pending.len() {
            let pending = self.pending[index];
            self.replay_one(pending.time, pending.kind, out);
        }
        self.reconcile(time, out);

        self.write_snapshots(time, pointer, out);
        self.sampled = self.latest;
        self.sampled_players
            .copy_from_slice(&self.replay.players_down);
        self.sampled_system = self.replay.system_down;
        self.pending.clear();
        self.pending_dropped = false;
    }

    /// Pick up the game's binding changes. Keys and slots held now were
    /// pressed under the old bindings, so they drive nothing until released.
    fn apply_binding_changes(&mut self, bindings: &InputBindings) {
        if bindings.keyboard_generation != self.bindings.keyboard_generation {
            self.bindings.compile_keyboard(bindings);
            self.rebind_held_keys = self.sampled.keys;
        }
        if bindings.controller_generation != self.bindings.controller_generation {
            self.bindings.controller_generation = bindings.controller_generation;
            for (index, &player) in bindings.controller_players().iter().enumerate() {
                let moved = self.bindings.controller_players[index] != player;
                if moved && !self.sampled.frames[index].is_neutral() {
                    self.rebind_held_slots |= 1 << index;
                }
                self.bindings.controller_players[index] = player;
            }
        }
    }

    fn push(&mut self, time: Duration, kind: PendingKind) {
        if self.pending.len() >= MAX_PENDING {
            self.pending_dropped = true;
            return;
        }
        self.pending.push(Pending {
            time,
            order: self.next_order,
            kind,
        });
        self.next_order += 1;
    }

    fn without_focus_held(
        &mut self,
        index: usize,
        mut frame: HostControllerFrame,
    ) -> HostControllerFrame {
        self.focus_held_buttons[index] &= frame.buttons();
        let held_axes = &mut self.focus_held_axes[index];
        for &axis in crate::ControllerAxis::ALL {
            let bit = 1 << axis.index();
            if *held_axes & bit == 0 {
                continue;
            }
            if frame.axis(axis).abs() <= super::controller::LEFT_STICK_DEADZONE {
                *held_axes &= !bit;
            } else {
                frame.set_normalized_axis(axis, 0.0);
            }
        }
        frame.with_buttons_masked(self.focus_held_buttons[index])
    }

    fn begin_replay(&mut self) {
        let replay = &mut self.replay;
        replay.levels = self.sampled;
        replay.keys_pressed = KeySet::EMPTY;
        replay.keys_released = KeySet::EMPTY;
        replay.buttons_pressed = [0; MAX_CONTROLLERS];
        replay.buttons_released = [0; MAX_CONTROLLERS];
        replay.players_down.copy_from_slice(&self.sampled_players);
        replay.players_pressed.fill(0);
        replay.players_released.fill(0);
        replay.system_down = self.sampled_system;
        replay.system_pressed = 0;
        replay.system_released = 0;
    }

    fn replay_one(&mut self, time: Duration, kind: PendingKind, out: &mut SampledInputs) {
        match kind {
            PendingKind::Key { key, down } => {
                let levels = &mut self.replay.levels;
                if levels.keys.contains(key) == down {
                    return;
                }
                levels.keys.set(key, down);
                if down {
                    self.replay.keys_pressed.set(key, true);
                } else {
                    self.replay.keys_released.set(key, true);
                    self.rebind_held_keys.set(key, false);
                }
                self.emit_device(out, time, DeviceEventKind::Key { key, down });
            }
            PendingKind::Controller { slot, frame } => self.replay_frame(slot, frame, time, out),
            PendingKind::Connected { slot, connected } => {
                if self.replay.levels.is_connected(slot) == connected {
                    return;
                }
                if !connected {
                    self.replay_frame(slot, HostControllerFrame::new(), time, out);
                    self.replay.levels.connected &= !(1 << slot);
                } else {
                    self.replay.levels.connected |= 1 << slot;
                }
                self.emit_device(
                    out,
                    time,
                    DeviceEventKind::ControllerConnected {
                        slot: ControllerSlot::from_index(slot),
                        connected,
                    },
                );
            }
            PendingKind::System { button, down } => {
                self.replay.levels.system[button.index()] = down;
            }
        }
        self.update_controls(time, out);
    }

    fn replay_frame(
        &mut self,
        slot: usize,
        frame: HostControllerFrame,
        time: Duration,
        out: &mut SampledInputs,
    ) {
        let previous = self.replay.levels.frames[slot];
        self.replay.levels.frames[slot] = frame;
        let changed = previous.buttons() ^ frame.buttons();
        for &button in ControllerButton::ALL {
            let bit = 1 << button.index();
            if changed & bit == 0 {
                continue;
            }
            let down = frame.buttons() & bit != 0;
            if down {
                self.replay.buttons_pressed[slot] |= bit;
            } else {
                self.replay.buttons_released[slot] |= bit;
            }
            self.emit_device(
                out,
                time,
                DeviceEventKind::ControllerButton {
                    slot: ControllerSlot::from_index(slot),
                    button,
                    down,
                },
            );
        }
        if frame.is_neutral() {
            self.rebind_held_slots &= !(1 << slot);
        }
    }

    /// Fold in anything the replay missed (dropped transitions, stick-only
    /// changes) so the sample matches what the host reported last.
    fn reconcile(&mut self, time: Duration, out: &mut SampledInputs) {
        let latest = self.latest;
        // Replaying a key changes no other key, so when the two sets already
        // match the scan would find nothing: one comparison stands in for a
        // test per key on almost every frame.
        if self.replay.levels.keys != latest.keys {
            for key in KeyboardKey::ALL {
                let down = latest.keys.contains(*key);
                if self.replay.levels.keys.contains(*key) != down {
                    self.replay_one(time, PendingKind::Key { key: *key, down }, out);
                }
            }
        }
        for slot in 0..MAX_CONTROLLERS {
            let connected = latest.is_connected(slot);
            if self.replay.levels.is_connected(slot) != connected {
                self.replay_one(time, PendingKind::Connected { slot, connected }, out);
            }
            let frame = latest.frames[slot];
            let replayed = self.replay.levels.frames[slot];
            if replayed.buttons() != frame.buttons()
                || replayed.default_player_buttons() != frame.default_player_buttons()
            {
                self.replay_one(time, PendingKind::Controller { slot, frame }, out);
            }
        }
        for &button in SystemButton::ALL {
            let down = latest.system[button.index()];
            if self.replay.levels.system[button.index()] != down {
                self.replay_one(time, PendingKind::System { button, down }, out);
            }
        }
        // Sticks move without events; take their latest values.
        self.replay.levels.frames = latest.frames;
        // A binding change moves controls with no device transition.
        self.update_controls(time, out);
    }

    /// Recompute every player and system button from the replay levels and
    /// emit an event for each one that moved.
    fn update_controls(&mut self, time: Duration, out: &mut SampledInputs) {
        let replay = &mut self.replay;
        let effective_keys = replay.levels.keys.without(self.rebind_held_keys);
        for (player, next) in replay.players_scratch.iter_mut().enumerate() {
            *next = 0;
            for (button, keys) in self.bindings.player_keys[player].iter().enumerate() {
                if keys.intersects(effective_keys) {
                    *next |= 1 << button;
                }
            }
        }
        for slot in 0..MAX_CONTROLLERS {
            if !replay.levels.is_connected(slot) || self.rebind_held_slots & (1 << slot) != 0 {
                continue;
            }
            if let Some(player) = self.bindings.controller_players[slot] {
                if let Some(next) = replay.players_scratch.get_mut(player.index()) {
                    *next |= replay.levels.frames[slot].default_player_buttons();
                }
            }
        }

        for player in 0..self.player_count {
            let next = self.replay.players_scratch[player];
            let changed = self.replay.players_down[player] ^ next;
            if changed == 0 {
                continue;
            }
            self.replay.players_down[player] = next;
            for &button in PlayerButton::ALL {
                let bit = 1 << button.index();
                if changed & bit == 0 {
                    continue;
                }
                let down = next & bit != 0;
                if down {
                    self.replay.players_pressed[player] |= bit;
                } else {
                    self.replay.players_released[player] |= bit;
                }
                self.emit(
                    out,
                    time,
                    ControlEventKind::Player {
                        player: PlayerId::from_index(player),
                        button,
                        down,
                    },
                );
            }
        }

        let mut system_next = 0u8;
        for &button in SystemButton::ALL {
            if self.bindings.system_keys[button.index()].intersects(effective_keys)
                || self.replay.levels.system[button.index()]
            {
                system_next |= 1 << button.index();
            }
        }
        let changed = self.replay.system_down ^ system_next;
        self.replay.system_down = system_next;
        for &button in SystemButton::ALL {
            let bit = 1 << button.index();
            if changed & bit == 0 {
                continue;
            }
            let down = system_next & bit != 0;
            if down {
                self.replay.system_pressed |= bit;
            } else {
                self.replay.system_released |= bit;
            }
            self.emit(out, time, ControlEventKind::System { button, down });
        }
    }

    /// Append a player or system event. Both lists share `next_sequence`,
    /// so merged they keep the replay order.
    fn emit(&mut self, out: &mut SampledInputs, time: Duration, kind: ControlEventKind) {
        if out.control_events.len() >= MAX_INPUT_EVENTS {
            out.control_events_overflowed = true;
            return;
        }
        out.control_events.push(ControlEvent {
            sequence: self.next_sequence,
            time,
            kind,
        });
        self.next_sequence += 1;
    }

    /// Append a keyboard or controller event.
    fn emit_device(&mut self, out: &mut SampledInputs, time: Duration, kind: DeviceEventKind) {
        if out.device_events.len() >= MAX_INPUT_EVENTS {
            out.device_events_overflowed = true;
            return;
        }
        out.device_events.push(DeviceEvent {
            sequence: self.next_sequence,
            time,
            kind,
        });
        self.next_sequence += 1;
    }

    fn write_snapshots(
        &self,
        time: Duration,
        pointer: PointerInputSnapshot,
        out: &mut SampledInputs,
    ) {
        let replay = &self.replay;
        out.keyboard = KeyboardSnapshot {
            down: replay.levels.keys,
            pressed: replay.keys_pressed,
            released: replay.keys_released,
        };
        write_controllers(&mut out.controllers, replay, &self.names, self.rumble);

        for player in 0..self.player_count {
            let Some(snapshot) = out
                .players
                .player_mut_for_host(PlayerId::from_index(player))
            else {
                continue;
            };
            for &button in PlayerButton::ALL {
                let bit = 1 << button.index();
                snapshot.set_button_for_host(
                    button,
                    ButtonState::from_edges(
                        replay.players_down[player] & bit != 0,
                        replay.players_pressed[player] & bit != 0,
                        replay.players_released[player] & bit != 0,
                    ),
                );
            }
        }
        let system = |button: SystemButton| {
            let bit = 1 << button.index();
            ButtonState::from_edges(
                replay.system_down & bit != 0,
                replay.system_pressed & bit != 0,
                replay.system_released & bit != 0,
            )
        };
        out.system = SystemInputSnapshot::from_buttons_for_host(
            system(SystemButton::Back),
            system(SystemButton::Menu),
        );
        out.pointer = pointer;
        out.sample_time = time;
        out.capabilities = self.capabilities;
    }
}

fn write_controllers(
    out: &mut ControllerSet,
    replay: &Replay,
    names: &[String; MAX_CONTROLLERS],
    rumble: u32,
) {
    for (index, snapshot) in out.slots.iter_mut().enumerate() {
        let connected = replay.levels.is_connected(index);
        snapshot.connected = connected;
        snapshot.rumble = connected && rumble & (1 << index) != 0;
        if connected {
            if snapshot.name != names[index] {
                snapshot.name.clone_from(&names[index]);
            }
        } else {
            snapshot.name.clear();
        }
        let frame = replay.levels.frames[index];
        snapshot.down = frame.buttons();
        snapshot.pressed = replay.buttons_pressed[index];
        snapshot.released = replay.buttons_released[index];
        snapshot.axes = frame.axes();
    }
}

impl CompiledBindings {
    fn compile_keyboard(&mut self, bindings: &InputBindings) {
        self.keyboard_generation = bindings.keyboard_generation;
        for keys in &mut self.player_keys {
            *keys = [KeySet::EMPTY; PLAYER_BUTTON_COUNT];
        }
        self.system_keys = [KeySet::EMPTY; SYSTEM_BUTTON_COUNT];
        self.bound_keys = KeySet::EMPTY;
        for binding in bindings.keyboard() {
            let target = match binding.control {
                PortableControl::System(button) => &mut self.system_keys[button.index()],
                PortableControl::Player { player, button } => {
                    match self.player_keys.get_mut(player.index()) {
                        Some(keys) => &mut keys[button.index()],
                        None => continue,
                    }
                }
                PortableControl::Pointer(_) => continue,
            };
            target.set(binding.key, true);
            self.bound_keys.set(binding.key, true);
        }
    }
}

#[cfg(test)]
mod tests;
