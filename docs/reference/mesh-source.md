+++
title = "MeshSource"
+++

`MeshSource` selects an image, sprite region or palette variant for retained triangles. It parallels SpriteSource so resource lifetime and palette sharing stay consistent across quad and mesh drawing.

Atlas-region meshes use region-relative UVs within zero to one and cannot repeat-wrap. Complete image and palette sources can use the supported wrap modes. Source changes are validated with the retained geometry and wrap state before mutation commits.

## Use it

Choose `MeshSource::Image` to map the triangle’s texture coordinates across the full image.

<!-- BEGIN COMPILED: reference-mesh -->

```rust
pub fn triangle(
    ctx: &mut FrameContext<'_>,
    layer: LayerId,
    image: Image,
) -> anyhow::Result<ItemId> {
    let geometry = MeshGeometry::indexed_triangles(
        vec![
            MeshVertex::new(vec2(0.0, 0.0), vec2(0.0, 0.0), Color::WHITE),
            MeshVertex::new(vec2(32.0, 0.0), vec2(1.0, 0.0), Color::WHITE),
            MeshVertex::new(vec2(0.0, 32.0), vec2(0.0, 1.0), Color::WHITE),
        ],
        vec![0, 1, 2],
    )?;
    let item = ctx.renderer.create_mesh(
        MeshInit::new(layer, MeshSource::Image(image), geometry).wrap(TextureWrap::ClampToEdge),
    )?;
    ctx.renderer
        .update_mesh(item, MeshMutation::new().position(vec2(16.0, 16.0)))?;
    Ok(item)
}
```
<!-- END COMPILED: reference-mesh -->

<!-- API: engine::MeshSource -->

## Continue

Related types: [MeshGeometry](@/reference/mesh-geometry.md), [MeshInit](@/reference/mesh-init.md), [MeshMutation](@/reference/mesh-mutation.md), [Transform2D](@/reference/transform2-d.md).

[Meshes](@/concepts/meshes.md) connects geometry, UVs and retained sources. [Layers and transforms](@/concepts/layers-transforms.md) explains coordinate composition.
