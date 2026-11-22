# 0087. A frame visits the layers that changed, not every layer

- Status: Accepted
- Date: 2026-11-22

## Context

ADR 0044 made unchanged layers reuse their geometry, but every frame still
visited every run: `begin_render_frame` looked each layer up, checked its
glyphs and culling area and wrote a `RenderRun` for each, and
`LayerRunCache` compared each run's stamp, checked each kept batch's textures
against residency and rewrote its uniforms. A game in a browser on a 32-bit
ARM TV stick showed about 80 runs a frame, of which 3 were rebuilt and about
14 batches drawn: most runs belonged to hidden, empty or off-screen layers.
Measured natively on that stick's Cortex-A7, each such run cost about 0.8 µs
a frame (`tools/frame-planning-bench`, `many-layers-x4`).

Godot keeps a queue of the canvas items that changed and updates only those
each frame (`_item_queue_update` and `update_dirty_items`,
`servers/rendering/renderer_canvas_cull.cpp`, 67421f3).

## Decision

- **Layers are marked when they change.** Whatever a run's stamp, transform
  or color, or a layer's glyph stamp, is made from changes through a call
  that also marks the layer, once, in engine-core's lists of changed layers.
  Glyph preparation and the culling-area check look at marked layers only.
  What every run depends on (the draw order, the output, a graphics reset,
  the glyph cache key, the viewport) makes them look at every layer.
- **The run list is the host's and is updated in place.**
  `engine_core::host::begin_render_frame` fills a `RunList` the host keeps
  from frame to frame. If this renderer filled that list last and nothing
  every run depends on moved, only the marked layers' runs are written, and
  `RunList::changed_since(serial)` names them in order; every other run has
  the key, stamp, transform and color of the fill `serial`. Otherwise the
  whole list is written and `changed_since` returns `None`.
- **Hosts may skip what did not change.** `LayerRunCache` built from the
  previous fill looks only at the named runs and at the runs it wrote last
  frame, and at every run when `TextureResidency::epoch` moved since it last
  found their textures resident. It reuses and rebuilds exactly the runs it
  did when it compared every run, in the same order, with the same output.
- **Statistics keep their meaning.** A run of a hidden layer, or of one whose
  items draw nothing, is still a run: `layers_reused` and `layers_rebuilt`
  count it as before.

## Consequences

- A steady frame costs what its changed layers cost: layers that are hidden,
  empty, off-screen or unchanged cost nothing per frame. A frame after a
  draw order change, a resize or a graphics reset costs what every frame did
  before.
- A change that forgets to mark its layer would leave a run stale. Every
  change goes through `LayerChanges`, whose methods mark; engine-core's tests
  compare every list updated in place with a whole one, and engine-gl's
  compare frames planned from kept lists with frames planned from new ones.
- Hosts that create a new `RunList` every frame still work, at the old cost.
