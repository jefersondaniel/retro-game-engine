+++
title = "MeshSource"
+++

`MeshSource` selects an image, sprite region or palette variant for retained triangles. It parallels SpriteSource so resource lifetime and palette sharing stay consistent across quad and mesh drawing.

Atlas-region meshes use region-relative UVs within zero to one and cannot repeat-wrap. Complete image and palette sources can use the supported wrap modes. Source changes are validated with the retained geometry and wrap state before mutation commits.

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
            MeshVertex {
                position: vec2(0.0, 0.0),
                uv: vec2(0.0, 0.0),
                color: Color::WHITE,
            },
            MeshVertex {
                position: vec2(32.0, 0.0),
                uv: vec2(1.0, 0.0),
                color: Color::WHITE,
            },
            MeshVertex {
                position: vec2(0.0, 32.0),
                uv: vec2(0.0, 1.0),
                color: Color::WHITE,
            },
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

Related types: [MeshGeometry](/reference/mesh-geometry/), [MeshInit](/reference/mesh-init/), [MeshMutation](/reference/mesh-mutation/), [Transform2D](/reference/transform2-d/).

[Meshes](/concepts/meshes/) connects geometry, UVs and retained sources. [Layers and transforms](/concepts/layers-transforms/) explains coordinate composition.
