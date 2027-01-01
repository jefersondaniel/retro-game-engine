+++
title = "ActionInputSnapshot"
+++

Store the resolved button states of named actions. The host combines each action’s configured portable controls and calculates edges for their combined state. Game code normally reaches those values through `ctx.input.action(name)`.

The public snapshot type also supports querying an existing value directly. Its default is empty and querying an unknown name returns the default empty `ButtonState`. It has no public game-side setter and does not create bindings when you query it.

## Example

The example uses `engine::prelude::*`; explicit `engine::` paths name types outside the prelude. Functions accepting `FrameContext` are helpers called from your game callback.

<!-- BEGIN COMPILED: action_input_snapshot -->

```rust
pub fn action_input_snapshot(actions: &engine::ActionInputSnapshot) -> bool {
    actions.action("confirm").pressed()
}
```
<!-- END COMPILED: action_input_snapshot -->

This helper demonstrates the snapshot query itself. In an ordinary `Game::frame`, query `ctx.input.action("confirm")`; declare that name through `ActionBinding` in your input configuration.

<!-- API: engine::ActionInputSnapshot -->

## Learn More

Read the [input guide](@/concepts/input.md) for the complete workflow. Follow [Move a character](@/tutorials/move-a-sprite.md) to connect input to retained graphics.
