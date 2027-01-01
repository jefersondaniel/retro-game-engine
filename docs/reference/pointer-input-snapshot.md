+++
title = "PointerInputSnapshot"
+++

Read the primary pointer in the game’s logical coordinate space. The host accounts for presentation scaling and letterboxing, allowing the same hit-test coordinates to work in a resized window or browser canvas.

`position` is optional: a pointer outside the presented game area has no logical position. Its outside delta is zero. The current contract tracks a single primary pointer and button; it does not promise multiple touches, wheel input, capture, or an unrestricted desktop hover stream.

## Example

The example uses `engine::prelude::*`; explicit `engine::` paths name types outside the prelude. Functions accepting `FrameContext` are helpers called from your game callback.

<!-- BEGIN COMPILED: pointer_input_snapshot -->

```rust
pub fn pointer_input_snapshot(ctx: &FrameContext<'_>) -> Option<Vec2> {
    let pointer = ctx.input.pointer();
    if pointer.primary().pressed() {
        pointer.position()
    } else {
        None
    }
}
```
<!-- END COMPILED: pointer_input_snapshot -->

Use the returned position for your game’s hit testing. After changing the logical viewport, the new mapping takes effect when the host samples a later frame; it does not rewrite the snapshot already passed to this callback.

<!-- API: engine::PointerInputSnapshot -->

## Learn More

Read the [input guide](@/concepts/input.md#system-pointer-and-text) for the pointer's limits.
[Add touch controls](@/tutorials/touch-controls.md) shows how to use one pointer for a menu, walking and turning around.
