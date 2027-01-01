+++
title = "PlayerId"
+++

Identify a configured player slot, independent of the operating system’s device identifier. `P1` is slot zero, `P2` is slot one, and so on. Use the same ID in control declarations and snapshot lookup to keep multiplayer input consistent.

Creating a `PlayerId` does not allocate a player or validate that the slot exists. `InputConfig::with_player_count` declares available slots; `PlayerInputSet::player` returns `None` for a slot outside that set. Input bindings are validated against that count during startup.

## Example

The example uses `engine::prelude::*`; explicit `engine::` paths name types outside the prelude. Functions accepting `FrameContext` are helpers called from your game callback.

<!-- BEGIN COMPILED: player_id -->

```rust
pub fn player_id(ctx: &FrameContext<'_>, slot: usize) -> bool {
    ctx.input
        .players()
        .player(PlayerId::from_index(slot))
        .is_some_and(|player| player.start().pressed())
}
```
<!-- END COMPILED: player_id -->

Use named constants for the first four slots when that improves readability. The arbitrary-index constructor supports the remaining slots up to the configured limit.

<!-- API: engine::PlayerId -->

## Learn More

Read the [input guide](@/concepts/input.md) for the complete workflow. Follow [Move a character](@/tutorials/move-a-sprite.md) to connect input to retained graphics.
