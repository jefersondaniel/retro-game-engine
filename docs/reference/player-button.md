+++
title = "PlayerButton"
+++

Name a portable control belonging to one player: four directions, six arcade-style action buttons, Start, and Select. Use this enum for data-driven bindings or generic queries when a named method such as `player.a()` would be less convenient.

The action letters are logical engine controls. A physical gamepad’s printed A button is not automatically `PlayerButton::A`; host mapping translates physical layouts into the portable contract. Keep gameplay meaning in an `ActionBinding` if names such as `"jump"` or `"heavy_attack"` are clearer.

## Example

The example uses `engine::prelude::*`; explicit `engine::` paths name types outside the prelude. Functions accepting `FrameContext` are helpers called from your game callback.

<!-- BEGIN COMPILED: player_button -->

```rust
pub fn player_button(ctx: &FrameContext<'_>, button: PlayerButton) -> bool {
    ctx.input.players().p1().button(button).pressed()
}
```
<!-- END COMPILED: player_button -->

The same enum is used in `KeyboardBinding::player` and `ActionBinding::player`. Reading a button does not consume its edge.

<!-- API: engine::PlayerButton -->

## Learn More

Read the [input guide](@/concepts/input.md) for the complete workflow. Follow [Move a character](@/tutorials/move-a-sprite.md) to connect input to retained graphics.
