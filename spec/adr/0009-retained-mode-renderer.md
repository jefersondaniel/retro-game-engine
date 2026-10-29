# 0009. Retained-mode renderer with typed items

- Status: Accepted
- Date: 2026-10-29
- Origin: guide §3, [0002](../archive/plans/0002-bouncing-sprite.md), [0008](../archive/plans/0008-renderer-quad-batching.md), [0008.04](../archive/plans/0008.04-render-batching-statistics.md), [0014](../archive/plans/0014-blend-modes-and-clipping.md), [0020](../archive/plans/0020-per-item-color-transform.md), [0027.07](../archive/plans/0027.07-render-diagnostics-docs.md)

## Context

Retro 2D scenes are mostly stable: sprites move, while layers and textures
rarely change. Context loss (WebGL, libretro resets) must not make games
recreate everything.

## Decision

- The renderer is retained-mode. Items (`Sprite`, `Mesh`, `Text`) live in
  `Layer`s and are changed with typed calls (`update_sprite`, `update_mesh`,
  `update_text`). There is no generic `update_item`.
- Draw order is `(layer.priority, item.z: i32, insertion_order)`. Batching
  merges only contiguous compatible runs and never reorders.
- Sprites use one `SpriteSource` (`Image`, `AtlasRegion`, or
  `PaletteVariant`). Meshes are always textured.
- `BlendMode`, clipping (`ItemClip` / `LayerClip`, resolved to conservative
  screen-space scissor rectangles), and `ColorTransform` apply to sprites,
  meshes, and text alike.
- After a graphics reset, GPU objects are rebuilt automatically from CPU
  mirrors. `Game::on_graphics_reset` exists only for extra game-side work.
- Read-only `RenderStats` for the last completed render are exposed on
  `FrameContext`. Batching is not controllable from game code.

## Consequences

- Per-frame cost scales with changes, not scene size. This depends on the
  extraction caches in `engine-core`.
- Rotated clips are approximate (axis-aligned bounding box), not exact.
- Materials, custom shaders, and render targets are out of scope (backlog
  "Advanced 2D Renderer Features").
