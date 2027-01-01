+++
title = "TextureFilter"
+++

`TextureFilter` selects nearest-neighbor or linear texture sampling. Nearest keeps pixel-art edges hard, while linear interpolates neighboring texels and can smooth scaled content. Filtering changes sample appearance, not geometry or text layout metrics.

TextOptions carries a filter choice for text pages, and `ImageData::with_filter` one for every sprite and mesh of an image; images in one atlas may use different filters. A sprite larger than the GPU's texture limit draws in tiles. Linear tiles include a neighboring texel at each join. A mesh using an oversized image draws nothing. Use a smaller image for the mesh. The CPU renderer uses nearest sampling. Choose it with text snapping and output scaling in mind: filtering alone does not make fractional physical positions align to pixel boundaries.

## Use it

For a sliding label, try linear filtering with pixel snapping off.
Pass the result of `moving_label(font, layer)` to `ctx.renderer.create_text`
once, then update its position. Compare with `Nearest` at the same speed.

Add the helper beside your game with `use engine::prelude::*;`.
Pass the font and layer you want the label to use.

<!-- BEGIN COMPILED: moving-label -->

```rust
pub fn moving_label(font: Font, layer: LayerId) -> TextInit {
    let options = TextOptions::default()
        .snap(TextSnap::Never)
        .filter(TextureFilter::Linear);
    TextInit::new(font, layer)
        .text("Bonus")
        .position(vec2(12.5, 40.0))
        .options(options)
}
```
<!-- END COMPILED: moving-label -->

<!-- API: engine::TextureFilter -->

## Continue

Related types: [TextOptions](@/reference/text-options.md), [TextSnap](@/reference/text-snap.md), [ViewportConfig](@/reference/viewport-config.md).

[Blend and clip](@/concepts/blending-clipping.md) explains composition and clip spaces. [Layers and transforms](@/concepts/layers-transforms.md) connects those settings to scene coordinates.
