+++
title = "BlendMode"
+++

`BlendMode` controls how a rendered item combines with the pixels already in the target. Alpha blending is the ordinary sprite/text default; other modes support additive light, subtraction, multiplication and explicitly weighted source/destination composition. A fully transparent pixel leaves the destination unchanged except with `None`, which replaces the destination even at zero alpha ([Blend modes](@/concepts/blending-clipping.md#blend-modes)).

Blend mode belongs to retained draw state, not the image resource. It can change batching boundaries because adjacent items must have compatible blending to share a draw. Preserve item order when choosing effects; the engine does not reorder overlapping objects to optimize a mode.

## Use it

Set `blend` on the sprite mutation to change how the sprite mixes with the background. Here `Alpha` restores the usual transparency.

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

<!-- API: engine::BlendMode -->

## Continue

Related types: [Color](@/reference/color.md), [ColorTransform](@/reference/color-transform.md), [ItemClip](@/reference/item-clip.md), [LayerClip](@/reference/layer-clip.md).

[Blend and clip](@/concepts/blending-clipping.md) explains composition and clip spaces. [Layers and transforms](@/concepts/layers-transforms.md) connects those settings to scene coordinates.
