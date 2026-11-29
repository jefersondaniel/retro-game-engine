+++
title = "ViewportConfig"
+++

`ViewportConfig` defines the renderer's logical coordinate size and how that content fits a physical output. It lets gameplay use a consistent coordinate system while windows and browser canvases change dimensions.

Letterbox preserves aspect ratio, IntegerScale prefers whole-number scaling with a fractional fallback when necessary, and Stretch fills the output independently on each axis. Runtime changes validate against backend limits and affect later pointer sampling, not the snapshot already supplied to this frame.

## Use it

Change the renderer viewport during a callback. The physical output is still owned by the host; this helper does not resize a window.

The checked example uses `use engine::prelude::*;`. Functions receiving
`FrameContext`, layers or handles run inside an initialized game callback; the
parameters identify setup supplied by the caller.

<!-- BEGIN COMPILED: reference-viewport -->

```rust
pub fn resize_logical(ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
    ctx.renderer
        .set_logical_viewport(ViewportConfig::integer_scale(uvec2(320, 180)))?;
    // Input was sampled before this callback; the next frame uses the new fit.
    Ok(())
}
```
<!-- END COMPILED: reference-viewport -->

<!-- API: engine::ViewportConfig -->

## Continue

Related types: [Projection](@/reference/projection.md), [InvalidLogicalViewport](@/reference/invalid-logical-viewport.md), [Renderer](@/reference/renderer.md).

[Viewport and projection](@/concepts/viewport-projection.md) explains fitting and pointer mapping. [Logical Viewport](@/examples/logical-viewport.md) demonstrates runtime changes.
