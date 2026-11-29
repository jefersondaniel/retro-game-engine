+++
title = "Transform2D"
+++

`Transform2D` represents a portable affine transform for logical 2D coordinates. Layers use it to move a camera or a group of retained items without individually rewriting every item's position. Sprites and meshes also take one as `local_transform`, applied before their own scale, flips, and rotation, for shapes those cannot make: `Transform2D::skew` slants an image, for example into a shadow leaning away from a light ([Extra shapes](@/concepts/atlases-sprites.md#extra-shapes-local-transform)).

The engine uses y-down coordinates and radians for rotation. Translation, scale, rotation and skew constructors describe mathematical transforms; they are not animation controllers. Keep the camera position in game state and derive the layer transform from it.

## Use it

The camera helper translates a layer left by 32 logical units. Its items retain their own local positions.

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

<!-- API: engine::Transform2D -->

## Continue

Related types: [MeshGeometry](@/reference/mesh-geometry.md), [MeshSource](@/reference/mesh-source.md), [MeshInit](@/reference/mesh-init.md), [MeshMutation](@/reference/mesh-mutation.md).

[Meshes](@/concepts/meshes.md) connects geometry, UVs and retained sources. [Layers and transforms](@/concepts/layers-transforms.md) explains coordinate composition.
