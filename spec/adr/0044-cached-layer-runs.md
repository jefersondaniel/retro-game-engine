# 0044. Unchanged layers are reused, and layer transforms move on the GPU

- Status: Superseded by [0052](0052-a-gpu-buffer-per-layer-run.md) (the shared buffers and tail upload of the host cache) and [0053](0053-draw-order-per-layer.md) (restamping shared-priority runs on every order rebuild); everything else stands
- Date: 2026-11-01
- Amended by: [0101](0101-libretro-frames-smaller-than-the-game-are-supersampled.md) (text with `TextSnap::WhenMinified` snaps, and so bakes its layer's transform, only while the scene is smaller than the logical viewport)

## Context

ADR 0009 promised that "per-frame cost scales with changes, not scene size",
but every frame extracted every retained item, baked its layer transform into
its vertices, batched it, and uploaded the whole frame's geometry. A game
that changed nothing still paid about 10 to 13 µs and 20 to 55 KB of vertex
upload per frame on its scenes, and moving a camera re-processed every item on
the moved layer, exactly like moving each item (issue #25 items 9 and 10).

Other engines apply the camera or layer transform on the GPU: Godot (95c0fa5)
passes the canvas transform in its per-render state buffer
(`servers/rendering/renderer_rd/renderer_canvas_render_rd.cpp`,
`canvas_render_items`), Bevy (ae61521) uses a view uniform for 2D cameras
(`crates/bevy_sprite_render/src/render/mod.rs`), and LÖVE (ef388d4) applies
the transform stack at draw time. LÖVE's `SpriteBatch` also keeps its
vertices in a GPU buffer and uploads only the range that changed
(`src/modules/graphics/SpriteBatch.cpp`, `flush`).

## Decision

- **Runs.** The draw order is split into runs: consecutive entries on one
  layer. A layer with its own priority is one run; layers sharing a priority
  interleave by `z` and form several. Draw order (ADR 0009) is unchanged.
- **Stamps.** engine-core gives each run a key and a stamp
  (`engine_core::host::begin_render_frame`). The stamp changes when the run's
  output would: an item on the layer created, destroyed, or set to a
  *different* value (mutations that resend current values change nothing); a
  layer clip; the draw order, for layers that share a priority; a change to
  a resource the layer's last extraction drew from that moves what it
  extracted (below); the output size or scale, or a graphics reset that
  changes texture limits; and every frame while the run is incomplete (an
  item waiting for its file or glyphs). engine-core keeps no geometry or
  texture snapshots for this.
- **Resource dependencies.** Each extraction records the textures and
  palette rows the layer's primitives use, and a resource change restamps
  only the layers that used it, as Godot's canvas items do
  (`RendererCanvasCull::_dependency_changed` and `DependencyTracker` in
  `servers/rendering/renderer_canvas_cull.cpp`, commit 95c0fa5). Textures
  that change in place only gain texels: atlas pages append images and never
  reuse holes, palette rows are refcounted, glyph pages append letters. So
  most changes restamp nothing: an image added without growing its page, a
  palette variant created, a letter rasterized, a file finished loading
  (layers waiting for it are already incomplete). What does restamp: an
  atlas page growing taller (its UVs move), a palette variant updated (its
  old row may be reused), glyph pages dropped (a font unloaded or the raster
  scale changed), and freeing an image, variant or font, which removes the
  items showing it and so changes their layers.
- **Layer space.** A run is extracted in layer space and its layer transform
  is applied in the vertex shader (`u_layer_x`, `u_layer_y`,
  `engine_gl::LayerTransform`, `StateCommand::LayerTransform`), so moving a
  layer changes only that uniform. Runs whose output depends on final
  positions bake the transform instead and are rebuilt when the layer moves:
  a `LayerClip::Layer` clip, an `ItemClip::Local` clip, or text that snaps to
  pixels (any `TextSnap` but `Never`).
- **Host cache.** `engine_gl::LayerRunCache` keeps the frame's vertices,
  indices and batches across frames. A run whose key and stamp match, and
  whose textures are resident at the same size and at the revision it was
  extracted at or a newer one (`TextureRevision::covers`; textures only
  gain texels), keeps its geometry. From
  the first changed run, the rest of the frame is rebuilt by copying
  unchanged runs and extracting the others; only that tail is uploaded
  (`BufferAction::UploadSubData` now carries an offset), and nothing on a
  frame where no run changed. Batches never span runs. Between frames,
  cached batches drop their CPU pixel snapshots, so atlas and palette writes
  do not copy pages. A frame the host did not fully upload, a context loss,
  or a reset makes the next frame upload everything.
- **Stats.** `RenderStats` gains `layers_reused` and `layers_rebuilt`;
  `primitive_counts` counts what was drawn; `uploaded_vertex_bytes` counts
  only uploaded geometry. The unused `RenderPath` is removed.
- `engine_core::host::extract_render_primitives_into` stays as the simple
  path that bakes every transform, for tools and custom hosts.

## Consequences

- A frame where nothing changed, or only layer transforms changed, extracts
  and uploads no geometry. One changed item rebuilds its layer, and uploads
  from that layer to the end of the frame.
- Neighboring layers no longer share a batch, which can add a draw call at a
  layer boundary. Docs tell games to give each layer its own priority, keep
  moving and animated items on their own layers, and move layers rather than
  their items.
- Positions are transformed by the GPU as `layer(local(p))` instead of
  `(layer * local)(p)` on the CPU, which can differ by a rounding step at a
  pixel-center tie for fractional transforms.
- Text glyphs are still prepared for every text each frame; skipping
  unchanged texts is deferred (backlog: Geometry Upload Budgeting).
- Culling (issue #25 item 4) must respect cached runs: it can only drop items
  when a run is extracted.
