+++
title = "ButtonState"
+++

Distinguish a held button from the frame when it changes. Use `is_down` for continuous movement, `pressed` for a one-time jump or menu selection, and `released` for ending an interaction. Reading a state does not consume it.

Keyboard, controller, player and system buttons retain observed presses and releases between frames. A complete tap can report both while up, and a release followed by a press can report both while down. Pointer buttons compare consecutive samples and can miss a complete tap. Named actions combine their controls and can miss a release and re-press while the action stays down. Edges belong to the delivered frame, not to an independent fixed simulation tick. If your game runs its own fixed-step loop, latch an edge until a simulation step handles it, or read the ordered `ctx.input.control_events()` (player and system buttons) or `ctx.input.device_events()` (keys and pads).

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

Read the [input guide](@/concepts/input.md) for the complete workflow. Follow [Move a character](@/tutorials/move-a-sprite.md) to connect input to retained graphics.
