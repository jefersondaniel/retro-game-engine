+++
title = "Input"
weight = 40
+++

## Declare Controls Before Startup

The engine does not assume WASD, arrow keys, or a gameplay layout. Declare
physical keyboard positions and optional named actions in `Game::config()`:

```rust
const MOVE_LEFT: &str = "move_left";
const JUMP: &str = "jump";

const KEYS: &[KeyboardBinding] = &[
    KeyboardBinding::player(KeyboardKey::ArrowLeft, PlayerId::P1, PlayerButton::Left),
    KeyboardBinding::player(KeyboardKey::Space, PlayerId::P1, PlayerButton::A),
];

const ACTIONS: &[ActionBinding] = &[
    ActionBinding::player(MOVE_LEFT, PlayerId::P1, PlayerButton::Left),
    ActionBinding::player(JUMP, PlayerId::P1, PlayerButton::A),
];

fn config() -> GameConfig {
    GameConfig {
        input: InputConfig::default()
            .with_player_count(1)
            .with_keyboard(KEYS)
            .with_actions(ACTIONS),
        ..GameConfig::default()
    }
}
```

These are the starting bindings; hosts validate them before the game starts.
The current limits are 16 players, 64 unique actions, 256 keyboard bindings,
and 256 action bindings. Keyboard bindings and controller assignment can
change later through `ctx.input_bindings` (see below); named actions cannot.

## Read A Frame Snapshot

Each `ButtonState` has three views:

- `is_down()` remains true while the control is held;
- `pressed()` is true when the control went down since the previous frame;
- `released()` is true when it went up since the previous frame.

A tap shorter than a frame reads as pressed and released while not down, so
it is never lost.

Read a portable player directly when the physical meaning is useful:

```rust
let p1 = ctx.input.players().p1();
if p1.left().is_down() {
    self.position.x -= self.speed * ctx.dt.as_secs_f32();
}
if p1.a().pressed() {
    self.jump();
}
```

Read named actions when multiple players or controls should drive one game
intent:

```rust
if ctx.input.action(JUMP).pressed() {
    self.jump();
}
```

An action aggregates all of its declared controls. Direct player reads remain
first-class; the action layer is optional.

`PlayerButton::A/B/C/X/Y/Z` are portable arcade/fighter labels, not promises
about letters printed on a physical gamepad. Controller slot N drives player N
by default: South→A, East→B, West→X, North→Y, left shoulder→C, right
shoulder→Z, plus Start, Select, the d-pad, and the left stick. Slots are never
compacted when a pad disconnects. On Android, gamepad buttons and the D-pad
drive slot 0.

## Raw Keys And Pads

Some screens need devices rather than player buttons: "press a key" prompts,
debug keys, or a game that maps pads itself.

```rust
// Every key, bound or not.
if let Some(key) = ctx.input.keyboard().pressed_keys().next() {
    self.captured = Some(key);
}
// Every pad slot: connection, name, buttons, and sticks.
for (slot, pad) in ctx.input.controllers().connected() {
    if pad.button(ControllerButton::RightTrigger).pressed() {
        self.fire(slot);
    }
}
```

Pads use one physical layout on every host (the W3C standard gamepad). Stick
Y grows downward. Libretro reports no keyboard, and iOS no pads yet.

## Change Bindings While Running

`ctx.input_bindings` holds the keyboard bindings and controller assignment in
use. A controls screen replaces them; changes apply from the next frame, and
keys or pads held across a change drive nothing until released.

```rust
ctx.input_bindings.set_keyboard(&new_bindings)?;
ctx.input_bindings
    .set_controller_player(ControllerSlot::from_index(1), Some(PlayerId::P1))?;
```

Saving them is game data: write `KeyboardKey::code` names to `ctx.storage` and
apply them at startup. `ctx.input.capabilities()` says whether the host has a
keyboard and whether it remaps controls itself: on libretro it has no keyboard
and the frontend remaps the RetroPad, so a game there usually hides its own
controls screen.

## System, Pointer, And Text

`ctx.input.system()` exposes host-level Back and Menu buttons separately from a
player's Start and Select buttons. On Android, the system Back and Menu keys
arrive here; the app does not close on Back unless the game requests quit. On
libretro, the RetroPad's L3 and R3 on any port are Back and Menu.

Pointer positions and deltas are in logical game coordinates:

```rust
let pointer = ctx.input.pointer();
if pointer.primary().is_down() {
    if let Some(position) = pointer.position() {
        self.cursor = position;
    }
}
```

On Android and iOS, the first finger down is the pointer: its position
follows that finger and its primary button is held until the finger lifts.

Letterbox bars and positions outside the canvas have no logical position,
`is_inside()` is false, and delta is zero. Browser blur/visibility transitions
release held state so a key cannot remain stuck after focus returns.

`ctx.input.text()` exists as a reserved snapshot but is currently always empty.
Text entry/IME, multi-touch, and haptics are not implemented.

## Input At A Fixed Simulation Rate

The snapshot describes one outer frame, not an engine-owned simulation tick. A
game that sometimes performs zero fixed steps must retain `pressed` and
`released` edges until a step consumes them. A game that performs multiple steps
usually applies an edge only to the first step while held state remains valid
for every step. This policy belongs beside the game's accumulator and command
history, not in host-specific input code.

When order and short taps matter, read events instead of snapshots: every
change since the previous frame, oldest first, with a host timestamp on the
clock of `ctx.input.sample_time()`. Events come in the same two levels as
snapshots, each in its own list:

- `ctx.input.control_events()` holds player and system button changes, after
  bindings. Gameplay reads these: they look the same whether a key or any pad
  caused them, and they follow rebinding.
- `ctx.input.device_events()` holds physical key and pad changes, before
  bindings. Controls screens and developer shortcuts read these, because
  there the device matters, not the player.

A game feeding per-player button events into its own tick reads only the
first list:

```rust
for event in ctx.input.control_events() {
    if let ControlEventKind::Player { player, button, down } = event.kind {
        self.command_buffer(player).push(button, down, event.time);
    }
}
```

Both lists share one `sequence` counter, and a device event is numbered just
before the control events it caused. Code that needs both, such as a replay
recorder, merges them by `sequence`.

Keep command sequences, charge timing, replay frames, and rollback buffers as
game/helper data derived from these events and snapshots. That preserves
identical rules regardless of which device API produced the buttons.

**Next:** [Assets and Loading](/concepts/assets-loading/) introduces the first
asynchronous service. See [Bouncing Sprite](/examples/bouncing-sprite/) for
direct controls and [Platform Scene](/examples/platform-scene/) for actions.
