+++
title = "MeshVertex"
+++

`MeshVertex` supplies one local position, texture coordinate and color for an indexed triangle. Geometry can share a vertex between triangles, while per-vertex colors provide tint gradients without separate material objects.

Position is transformed by the mesh and then its layer. UVs use the mesh source's normalized texture space, including region-relative coordinates for atlas sources. Finite position/UV, positive `w` and index validation occurs when constructing MeshGeometry.

`MeshVertex::new` draws flat, with `w` 1. A surface turned in depth, such as a card flipping, gives each corner its projected position and a `w` that grows with its distance: the texture is then mapped in perspective instead of bending along the triangles' shared edge (ADR 0058).

## Use it

The triangle uses a complete image with clamped UVs. Supply an existing layer and image from this runtime; the helper returns a retained ItemId.

The checked example uses `use engine::prelude::*;`. Functions receiving
`FrameContext`, layers or handles run inside an initialized game callback; the
parameters identify setup supplied by the caller.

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

<!-- API: engine::MeshVertex -->

## Continue

Related types: [MeshGeometry](@/reference/mesh-geometry.md), [MeshSource](@/reference/mesh-source.md), [MeshInit](@/reference/mesh-init.md), [MeshMutation](@/reference/mesh-mutation.md).

[Meshes](@/concepts/meshes.md) connects geometry, UVs and retained sources. [Layers and transforms](@/concepts/layers-transforms.md) explains coordinate composition.
