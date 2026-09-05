+++
title = "Projection"
+++

`Projection` selects the policy for fitting logical content to physical pixels. It makes the choice between preserved aspect ratio, crisp integer enlargement and full-area stretching explicit in startup or runtime viewport configuration.

Projection does not change the game's logical positions or create a camera. Letterbox bars and output scaling also affect pointer mapping, which the host applies when building the next sampled input snapshot.

## Use it

The integer-scale constructor selects Projection::IntegerScale while supplying a logical size. Use the other ViewportConfig constructors for alternative fitting policies.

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

<!-- API: engine::Projection -->

## Continue

Related types: [ViewportConfig](/reference/viewport-config/), [InvalidLogicalViewport](/reference/invalid-logical-viewport/), [Renderer](/reference/renderer/).

[Viewport and projection](/concepts/viewport-projection/) explains fitting and pointer mapping. [Logical Viewport](/examples/logical-viewport/) demonstrates runtime changes.
