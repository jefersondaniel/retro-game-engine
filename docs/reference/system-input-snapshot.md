+++
title = "SystemInputSnapshot"
+++

Read portable Back and Menu requests that are separate from an individual player’s action buttons. Keeping them in a system snapshot gives game code one place to handle navigation such as opening a pause menu.

The snapshot reports button state; it does not automatically pause the game or quit the host. Your game decides the response. Configure suitable keyboard defaults, and use the same queries when another host supplies these system controls.

## Example

The example uses `engine::prelude::*`; explicit `engine::` paths name types outside the prelude. Functions accepting `FrameContext` are helpers called from your game callback.

<!-- BEGIN COMPILED: system_input_snapshot -->

```rust
pub fn system_input_snapshot(ctx: &FrameContext<'_>) -> bool {
    ctx.input.system().menu().pressed()
}
```
<!-- END COMPILED: system_input_snapshot -->

A game can toggle its own pause-menu state when this returns true. Use a held-state query only if the intended interaction should continue while the control remains down.

<!-- API: engine::SystemInputSnapshot -->

## Learn More

Read the [input guide](@/concepts/input.md) for the complete workflow. Follow [Move a character](@/tutorials/move-a-sprite.md) to connect input to retained graphics.
