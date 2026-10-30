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

Bindings are static because hosts validate and allocate their input state before
the game starts. The current limits are 16 players, 64 unique actions, 256
keyboard bindings, and 256 action bindings.

## Read A Frame Snapshot

Each `ButtonState` has three views:

- `is_down()` remains true while the control is held;
- `pressed()` is true only on the up-to-down edge;
- `released()` is true only on the down-to-up edge.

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
about letters printed on a physical gamepad. Native and browser hosts map
standard controllers into this vocabulary and preserve player slots rather than
compacting disconnected devices. On Android, gamepad buttons and the D-pad
drive player 1.

## System, Pointer, And Text

`ctx.input.system()` exposes host-level Back and Menu buttons separately from a
player's Start and Select buttons. On Android, the system Back and Menu keys
arrive here; the app does not close on Back unless the game requests quit.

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
Text entry/IME, multi-touch, haptics, and runtime rebinding are not implemented.

## Input At A Fixed Simulation Rate

The snapshot describes one outer frame, not an engine-owned simulation tick. A
game that sometimes performs zero fixed steps must retain `pressed` and
`released` edges until a step consumes them. A game that performs multiple steps
usually applies an edge only to the first step while held state remains valid
for every step. This policy belongs beside the game's accumulator and command
history, not in host-specific input code.

Keep command sequences, charge timing, replay frames, and rollback buffers as
game/helper data derived from the portable snapshot. That preserves identical
rules regardless of which device API produced the buttons.

**Next:** [Assets and Loading](/concepts/assets-loading/) introduces the first
asynchronous service. See [Bouncing Sprite](/examples/bouncing-sprite/) for
direct controls and [Platform Scene](/examples/platform-scene/) for actions.
