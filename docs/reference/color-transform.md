+++
title = "ColorTransform"
+++

`ColorTransform` expresses per-item desaturation, inversion and additive RGB effects without a custom shader. The renderer applies them in a fixed order: desaturate toward the weighted gray, invert, multiply by the item's color modulation, add, clamp. Sampled alpha is only multiplied by the modulation alpha.

Identity adds no RGB, performs no inversion and desaturates by zero. Additive color ignores its alpha component and is signed and unclamped; desaturation is clamped to zero through one, with weights from [GrayscaleWeights](@/reference/grayscale-weights.md). Fluent operations change one component without erasing the others.

## Use it

The helper composes the setting with existing retained state. Apply sprite updates only to sprite ItemIds; other item types have their own mutation builders.

The checked example uses `use engine::prelude::*;`. Functions receiving
`FrameContext`, layers or handles run inside an initialized game callback; the
parameters identify setup supplied by the caller.

<!-- BEGIN COMPILED: reference-draw-state -->

```rust
pub fn highlight(ctx: &mut FrameContext<'_>, item: ItemId) -> anyhow::Result<()> {
    ctx.renderer.update_sprite(
        item,
        SpriteMutation::new()
            .color_mod(Color::rgba(1.0, 0.7, 0.7, 1.0))
            .color_transform(ColorTransform::grayscale(0.5))
            .blend(BlendMode::Alpha)
            .clip(ItemClip::screen(ClipRect::xywh(0.0, 0.0, 160.0, 90.0)?)),
    )
}
pub fn camera(ctx: &mut FrameContext<'_>, layer: LayerId) -> anyhow::Result<()> {
    ctx.renderer
        .set_layer_transform(layer, Transform2D::translation(vec2(-32.0, 0.0)))?;
    ctx.renderer
        .set_layer_clip(layer, LayerClip::screen_xywh(0.0, 0.0, 320.0, 180.0)?)
}
```
<!-- END COMPILED: reference-draw-state -->

<!-- API: engine::ColorTransform -->

## Continue

Related types: [Color](@/reference/color.md), [BlendMode](@/reference/blend-mode.md), [ItemClip](@/reference/item-clip.md), [LayerClip](@/reference/layer-clip.md).

[Blend and clip](@/concepts/blending-clipping.md) explains composition and clip spaces. [Layers and transforms](@/concepts/layers-transforms.md) connects those settings to scene coordinates.
