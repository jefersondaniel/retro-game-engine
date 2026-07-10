+++
title = "Meshes"
weight = 130
+++

## When A Sprite Is Not Enough

Sprites are rectangular quads with implicit geometry. Use a mesh for skewed
quads, irregular textured triangles, perspective-like stage effects, or helper
geometry with explicit UVs and per-vertex color.

A mesh still participates in the retained renderer. It has a layer, z, source,
transform, blend, clip, and `ItemId`; only its geometry is explicit.

## Build Validated Geometry

```rust
let geometry = MeshGeometry::indexed_triangles(
    vec![
        MeshVertex { position: vec2(0.0, 20.0), uv: vec2(0.0, 0.0), color: Color::WHITE },
        MeshVertex { position: vec2(96.0, 0.0), uv: vec2(1.0, 0.0), color: Color::WHITE },
        MeshVertex { position: vec2(16.0, 100.0), uv: vec2(0.0, 1.0), color: Color::WHITE },
        MeshVertex { position: vec2(112.0, 80.0), uv: vec2(1.0, 1.0), color: Color::WHITE },
    ],
    vec![0, 1, 2, 2, 1, 3],
)?;

let mesh = ctx.renderer.create_mesh(
    MeshInit::new(layer, MeshSource::Image(image), geometry)
        .position(vec2(72.0, 80.0)),
)?;
```

Geometry requires at least one vertex and one complete triangle. Positions and
UVs must be finite; every index must reference an existing vertex and fit the
portable `u16` backend limit. One mesh is capped at 16,384 vertices and 65,532
indices.

## Sources, UVs, And Wrap

`MeshSource` accepts an image, atlas region, or palette variant. Image and
palette UVs use normalized texture coordinates; values outside 0..=1 can repeat
when `TextureWrap::Repeat` is selected. Atlas-region UVs must remain within
0..=1 and use clamp-to-edge so a mesh cannot sample neighboring atlas content.

Per-vertex color combines with item `color_mod` and `ColorTransform`. This is
useful for gradients while keeping one retained item.

## Mutation And Cost

`MeshMutation` can replace source, geometry, wrap, transform, color, blend,
clip, or z without changing the item ID:

```rust
ctx.renderer.update_mesh(
    self.wave,
    MeshMutation::new()
        .geometry(next_geometry)
        .rotation(self.time * 0.2),
)?;
```

Geometry is stored behind shared immutable data, but building a new geometry
still allocates and validates vectors. Avoid rebuilding static meshes each
frame. The current extraction path also allocates owned vertex/index vectors per
retained mesh, so mesh-heavy scenes should be measured rather than assumed to
behave like batched sprite quads.

Meshes keep normal draw order. A backend may batch only adjacent compatible
primitives; it never moves a mesh past another item to reduce draw calls.

**Next:** [Text and Fonts](/concepts/text-fonts/) covers the final retained draw
item. [Mesh Basics](/examples/mesh-basics/) compares image, atlas, and palette
sources.
