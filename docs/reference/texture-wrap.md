+++
title = "TextureWrap"
+++

`TextureWrap` controls what mesh sampling does at texture-coordinate edges along an axis. ClampToEdge uses the edge texel; Repeat tiles a complete texture for repeated surfaces. `MeshInit::wrap` takes one `TextureWrap` for both axes, or a `MeshWrap` with one across (`horizontal`) and one down (`vertical`), for a picture that repeats one way and keeps its edges the other, such as a floor strip repeated across. This is sampling policy rather than geometry clipping. A linearly filtered image (`ImageData::with_filter`) blends its last texels with its first across each repeat, and nothing past an edge that clamps, as repeating hardware would, on GPU renderers for images within the mesh texture limit. The CPU renderer uses nearest sampling. On the GPU, the engine samples a copy bordered with the image's opposite edges rather than relying on GPU repeat, which GLES 2 and WebGL 1 allow only for sizes that are powers of two. Along an axis where the image is too large for that border, the shader blends across the repeat's edge itself.

Atlas regions cannot repeat because sampling beyond the region could select neighboring sheet content. The renderer rejects that source/wrap combination instead of presenting it as a portable feature.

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

<!-- API: engine::TextureWrap -->

<!-- API: engine::MeshWrap -->

## Continue

Related types: [MeshSource](@/reference/mesh-source.md), [MeshGeometry](@/reference/mesh-geometry.md), [SpriteRegion](@/reference/sprite-region.md).

[Meshes](@/concepts/meshes.md) connects geometry, UVs and retained sources. [Layers and transforms](@/concepts/layers-transforms.md) explains coordinate composition.
