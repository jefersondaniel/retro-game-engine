+++
title = "SampledInputs"
+++

Read all controls captured for the current frame through `ctx.input`. The snapshot groups player, system, pointer, text, and named-action queries, every keyboard key (`keyboard`), every controller slot (`controllers`), and the ordered changes since the previous frame (`events`), so game logic never needs to ask a platform API for the current keyboard or mouse state.

The game receives an immutable view. Repeated reads in one callback see the same sample and do not consume edges. The host updates the underlying state between callbacks. An unavailable controller produces an empty state in its configured slot rather than changing player identities. To change which keys or pads drive players, use `ctx.input_bindings`.

## Example

The example uses `engine::prelude::*`; explicit `engine::` paths name types outside the prelude. Functions accepting `FrameContext` are helpers called from your game callback.

<!-- BEGIN COMPILED: sampled_inputs -->

```rust
pub fn sampled_inputs(ctx: &FrameContext<'_>) -> bool {
    let moving_right = ctx.input.players().p1().right().is_down();
    let back_pressed = ctx.input.system().back().pressed();
    moving_right && !back_pressed
}
```
<!-- END COMPILED: sampled_inputs -->

Configure inputs in `Game::config`, then read them here. Host-writing methods are listed separately from game operations; ordinary game code should not construct or mutate its own replacement host snapshot.

<!-- API: engine::SampledInputs -->

## Learn More

Read the [input guide](@/concepts/input.md) for the complete workflow. Follow [Move a sprite](@/tutorials/move-a-sprite.md) to connect input to retained graphics.
