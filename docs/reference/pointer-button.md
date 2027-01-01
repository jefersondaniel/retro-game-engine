+++
title = "PointerButton"
+++

Identify a portable pointer button in a binding or generic snapshot query. The engine currently exposes only `Primary`, allowing a mouse click or primary touch interaction to share one game-facing name.

This is deliberately a small vocabulary. Secondary buttons, wheel input, and multitouch gestures are not represented. Treat primary pointer input as an interaction signal and use `PointerInputSnapshot::position` to decide where it occurred.

## Example

The example uses `engine::prelude::*`; explicit `engine::` paths name types outside the prelude. Functions accepting `FrameContext` are helpers called from your game callback.

<!-- BEGIN COMPILED: pointer_button -->

```rust
pub fn pointer_button() -> ActionBinding {
    ActionBinding::pointer("select", PointerButton::Primary)
}
```
<!-- END COMPILED: pointer_button -->

Add this binding to your action configuration, then combine the action state with the current pointer position when performing a hit test.

<!-- API: engine::PointerButton -->

## Learn More

Read the [input guide](@/concepts/input.md) for the complete workflow. Follow [Move a character](@/tutorials/move-a-sprite.md) to connect input to retained graphics.
