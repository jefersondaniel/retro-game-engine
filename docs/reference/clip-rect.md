+++
title = "ClipRect"
+++

`ClipRect` describes a finite positive rectangle whose coordinate space is supplied by ItemClip or LayerClip. It is useful for panels, viewports and HUD boundaries without changing the source texture or mesh geometry.

The constructor rejects nonfinite coordinates and nonpositive dimensions. A transformed clip becomes conservative screen-aligned bounds for backend scissoring; it is not an arbitrary rotated mask or stencil shape.

## Use it

Give `xywh` the left edge, top edge, width and height. Here the sprite can draw only inside a 160 by 90 rectangle at the top left of the screen.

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

<!-- API: engine::ClipRect -->

## Continue

Related types: [Color](@/reference/color.md), [ColorTransform](@/reference/color-transform.md), [BlendMode](@/reference/blend-mode.md), [ItemClip](@/reference/item-clip.md).

[Blend and clip](@/concepts/blending-clipping.md) explains composition and clip spaces. [Layers and transforms](@/concepts/layers-transforms.md) connects those settings to scene coordinates.
