+++
title = "TextInit"
+++

Pass a `Font` and a `LayerId` to `TextInit::new`, then give the result
to `ctx.renderer.create_text` once. Save the returned `ItemId` for
later changes. The font may still be loading.

A new label starts at (0, 0) with an empty string, white letters and
a size of 16 logical pixels. Supply some text to see it. A size of
zero is an error. The position marks the top of the first line.
[Alignment](@/reference/text-align.md) decides where the line starts
relative to x.

## Use it

In `new` with `use engine::prelude::*;`, set `FONT` to the
[score menu's font path](@/concepts/text-fonts.md#showing-text),
`"assets/fonts/kenney_pixel.ttf"`. Keep `label` in your game.

<!-- BEGIN COMPILED: score-label -->

```rust
        let font = ctx.assets.load_ttf(FONT);
        let hud = ctx.renderer.create_layer(LayerConfig { priority: 100 })?;
        let label = ctx.renderer.create_text(
            TextInit::new(font, hud)
                .text("Score 0")
                .font_size_px(24)
                .position(vec2(20.0, 16.0))
                .color(Color::rgb(1.0, 0.82, 0.36)),
        )?;
```
<!-- END COMPILED: score-label -->

## Measure and stretch

This alternative helper centers a left-aligned title. It measures
the original string, then allows twice that width for the stretch.
Pass an existing font and layer from `frame`. On `Ok(None)` try again
later. On `Ok(Some(item))` keep the item and stop calling the helper
or you will make duplicates. A failed load returns an error.

<!-- BEGIN COMPILED: reference-text-measure -->

```rust
/// Centers a title stretched to twice its width, once its font has loaded.
pub fn centered_title(
    ctx: &mut FrameContext<'_>,
    font: Font,
    layer: LayerId,
) -> engine::Result<Option<ItemId>> {
    if let Some(error) = ctx.renderer.font_error(font)? {
        anyhow::bail!("font failed to load: {error}");
    }
    let Some(size) = ctx.renderer.measure_text(font, 16, "ROUND 1")? else {
        return Ok(None); // the font is still loading
    };
    let scale = vec2(2.0, 1.0);
    let x = (ctx.renderer.viewport().size.x as f32 - size.x * scale.x) / 2.0;
    let item = ctx.renderer.create_text(
        TextInit::new(font, layer)
            .text("ROUND 1")
            .font_size_px(16)
            .position(vec2(x, 24.0))
            .scale(scale),
    )?;
    debug_assert_eq!(ctx.renderer.text_size(item)?, Some(size * scale));
    Ok(Some(item))
}
```
<!-- END COMPILED: reference-text-measure -->

<!-- API: engine::TextInit -->

## Continue

[Compare size and scale](@/concepts/text-layout.md#size-and-scale)
or [change the label](@/reference/text-mutation.md).
