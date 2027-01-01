+++
title = "PlayerInputSnapshot"
+++

Read one player’s portable directional and action buttons. The six action names A, B, C, X, Y, and Z describe the engine’s arcade-style layout; they are not literal labels printed on a particular gamepad.

The host maps physical devices into this vocabulary before the callback. Named queries such as `left` and `a` and the enum-based `button` query return the same `ButtonState`. Use direct queries for simple games or named actions when you want gameplay names such as `"attack"`.

## Example

The example uses `engine::prelude::*`; explicit `engine::` paths name types outside the prelude. Functions accepting `FrameContext` are helpers called from your game callback.

<!-- BEGIN COMPILED: player_input_snapshot -->

```rust
pub fn player_input_snapshot(ctx: &FrameContext<'_>) -> f32 {
    let player = ctx.input.players().p1();
    f32::from(player.right().is_down()) - f32::from(player.left().is_down())
}
```
<!-- END COMPILED: player_input_snapshot -->

This gives a horizontal input direction. Multiply by speed and elapsed seconds in your game’s movement code; the snapshot itself does not apply movement, normalize diagonals, or define collision rules.

<!-- API: engine::PlayerInputSnapshot -->

## Learn More

Read the [input guide](@/concepts/input.md) for the complete workflow. Follow [Move a character](@/tutorials/move-a-sprite.md) to connect input to retained graphics.
