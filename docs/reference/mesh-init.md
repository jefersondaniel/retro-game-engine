+++
title = "MeshInit"
+++

`MeshInit` combines a layer, texture source and validated geometry with optional transform and draw settings. It is the complete description passed to Renderer::create_mesh, not a per-frame draw command.

Defaults use clamped wrap, zero position/origin/rotation/z, unit scale, white modulation and alpha blend. Use MeshMutation for later partial updates so unchanged geometry and source remain retained.

## Use it

Pass the layer, image source and triangle geometry to `MeshInit::new`. Set the wrap mode before handing the result to `create_mesh`.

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

<!-- API: engine::MeshInit -->

## Continue

Related types: [MeshGeometry](@/reference/mesh-geometry.md), [MeshSource](@/reference/mesh-source.md), [MeshMutation](@/reference/mesh-mutation.md), [Transform2D](@/reference/transform2-d.md).

[Meshes](@/concepts/meshes.md) connects geometry, UVs and retained sources. [Layers and transforms](@/concepts/layers-transforms.md) explains coordinate composition.
