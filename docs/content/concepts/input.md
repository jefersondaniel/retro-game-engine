+++
title = "Read buttons and actions"
weight = 40
+++

Hold Left to move continuously and press Jump to add one to a counter.
Start with a [Quick Start](@/quick-start/_index.md) game. For a complete
program with two counters, go to [Connect and assign controllers](@/concepts/gamepads.md).
You can try it with just a keyboard.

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

A keyboard binding connects a key to a control. A controller assignment
connects a whole pad to a player. The [controller map](@/concepts/gamepads.md#controller-map)
shows which button becomes A on any assigned pad.

**Which one to read**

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

The engine assumes no keyboard layout. In `src/lib.rs`, put these declarations
beside `use engine::prelude::*;`. Copy the `input` field from
`two_player_config()` into your existing `GameConfig` to keep your window
settings. This example declares two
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
in a one-player game, or more than 256 keyboard bindings), the game does not start and
the error says which binding is wrong.
The current limits are 16 players, 64 unique actions, 256 keyboard bindings,
and 256 action bindings. Keyboard bindings and controller assignment can
change later through `ctx.input_bindings`; named actions cannot.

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

If the host records both ends of a player button tap between frames, it reads as pressed
and released while not down. A pad polled once per frame can miss a tap
between samples. Check `pressed()` for actions such as jumping, and
`is_down()` for things that last, such as walking.

Put this helper beside `two_player_config`. Give your game an `x: f32`
field and a `jumps: u32` field, both starting at zero. Call
`read_buttons(ctx, &mut self.x, &mut self.jumps)` once in `frame`.
Inspect the fields in a debugger or [log them](@/concepts/errors-logging.md).

<!-- BEGIN COMPILED: read-buttons -->

```rust
pub fn read_buttons(ctx: &FrameContext<'_>, x: &mut f32, jumps: &mut u32) {
    let p1 = ctx.input.players().p1();
    if p1.left().is_down() {
        *x -= 100.0 * ctx.dt.as_secs_f32();
    }
    if p1.a().pressed() {
        *jumps += 1;
    }
    if p1.a().released() {
        engine::log::info!("P1 released Jump");
    }
    if ctx.input.action(JUMP).pressed() {
        engine::log::info!("Shared jump");
    }
}
```
<!-- END COMPILED: read-buttons -->

Hold Left for half a second. Expect `x` to fall by about 50 logical pixels.
Hold Space for the same time. Expect exactly one jump. Release it to
get the release message. If holding Space counts every frame, check for
`is_down()` where you meant `pressed()`.

### Who jumped?

The action `jump` combines both players' A buttons. It works for a shared
menu prompt. It cannot tell you who answered. Hold Space and press
South on P2's pad. P2 gets a fresh press while `jump` stays down.
Read each player's A for independent jumps. For named actions with
separate scores, give each player a separate action name. An unknown
name reads as idle, so reuse the constants in your configuration.

Multiple sources can hold one player's A too. With Space held, pressing
South on P1's pad adds no second jump. Release both before trying again.
If the wrong player moves, check [slot assignment](@/concepts/gamepads.md).
For a key that should work even when unbound, read
`ctx.input.keyboard().key(KeyboardKey::F1).pressed()` directly.

## Read Events

<<<<<<< Updated upstream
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
was cut short. Use `is_down()` for the final state if events were lost.

**A special move from control events.** Keep an empty `Vec` in your
game and pass it to this helper each frame. A true result means P1's
press events in the last 300 ms were exactly Down, Right and A, in that order.
Use a pad or bind the two missing directions first.

Event order can differ from physical press order. When a controller
poll finds several buttons newly down, the engine reports them in
`PlayerButton::ALL` order. If one poll first detects both a down-right
diagonal and A, it reports Down, Right, then A. That can trigger the
move even if the player pressed all three together.

<!-- BEGIN COMPILED: sequence-check -->

```rust
pub fn fireball(
    ctx: &FrameContext<'_>,
    recent: &mut Vec<(PlayerButton, std::time::Duration)>,
) -> bool {
    use std::time::Duration;
    const MOVE: [PlayerButton; 3] = [PlayerButton::Down, PlayerButton::Right, PlayerButton::A];
    for event in ctx.input.control_events() {
        if let ControlEventKind::Player {
            player: PlayerId::P1,
            button,
            down: true,
        } = event.kind
        {
            recent.push((button, event.time));
        }
    }
    let now = ctx.input.sample_time();
    recent.retain(|(_, time)| now.saturating_sub(*time) < Duration::from_millis(300));
    if recent.iter().map(|(button, _)| *button).eq(MOVE) {
        recent.clear();
        return true;
    }
    false
}
```
<!-- END COMPILED: sequence-check -->

State could not do this reliably: if all three presses land in one frame,
`pressed()` is true for all three buttons and their order is lost. A real
game would also match the end of the list and tolerate extra presses in
between.
=======
[Read ordered input](@/concepts/input-events.md) shows how to match three
presses in order and recover when events are lost. Use
`control_events()` for player and system buttons or `device_events()`
for keys and controllers. Neither list includes pointer changes.
>>>>>>> Stashed changes

## Change Bindings While Running

[Let players choose their keys](@/concepts/rebind-controls.md) shows how to
keep P2's controls, reject conflicts and restore the saved key next time.
[Connect and assign controllers](@/concepts/gamepads.md) covers join,
disconnect and switching players. Both changes affect the next input sample.
Keep the settings screen separate from gameplay so picking a key cannot
also trigger its old command.

## System, Pointer, And Text

`ctx.input.system()` exposes host-level Back and Menu buttons separately from a
player's Start and Select buttons. On Android, the system Back and Menu keys
arrive here; the app does not close on Back unless the game requests quit. On
libretro, L3 and R3 on any port are Back and Menu.

The **pointer** is the mouse on desktop and in browsers, and the first finger
on phones. Use it for clickable menus, aiming, dragging, or on-screen touch
buttons. Its position is in game-screen pixels, whatever the window size.
A fast click or touch can fall entirely between samples and disappear.
[Read the mouse and touch screen](@/concepts/pointer-touch.md) shows how
to drag a character and what to do about missed taps.

Call this helper from `frame` to track a position while holding the button.

<!-- BEGIN COMPILED: held-pointer -->

```rust
pub fn held_pointer(ctx: &FrameContext<'_>) -> Option<Vec2> {
    let pointer = ctx.input.pointer();
    if pointer.primary().is_down() {
        pointer.position()
    } else {
        None
    }
}
```
<!-- END COMPILED: held-pointer -->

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
with buttons from an on-screen grid, which also works on controllers.

## Rumble

[Add controller vibration](@/concepts/rumble.md) shows how to send a short
pulse to the player who jumped and count requests even when you cannot
check the motors.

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
