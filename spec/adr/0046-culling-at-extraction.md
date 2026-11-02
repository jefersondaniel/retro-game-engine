# 0046. Items that cannot show are culled at extraction

- Status: Accepted
- Date: 2026-11-01

## Context

Extraction emitted every retained item, including items far outside the
screen: their quads were batched, uploaded and submitted, and an off-screen
item with another texture could split the batch of its visible neighbours.
Games that scroll large worlds had to hide or destroy off-screen items
themselves (issue #25 item 4). Only items whose clip left nothing of the
screen were skipped, silently.

Hosts reuse a layer's extracted runs while the layer moves, applying its
transform on the GPU ([ADR 0044](0044-cached-layer-runs.md)), so culling
against the exact screen would make every scrolling layer extract again
every frame.

Precedent: Godot (95c0fa5) culls each canvas item's rect against the
canvas clip rect every frame in `RendererCanvasCull::_cull_canvas_item`
(`servers/rendering/renderer_canvas_cull.cpp`), with the camera applied in
the shader. Bevy (ae61521) tests each entity's `Aabb` against the view
frustum in `check_visibility` and keeps that computed visibility apart from
the user's `Visibility`; `NoFrustumCulling` opts out. Both rebuild their draw
lists every frame, so neither has to keep cached geometry valid.

## Decision

- **What is culled.** Extraction emits an item's primitives, then drops
  those whose bounds cannot show (`extract/cull.rs`): a sprite's four
  corners, each tile of a tiled sprite, each glyph of a text, and a mesh's
  vertex bounds under its transform. Bounds are the axis-aligned box of the
  transformed corners, so rotated and skewed items are never dropped while
  any part shows, and NaN bounds are kept. Nothing the engine draws reaches
  outside its geometry, so culling changes no pixels.
- **Against what.** Runs that bake their layer transform cull against each
  item's clip, else the viewport; they are extracted again whenever their
  layer moves, so this is exact. Runs extracted in layer space cull against
  the viewport mapped into the layer, grown by half a viewport on every
  side. A layer that culled something is extracted again once its view
  leaves that area; a layer that culled nothing never is. A layer transform
  with no inverse culls nothing.
- **Counting.** An item is culled when it emitted primitives and none were
  kept, or when its clips leave nothing of the screen.
  `RenderStats::culled_items` reports them for the frame, for reused runs
  too. Hidden items, items still loading, and dropped tiles or glyphs of
  partly visible items are not counted; items within a layer-space run's
  margin are drawn and not counted.
- **Loading.** An off-screen item still waiting for its file keeps
  `has_pending_work` true ([ADR 0033](0033-texture-prewarm.md)): loading is
  checked before anything is emitted.
- Prewarm primitives are appended after extraction and never culled. There
  is no opt-out: add one with features that draw outside geometry (custom
  shaders, vertex displacement, effects that grow an item).

## Consequences

- Off-screen items cost their extraction when a run is rebuilt, and no
  batching, upload, draw or texture upload. A long scrolling layer extracts
  again about once per half screen scrolled.
- A texture used only by culled items is not drawn, so it is not uploaded
  until it comes into view, and it can be evicted under the resident budget
  while out of view. Content that must appear on the frame it scrolls in is
  prewarmed.
- Items are still tested one by one: a layer with very many items extracts
  them all when it is rebuilt. Spatial partitioning, culling text glyphs
  before rasterizing them, and per-frame index lists over cached vertices
  stay in the backlog.
