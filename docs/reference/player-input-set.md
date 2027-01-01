+++
title = "PlayerInputSet"
+++

Access the snapshots for every player declared by the game. This is a set of logical slots, not a list of currently connected devices. Keeping those slots stable avoids silently turning player two into player one when a controller disconnects.

Player one always exists for a valid configuration, so `p1` returns a reference directly. `p2`, `p3`, `p4`, and arbitrary `player` lookup return `Option`. Iteration yields the slot ID together with its snapshot; an inactive or unavailable slot still has an empty snapshot.

## Example

The example uses `engine::prelude::*`; explicit `engine::` paths name types outside the prelude. Functions accepting `FrameContext` are helpers called from your game callback.

<!-- BEGIN COMPILED: player_input_set -->

```rust
pub fn player_input_set(ctx: &FrameContext<'_>) -> usize {
    ctx.input
        .players()
        .iter()
        .filter(|(_, player)| player.start().pressed())
        .count()
}
```
<!-- END COMPILED: player_input_set -->

Configure the intended player count at startup. Do not infer controller connection status from whether a logical player slot exists.

<!-- API: engine::PlayerInputSet -->

## Learn More

Read the [input guide](@/concepts/input.md) for the complete workflow. Follow [Move a character](@/tutorials/move-a-sprite.md) to connect input to retained graphics.
