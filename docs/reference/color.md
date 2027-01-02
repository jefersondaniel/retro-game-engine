+++
title = "Color"
+++

`Color` is straight-alpha floating-point RGBA data used for clear colors, palettes and item modulation. White leaves sampled colors unchanged under multiplication; an opaque rgb constructor supplies alpha one.

Use color modulation for tint/opacity and ColorTransform for effects such as additive flashes or grayscale. Color values are data, not a material identity, so ordinary per-item tints do not require separate resource objects.

## Use it

Keep red and alpha at full strength and reduce green and blue to tint the sprite red without changing its opacity.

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

<!-- API: engine::Color -->

## Continue

Related types: [ColorTransform](@/reference/color-transform.md), [BlendMode](@/reference/blend-mode.md), [ItemClip](@/reference/item-clip.md), [LayerClip](@/reference/layer-clip.md).

[Blend and clip](@/concepts/blending-clipping.md) explains composition and clip spaces. [Layers and transforms](@/concepts/layers-transforms.md) connects those settings to scene coordinates.
