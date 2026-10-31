+++
title = "InputEvent"
+++

`ctx.input.events()` lists what changed since the previous frame, oldest first. Snapshots say what is held now; events say what happened and in which order. Read them when a game runs its own fixed tick at a different rate from the display, or matches button sequences where order and short taps matter, such as fighting-game commands.

Each event has a `sequence` number that grows for the whole run, a host `time`, and a `kind`:

- `Key`, `ControllerButton`, and `ControllerConnected` are raw device changes;
- `Player` and `System` follow the raw change that moved a mapped control, after keyboard bindings, controller assignment, and the default controller mapping.

A tap shorter than a frame appears as a press followed by a release. Event times share a clock with `ctx.input.sample_time()`, so a game can place events between its own ticks; only differences between times are meaningful. Hosts that poll stamp changes with the sample time: browser gamepads use the pad's own timestamp, and libretro uses frame time. A stick crossing the deadzone moves a player direction without a raw button event.

A frame keeps at most `MAX_INPUT_EVENTS` events. Past that the list is cut short, `events_overflowed()` is true, and snapshots stay correct.

## Example

The example uses `engine::prelude::*`; explicit `engine::` paths name types outside the prelude. Functions accepting `FrameContext` are helpers called from your game callback.

<!-- BEGIN COMPILED: input_event -->

```rust
/// Player 1's presses since the previous frame, oldest first, including taps
/// shorter than a frame.
pub fn p1_presses(ctx: &FrameContext<'_>, history: &mut Vec<PlayerButton>) {
    for event in ctx.input.events() {
        if let InputEventKind::Player {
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

<!-- API: engine::InputEvent -->

<!-- API: engine::InputEventKind -->

<!-- API: engine::MAX_INPUT_EVENTS -->

## Learn More

Read the [input guide](/concepts/input/) for fixed-rate simulation advice.
