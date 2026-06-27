+++
title = "Meshes"
+++

Meshes cover textured triangles, skewed content, and geometry that sprites
cannot express. A mesh uses `MeshGeometry::indexed_triangles`, `MeshVertex`
values, and a `MeshSource` image, atlas region, or palette variant.

Meshes are retained items like sprites and text. Update geometry or item state
through `MeshMutation`; destroy them with `Renderer::destroy_item`.

Use meshes for skew, perspective-like shapes, custom quads, and helper-level
stage effects. The renderer still preserves draw order; batching is an internal
optimization over the retained primitive stream.

`mesh-basics` draws textured meshes from image, atlas-region, and palette
variant sources.
