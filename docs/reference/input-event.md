+++
title = "Input events"
+++

Input events list what changed since the previous frame, oldest first. Snapshots say what is held now; events say what happened and in which order. Read them when a game runs its own fixed tick at a different rate from the display, or matches button sequences where order and short taps matter, such as fighting-game commands.

There are two lists, at the same two levels as snapshots:

- `ctx.input.control_events()` returns `ControlEvent`s: `Player` and `System` button changes after keyboard bindings, controller assignment, and the default controller mapping. Gameplay and menus read these; they do not depend on which key or pad moved the button.
- `ctx.input.device_events()` returns `DeviceEvent`s: `Key`, `ControllerButton`, and `ControllerConnected` changes before any binding. Controls screens ("press a key for Jump") and developer shortcuts read these.

Each event has a `sequence` number, a host `time`, and a `kind`. Both lists draw `sequence` from one counter that grows for the whole run. Merge the lists by `sequence` to recover the reported order. A device event precedes any control events it causes. Other device events can come between them because a controller poll reports all changed buttons before updating controls.

A tap appears as a press followed by a release when the host observes both. A polled device can miss a tap between samples. Event times share a clock with `ctx.input.sample_time()`, so a game can place events between its own ticks; only differences between times are meaningful. Hosts that poll stamp changes with the sample time: browser gamepads use the pad's own timestamp, and libretro uses frame time. A stick crossing the deadzone moves a player direction without a raw button event.

Each list keeps at most `MAX_INPUT_EVENTS` events per frame. Past that the list is cut short, its flag (`control_events_overflowed()` or `device_events_overflowed()`) is true, and snapshots stay correct.

## Example

The example uses `engine::prelude::*`; explicit `engine::` paths name types outside the prelude. Functions accepting `FrameContext` are helpers called from your game callback.

<!-- BEGIN COMPILED: input_event -->

```rust
/// Player 1's observed presses since the previous frame, oldest first.
/// A polled device can miss a tap between samples.
pub fn p1_presses(ctx: &FrameContext<'_>, history: &mut Vec<PlayerButton>) {
    for event in ctx.input.control_events() {
        if let ControlEventKind::Player {
            player: PlayerId::P1,
            button,
            down: true,
        } = event.kind
        {
            history.push(button);
        }
    }
}
```
<!-- END COMPILED: input_event -->

<!-- BEGIN COMPILED: device_event -->

```rust
/// The first key pressed since the previous frame, bound or not, for a
/// "press a key for Jump" controls screen.
pub fn first_key_pressed(ctx: &FrameContext<'_>) -> Option<KeyboardKey> {
    ctx.input
        .device_events()
        .iter()
        .find_map(|event| match event.kind {
            DeviceEventKind::Key { key, down: true } => Some(key),
            _ => None,
        })
}
```
<!-- END COMPILED: device_event -->

<!-- API: engine::ControlEvent -->

<!-- API: engine::ControlEventKind -->

<!-- API: engine::DeviceEvent -->

<!-- API: engine::DeviceEventKind -->

<!-- API: engine::MAX_INPUT_EVENTS -->

## Learn More

Read the [input guide](@/concepts/input.md) for fixed-rate simulation advice.
