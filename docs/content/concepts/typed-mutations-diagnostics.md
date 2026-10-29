+++
title = "Typed Mutations And Diagnostics"
weight = 100
+++

## Mutations Are Patches

Retained items change through type-specific builders:

```rust
ctx.renderer.update_sprite(
    self.player,
    SpriteMutation::new()
        .position(self.position)
        .flip_h(self.facing_left),
)?;
```

Only fields present in the mutation change. The call above preserves source,
scale, rotation, origin, color, blend, clip, and z. This patch behavior makes a
frame update concise and prevents accidental reset to constructor defaults.

There is no generic `update_item`. Passing a mesh/text ID to `update_sprite`
returns `StaleHandle`, keeping item-kind intent and mistakes visible.

## Capabilities By Item Type

| State | Sprite | Mesh | Text |
|---|---|---|---|
| Source | `SpriteSource` | `MeshSource` | `Font` |
| Content | Source region/image | Geometry and wrap | String, size, options |
| Position / z | Yes | Yes | Yes |
| Scale / rotation / origin | Yes | Yes | Via layer/helper positioning rather than text-local scale |
| Flip | Direct `flip_h` / `flip_v` | Express through scale/geometry | No |
| Color / blend / clip | Yes | Yes | Yes |
| Color transform | Yes | Yes | Yes |

Sprite and mesh builders expose `clear_clip` and `clear_color_transform`; text
has the same explicit clear operations. A plain empty mutation is a no-op.

Changing z marks render ordering dirty. Changing text, font, font size, or text
options invalidates text layout. Other mutations update retained draw state
without replacing the item ID.

## Destroying Items

`Renderer::destroy_item(id)` accepts a sprite, mesh, or text ID and is
idempotent. Later typed mutations on that ID return a stale-item error. Destroy
the layer instead when the whole screen/scene should go away together.

## Reading RenderStats

`ctx.render_stats` reports the most recently completed host render attempt:

| Field | Observation |
|---|---|
| `primitive_counts.quads` | Extracted sprite/text quads |
| `primitive_counts.meshes` | Extracted mesh primitives |
| `primitive_counts.total` | All extracted primitive kinds |
| `batches` | Compatible contiguous batches planned by the host |
| `draw_calls` | Backend draws submitted |
| `texture_uploads` | Texture upload actions applied |
| `deferred_texture_uploads` | Textures held for a later frame by the upload budget; their draws were skipped |
| `buffer_uploads` | Dynamic-buffer upload actions applied |
| `uploaded_vertex_bytes` | Vertex bytes uploaded |
| `path` | Coarse renderer path, currently normally `DynamicVertex` |

The values are from the previous render because this frame has not yet been
extracted. A minimized/zero-sized/unavailable output may report zeros. Treat
stats as diagnostics, not a stable performance contract or gameplay input.

**Next:** [Viewport and Projection](/concepts/viewport-projection/) explains how
retained logical content reaches physical output. See
[Blend and Clip](/examples/blend-clip/) for mutations that change draw state.
