+++
title = "ButtonState"
+++

Distinguish a held button from the frame when it changes. Use `is_down` for continuous movement, `pressed` for a one-time jump or menu selection, and `released` for ending an interaction. Reading a state does not consume it.

Edges compare the previous and current host samples. They belong to the delivered frame, not to an independent fixed simulation tick. If your game runs its own fixed-step loop, latch an edge until a simulation step handles it rather than discarding it on a frame with no step.

## Example

The example uses `engine::prelude::*`; explicit `engine::` paths name types outside the prelude. Functions accepting `FrameContext` are helpers called from your game callback.

<!-- BEGIN COMPILED: button_state -->

```rust
pub fn button_state(ctx: &FrameContext<'_>) -> bool {
    ctx.input.players().p1().a().pressed()
}
```
<!-- END COMPILED: button_state -->

The helper checks one portable player action. For tests or game-side helpers, `from_down_transition(false, true)` produces a pressed/down state without accessing a device.

<!-- API: engine::ButtonState -->

## Learn More

Read the [input guide](/concepts/input/) for the complete workflow. Follow [Move a sprite](/tutorials/move-a-sprite/) to connect input to retained graphics.
