+++
title = "ActionBinding"
+++

Give gameplay meaning to a portable control without scattering button choices throughout game logic. An action such as `"confirm"` or `"jump"` can be read by name from `SampledInputs`, while its binding stays in startup configuration.

Several bindings may share an action name; the action is held while any bound control is down. Its pressed and released edges follow the combined state, so releasing one of two held controls does not release the action. This layer is optional: direct player and system queries remain available.

## Example

The example uses `engine::prelude::*`; explicit `engine::` paths name types outside the prelude. Functions accepting `FrameContext` are helpers called from your game callback.

<!-- BEGIN COMPILED: action_binding -->

```rust
pub fn action_binding() -> ActionBinding {
    ActionBinding::player("jump", PlayerId::P1, PlayerButton::A)
}
```
<!-- END COMPILED: action_binding -->

Add the result to `InputConfig::with_actions` and configure the underlying keyboard mapping if needed. An undeclared name queried with `ctx.input.action(name)` returns an empty button state.

<!-- API: engine::ActionBinding -->

## Learn More

Read the [input guide](@/concepts/input.md) for the complete workflow. Follow [Move a character](@/tutorials/move-a-sprite.md) to connect input to retained graphics.
