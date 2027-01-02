+++
title = "ViewportConfig"
+++

Use `ViewportConfig` when a settings menu changes the size of the game
area or how it fits the screen. The size is in game coordinates. A game
can use 320 × 180 on both a small window and a large display.

At startup, [GameConfig](@/reference/game-config.md) supplies
`internal_resolution` and `projection`. They default to 640 × 480 and
`Letterbox`. During play, read the current pair with `ctx.renderer.viewport()`.

## Change the size during play {#use-it}

Import `engine::prelude::*` and call `resize_logical(ctx)?` from
`Game::frame` when the player accepts the setting. The host still controls
the window size. On success, the renderer reports a size of 320 × 180 and
an integer fit. The pointer position in this frame still belongs to the
old layout. Wait for the next input sample before testing a click against
the new one.

<!-- BEGIN COMPILED: reference-viewport -->

```rust
pub fn resize_logical(ctx: &mut FrameContext<'_>) -> engine::Result<()> {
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
