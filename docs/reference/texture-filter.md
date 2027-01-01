+++
title = "TextureFilter"
+++

`TextureFilter` selects nearest-neighbor or linear texture sampling. Nearest keeps pixel-art edges hard, while linear interpolates neighboring texels and can smooth scaled content. Filtering changes sample appearance, not geometry or text layout metrics.

TextOptions carries a filter choice for text pages, and `ImageData::with_filter` one for every sprite and mesh of an image; images in one atlas may use different filters. A sprite larger than the GPU's texture limit draws in tiles. Linear tiles include a neighboring texel at each join. A mesh using an oversized image draws nothing. Use a smaller image for the mesh. The CPU renderer uses nearest sampling. Choose it with text snapping and output scaling in mind: filtering alone does not make fractional physical positions align to pixel boundaries.

## Use it

The label helper selects nearest filtering and physical glyph snapping separately.

The checked example uses `use engine::prelude::*;`. Functions receiving
`FrameContext`, layers or handles run inside an initialized game callback; the
parameters identify setup supplied by the caller.

<!-- BEGIN COMPILED: reference-text -->

```rust
pub struct LabelResources {
    pub font: Font,
    pub item: ItemId,
}
pub fn label(ctx: &mut FrameContext<'_>, layer: LayerId) -> anyhow::Result<LabelResources> {
    let font = ctx.assets.load_ttf("game/hud.ttf");
    let options = TextOptions::default()
        .align(TextAlign::Left)
        .snap(TextSnap::Always)
        .filter(TextureFilter::Nearest);
    let item = ctx.renderer.create_text(
        TextInit::new(font, layer)
            .text("Score: 0")
            .font_size_px(16)
            .position(vec2(8.0, 8.0))
            .options(options),
    )?;
    ctx.renderer
        .update_text(item, TextMutation::new().text("Score: 1"))?;
    Ok(LabelResources { font, item })
}
```
<!-- END COMPILED: reference-text -->

<!-- API: engine::TextureFilter -->

## Continue

Related types: [TextOptions](@/reference/text-options.md), [TextSnap](@/reference/text-snap.md), [ViewportConfig](@/reference/viewport-config.md).

[Blend and clip](@/concepts/blending-clipping.md) explains composition and clip spaces. [Layers and transforms](@/concepts/layers-transforms.md) connects those settings to scene coordinates.
