+++
title = "InvalidLogicalViewport"
+++

Use `InvalidLogicalViewport` to explain why the renderer refused a
size chosen in a settings menu. The renderer checks both dimensions
before changing anything. A failed request leaves both the old size
and the old [projection](@/reference/projection.md) in place.

- `ZeroSize` means the width or height was zero. Ask for at least one
  unit on each axis.
- `ExceedsMaximum` includes the requested dimensions and the host's
  limits. Read `ctx.renderer.max_logical_viewport_size()` for the current
  limits when offering choices.

## Keep the menu open on a bad size {#use-it}

Import `engine::prelude::*` and call `try_size` from `Game::frame`.
Try `uvec2(0, 180)` to exercise the rejection path. After `?`, a
`false` result means the menu should keep its previous selection.
A `true` result installs the new size with letterboxing. Other errors
go back to the caller.

<!-- BEGIN COMPILED: try-viewport -->

```rust
pub fn try_size(ctx: &mut FrameContext<'_>, size: UVec2) -> engine::Result<bool> {
    match ctx
        .renderer
        .set_logical_viewport(ViewportConfig::letterbox(size))
    {
        Ok(()) => Ok(true),
        Err(error) if error.is::<InvalidLogicalViewport>() => Ok(false),
        Err(error) => Err(error),
    }
}
```
<!-- END COMPILED: try-viewport -->

<!-- API: engine::InvalidLogicalViewport -->

## Continue

Related types: [ViewportConfig](@/reference/viewport-config.md), [Projection](@/reference/projection.md), [Renderer](@/reference/renderer.md).

[Viewport and projection](@/concepts/viewport-projection.md) explains fitting and pointer mapping. [Logical Viewport](@/examples/logical-viewport.md) demonstrates runtime changes.
