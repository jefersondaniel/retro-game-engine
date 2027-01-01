+++
title = "Input"
weight = 40
+++

## Two Levels: Physical Input And Player Input

The engine reports input at two levels. Knowing which one to read answers most
input questions.

**Physical input** is what the hardware did: "the `ArrowRight` key went down",
"the South button of the pad in slot 0 went down". It knows nothing about
players or your game's controls.

**Player input** is what that means for your game: "player 1 pressed Right",
"player 2 pressed A". Every player has the same portable buttons: `Up`,
`Down`, `Left`, `Right`, `A`, `B`, `C`, `X`, `Y`, `Z`, `Start`, and `Select`.
Next to them are two **system buttons**, `Back` and `Menu`, that belong to no
player (Escape, Android's Back key, and so on). Together, player and system
buttons are the game's **controls**.

The engine turns physical input into controls through bindings:

```text
 physical input                       binding                          controls
 ─────────────────────────────────────────────────────────────────────────────────────
 key ArrowRight          ──  keyboard binding                      ──▶  P1 Right
 pad in slot 0, d-pad →  ──  slot 0 drives P1, default pad mapping ──▶  P1 Right
 pad in slot 1, South    ──  slot 1 drives P2, default pad mapping ──▶  P2 A
 key Escape              ──  keyboard binding                      ──▶  system Back
 key F1 (not bound)      ──  nothing                               ──▶  (none)
```

Keyboard bindings come from `Game::config()` and can change while the game
runs. Pads use one fixed mapping: South→A, East→B, West→X, North→Y, left
shoulder→C, right shoulder→Z, Start, Select, and the d-pad plus the left
stick for directions. By default slot 0 drives P1, slot 1 drives P2, and
so on up to the declared player count. Extra slots start unassigned.

**Which one to read:**

| You are writing… | Read | Why |
|---|---|---|
| Gameplay, menus, pause | Controls (player and system buttons) | One code path works with the keyboard, every pad, and any rebinding, with several players for free. |
| A "press a key for Jump" controls screen | Physical input | You need the key or pad button itself, before it means anything. |
| Developer shortcuts (F1 toggles a debug overlay) | Physical keyboard | They should not depend on the player's bindings. |
| "Press Start on your pad" to pick a player's pad | Physical controllers | You need to know which slot. |

`PlayerButton::A/B/C/X/Y/Z` are portable arcade labels, not promises about
the letters printed on a pad. Named actions (below) are an optional layer on
top of controls.

## Declare Controls Before Startup

The engine does not assume WASD, arrow keys, or a gameplay layout. Declare
physical keyboard positions and optional named actions in `Game::config()`:

Put these declarations beside `use engine::prelude::*;` and return
`two_player_config()` from `Game::config()`. This example declares two
players so a second player can join with a pad. Both players can trigger
the named jump action.

<!-- BEGIN COMPILED: two-player-config -->

```rust
const MOVE_LEFT: &str = "move_left";
const JUMP: &str = "jump";

const KEYS: &[KeyboardBinding] = &[
    KeyboardBinding::player(KeyboardKey::ArrowLeft, PlayerId::P1, PlayerButton::Left),
    KeyboardBinding::player(KeyboardKey::Space, PlayerId::P1, PlayerButton::A),
    KeyboardBinding::system(KeyboardKey::Escape, SystemButton::Back),
];

const ACTIONS: &[ActionBinding] = &[
    ActionBinding::player(MOVE_LEFT, PlayerId::P1, PlayerButton::Left),
    ActionBinding::player(JUMP, PlayerId::P1, PlayerButton::A),
    ActionBinding::player(JUMP, PlayerId::P2, PlayerButton::A),
];

pub fn two_player_config() -> GameConfig {
    GameConfig {
        input: InputConfig::default()
            .with_player_count(2)
            .with_keyboard(KEYS)
            .with_actions(ACTIONS),
        ..GameConfig::default()
    }
}
```
<!-- END COMPILED: two-player-config -->

These are the starting bindings. If a binding is invalid (for example player 2
in a one-player game, or more than 256 bindings), the game does not start and
the error says which binding is wrong.
The current limits are 16 players, 64 unique actions, 256 keyboard bindings,
and 256 action bindings. Keyboard bindings and controller assignment can
change later through `ctx.input_bindings` (see below); named actions cannot.

## State Or Events

Each level can be read two ways:

- **State** answers "what is held now, and what changed since the last
  frame". Most games only need this.
- **Events** answer "what happened since the last frame, in which order, and
  when". Use them when order or timing inside one frame matters.

| | State | Events |
|---|---|---|
| Controls | `ctx.input.players().p1().a()`<br>`ctx.input.system().back()` | `ctx.input.control_events()` |
| Physical | `ctx.input.keyboard().key(KeyboardKey::F1)`<br>`ctx.input.controllers().slot(slot)` | `ctx.input.device_events()` |

## Read State

Every button reads as a `ButtonState` with three views:

- `is_down()` remains true while the button is held;
- `pressed()` is true when it went down since the previous frame;
- `released()` is true when it went up since the previous frame.

If the host sees both ends of a tap between frames, it reads as pressed
and released while not down. A pad polled once per frame can miss a tap
between samples. Check `pressed()` for actions such as jumping, and
`is_down()` for things that last, such as walking.

Gameplay reads controls:

```rust
let p1 = ctx.input.players().p1();
if p1.left().is_down() {
    self.position.x -= self.speed * ctx.dt.as_secs_f32();
}
if p1.a().pressed() {
    self.jump();
}
if ctx.input.system().back().pressed() {
    self.paused = true;
}
```

Named actions combine several controls into one game intent, for example
when the keyboard player and a pad player should both trigger "jump":

```rust
if ctx.input.action(JUMP).pressed() {
    self.jump();
}
```

Physical state is for screens where the device matters. A developer
shortcut reads one key, bound or not:

```rust
if ctx.input.keyboard().key(KeyboardKey::F1).pressed() {
    self.show_debug = !self.show_debug;
}
```

For a "Player 2, press Start on your pad" screen, use the two-player
configuration above. Put this helper beside `two_player_config`:

<!-- BEGIN COMPILED: join-player-two -->

```rust
pub fn join_player_two(ctx: &mut FrameContext<'_>) -> anyhow::Result<Option<ControllerSlot>> {
    for (slot, pad) in ctx.input.controllers().connected() {
        if pad.button(ControllerButton::Start).pressed() {
            ctx.input_bindings
                .set_controller_player(slot, Some(PlayerId::P2))?;
            return Ok(Some(slot));
        }
    }
    Ok(None)
}
```
<!-- END COMPILED: join-player-two -->

Call `join_player_two(ctx)?` each frame on the join screen. `None` means
keep waiting. On `Some(slot)`, remember the slot and leave the join
screen. P1 can still use the keyboard.

The assignment takes effect on the next input sample. Release the
buttons and center the sticks before playing. Other pads already assigned
to P2 keep that assignment. To give P2 just one pad, unassign the others
with `set_controller_player(other_slot, None)`.

The engine reports pad buttons in a common layout. In desktop browsers
it can use SDL mappings for a pad without a standard mapping, or a
generic guess. On Android browsers it assumes the standard order for
unmapped pads with 16 or 17 buttons and at least four axes. Other layouts
can need checking. Stick Y grows downward. Slots are never compacted
when a pad disconnects.

Libretro reports no keyboard. The iOS host reads extended-profile
controllers through `GCController`. That code has been type-checked,
but has not been linked or tried in the Simulator or on a device.

## Read Events

Events come in two lists, one per level, so you only ever see the kind you
asked for:

- `ctx.input.control_events()` lists `ControlEvent`s: player and system
  button changes, after bindings. Gameplay reads this one.
- `ctx.input.device_events()` lists `DeviceEvent`s: keys, pad buttons, and
  pads connecting or leaving, before bindings. Controls screens read this
  one.

Each event has a `time` on the clock of `ctx.input.sample_time()` and a
`sequence` number from one counter shared by both lists. A device event is
numbered just before the control events it caused. With P1 bound to the
arrow keys and F1 unbound, pressing Right and then F1 produces:

```text
device_events():   #41 Key { key: ArrowRight, down: true }    #43 Key { key: F1, down: true }
control_events():  #42 Player { player: P1, button: Right, down: true }   ← caused by #41
```

Most games read one list and never look at the other. Code that needs both,
such as a replay recorder, merges them by `sequence` to get the true order.
Each list keeps up to `MAX_INPUT_EVENTS` (512) events per frame;
`control_events_overflowed()` and `device_events_overflowed()` say when one
was cut short. State stays correct either way.

**A special move from control events.** Throw a fireball when player 1
presses Down, Right, A in that order within 300 ms. It works the same with
the keyboard or a pad, and after rebinding, because it reads only controls:

```rust
use std::time::Duration;

const FIREBALL: [PlayerButton; 3] = [PlayerButton::Down, PlayerButton::Right, PlayerButton::A];

// self.recent: Vec<(PlayerButton, Duration)>, player 1's latest presses
for event in ctx.input.control_events() {
    if let ControlEventKind::Player { player: PlayerId::P1, button, down: true } = event.kind {
        self.recent.push((button, event.time));
    }
}
let now = ctx.input.sample_time();
self.recent.retain(|(_, time)| now.saturating_sub(*time) < Duration::from_millis(300));
if self.recent.iter().map(|(button, _)| *button).eq(FIREBALL) {
    self.throw_fireball();
    self.recent.clear();
}
```

State could not do this reliably: if all three presses land in one frame,
`pressed()` is true for all three buttons and their order is lost. A real
game would also match the end of the list and tolerate extra presses in
between.

**A controls screen from device events.** "Press a key for Jump", then save
the choice:

```rust
// self.p1_keys: Vec<KeyboardBinding>, loaded from the save file or the defaults
for event in ctx.input.device_events() {
    if let DeviceEventKind::Key { key, down: true } = event.kind {
        let jump = KeyboardBinding::player(key, PlayerId::P1, PlayerButton::A);
        // Drop the old Jump key, and whatever this key did before.
        self.p1_keys.retain(|binding| binding.key != key && binding.control != jump.control);
        self.p1_keys.push(jump);
        ctx.input_bindings.set_keyboard(&self.p1_keys)?;
        self.save_key("p1.jump", key.code()); // "Space", "KeyZ", …
        break;
    }
}
```

## Change Bindings While Running

`ctx.input_bindings` holds the keyboard bindings and controller assignment in
use:

- `set_keyboard(&bindings)` replaces the keyboard bindings, and
  `reset_keyboard()` restores the ones from `Game::config()`.
- `set_controller_player(slot, Some(player))` makes a pad slot drive another
  player (or nobody with `None`), and `reset_controller_players()` restores
  slot 0 → P1, slot 1 → P2, and so on. Extra slots become unassigned.

Changes apply from the next frame, and keys or pads held across a change
drive nothing until released. Pad buttons always use the default mapping
above; a game that wants per-button pad remapping reads physical pad input
and maps it itself.

Saving bindings is the game's job. `KeyboardKey::code()` and
`KeyboardKey::from_code` turn keys into stable names such as `"KeyZ"`. They
name the key's position, so they mean the same key on QWERTY and AZERTY
keyboards. Write them to `ctx.storage` and apply them at startup.

`ctx.input.capabilities()` says whether the host has a keyboard and whether
it remaps controls itself. On libretro there is no keyboard and the frontend
remaps the RetroPad, so a game there usually hides its own controls screen.

## System, Pointer, And Text

`ctx.input.system()` exposes host-level Back and Menu buttons separately from a
player's Start and Select buttons. On Android, the system Back and Menu keys
arrive here; the app does not close on Back unless the game requests quit. On
libretro, the RetroPad's L3 and R3 on any port are Back and Menu.

The **pointer** is the mouse on desktop and in browsers, and the first finger
on phones. Use it for clickable menus, aiming, dragging, or on-screen touch
buttons. Its position is in game-screen pixels, whatever the window size:

```rust
let pointer = ctx.input.pointer();
if pointer.primary().is_down() {
    if let Some(position) = pointer.position() {
        self.cursor = position;
    }
}
```

On Android and iOS, the first finger down is the pointer. Its position
follows that finger and its primary button is held until the finger lifts.

[Add touch controls](@/tutorials/touch-controls.md#walk-while-a-finger-is-down)
uses a hold for walking and a new press for changing screens.
It also shows how to keep the keyboard and controller working.

Letterbox bars and positions outside the canvas have no logical position,
`is_inside()` is false, and delta is zero. Browser blur/visibility transitions
release held state so a key cannot remain stuck after focus returns.

Typing text (for a player name, for example) and several fingers at once
are not supported yet. For a name entry today, let the player pick letters
with buttons from an on-screen grid, which also works on controllers and in
RetroArch.

## Rumble

`ctx.rumble` shakes a pad. A `RumbleEffect` sets the strong (low-frequency)
and weak (high-frequency) motor from `0.0` to `1.0` and how long they run;
`RumbleEffect::uniform` uses one strength for both:

```rust
let hit = RumbleEffect::dual(0.8, 0.3, Duration::from_millis(250));
for (slot, pad) in ctx.input.controllers().connected() {
    if pad.has_rumble() && ctx.input_bindings.controller_player(slot) == Some(PlayerId::P1) {
        ctx.rumble.play(slot, hit);
    }
}
```

The rumble starts after the frame and replaces whatever that pad was
playing; `ctx.rumble.stop(slot)` and `stop_all()` end it early. Rumble goes to
a pad slot, so look up a player's pads through `ctx.input_bindings`, as above.
Only the last request for each slot in a frame reaches the pad, and nothing
allocates, so asking from inside replayed steps is fine. Each request that
reaches the pad starts the effect over, so ask once when something happens,
not every frame. One request lasts at most `MAX_RUMBLE_DURATION` (5 seconds).

`has_rumble()` is false where nothing would happen: pads without motors,
macOS, iOS, and browsers without gamepad vibration such as Firefox. On
Android a pad's vibrator has one strength, used for both motors, and before
Android 12 the system picks it; the phone itself never vibrates. On libretro
every enabled port reports rumble when the frontend offers it, since the
frontend cannot tell which pads have motors. See [Rumble](@/reference/rumble.md).

## Input With A Fixed Simulation Step

Some games run their rules in fixed steps, for example exactly 60 per
second, independently of the screen. A frame can then run zero, one, or
several steps, and a button press must count in exactly one of them: keep it
until the next step uses it, and do not repeat it in the steps after.
[Fixed-step simulation](@/advanced/time-and-simulation.md#keep-presses-until-a-step-uses-them)
shows the code. Games that also need the exact order and timing of presses
inside a frame feed [control events](#read-events) into their steps.

**Next:** [Sprites and sprite sheets](@/concepts/atlases-sprites.md) shows
how to put a picture on screen and move it with these controls. See [Bouncing Sprite](@/examples/bouncing-sprite.md) for
direct controls and [Platform Scene](@/examples/platform-scene.md) for actions.
