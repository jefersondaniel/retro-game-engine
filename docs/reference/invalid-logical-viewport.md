+++
title = "InvalidLogicalViewport"
+++

`InvalidLogicalViewport` reports a rejected logical size: zero dimensions or dimensions beyond the renderer's supported maximum. It makes bad viewport configuration distinguishable from unrelated renderer failures.

A rejected runtime change leaves the existing viewport active. Correct the requested logical dimensions rather than attempting to drive physical window resizing through this error. The displayed method details identify the exact payload fields for each cause.

## Use it

The example propagates an error with ?. A settings menu can instead downcast it and retain its previous viewport selection.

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

<!-- API: engine::InvalidLogicalViewport -->

## Continue

Related types: [ViewportConfig](@/reference/viewport-config.md), [Projection](@/reference/projection.md), [Renderer](@/reference/renderer.md).

[Viewport and projection](@/concepts/viewport-projection.md) explains fitting and pointer mapping. [Logical Viewport](@/examples/logical-viewport.md) demonstrates runtime changes.
