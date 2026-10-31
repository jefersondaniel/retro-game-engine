+++
title = "Batching And Performance"
weight = 10
+++

## From Retained Items To Draws

Game code creates sprites, meshes, and text once. Before presenting a frame, the
framework extracts those retained items in visible order into backend-neutral
primitives:

```text
retained resources/items
        -> ordered quads and meshes
        -> contiguous compatible batches
        -> texture/buffer actions and draw calls
```

Sprites and text glyphs become quads. A retained mesh remains an explicit mesh
primitive. CPU mirrors let the framework re-extract after graphics reset without
asking game code to rebuild ordinary resources.

## Contiguous Batching Preserves Correctness

The renderer first respects `(layer priority, item z, insertion order)`. It then
combines only adjacent primitives whose backend state is compatible. Texture,
filter, primitive pipeline, blend, clip/scissor, wrap, projection/target, and
uniform-affecting state can split a batch.

```text
image A / alpha
image A / alpha   -> one batch
image B / alpha   -> second batch
image A / alpha   -> third batch, not moved across image B
```

Reordering the last item beside the first two could change transparency and is
therefore not a legal optimization. Source rectangle, quad position, item ID,
and glyph character are vertex data rather than automatic batch breaks.

The current GL-family default caps a quad batch at 4,096 quads so indices remain
portable and bounded. Capability validation can reduce that limit for a host.

## Game-Side Practices That Matter

- Submit loads during setup/state transitions instead of parsing in `frame`.
- Create layers/items once and mutate retained state.
- Reuse image/atlas/font resources so adjacent content can share state.
- Group naturally adjacent items by layer/z when their visual ordering permits
  it; never distort gameplay order solely to chase one draw call.
- Avoid rebuilding `MeshGeometry`, palette variants, or bitmap font pages every
  frame.
- Avoid changing text strings when the displayed value did not change.

Texture installation and backend upload are separate. A resource can be ready
in the framework but upload lazily when first drawn or after reset.

Indexed images upload once as one byte per pixel, and a palette variant adds
only a shared 1 KiB palette row, so many palettes over many frames cost little
memory. Indexed images up to 512 pixels a side share 2048 x 2048 index atlas
pages, so consecutive draws from those pages share a batch whatever their
palettes; larger indexed images and RGBA images switch textures. Retained meshes also keep geometry that
must be extracted and uploaded; prefer a few reusable meshes over rebuilding
deformed geometry every frame when a transform or UV mutation is sufficient.

## Measure With RenderStats

Compare a representative frame's extracted primitive count with batches and draw
calls. Many quads with few batches is expected for a compatible sprite/text
run. A high batch count can be correct when textures, clips, blend modes, or
ordering alternate.

Texture uploads, buffer uploads, and uploaded vertex bytes expose work applied
by the previous render attempt. They are coarse observations, not GPU timing,
budget controls, or stable performance guarantees.

Hosts limit texture uploads to a per-frame byte budget (8 MiB by default; the
first upload of a frame is always allowed). When a frame needs more, the
remaining textures upload on later frames and the sprites, meshes, and text
that use them are skipped until then. `deferred_texture_uploads` is non-zero
while that is happening.

A loading screen that must show content on the exact frame it is first used
prewarms it and waits for `Renderer::has_pending_work` to turn false. That
also covers images still loading and requests not rendered yet:

```rust
for source in &round_sprites {
    ctx.renderer.prewarm(source); // every frame of the loading screen
}
if !ctx.renderer.has_pending_work() {
    // every prewarmed and retained image is on the GPU
}
```

## Texture Size And Memory

Two queries help a game that builds or splits its own images, such as a
sprite packer:

- `ctx.renderer.max_texture_size()` is the largest image side, in pixels, the
  device's GPU accepts; older phones accept less than desktops.
  Larger images still draw; the engine cuts them into tiles. Packing your own
  atlases no larger than this avoids the tiling.
- `ctx.render_stats.resident_texture_bytes` is how much GPU memory textures
  use after the last frame. Hosts keep it under a budget (64 MiB by default)
  by dropping the textures drawn least recently, which upload again when next
  drawn.

```rust
let atlas_side = ctx.renderer.max_texture_size().min(4096);
engine::log::debug!(
    "textures: {} KiB on the GPU",
    ctx.render_stats.resident_texture_bytes / 1024
);
```

Watching the resident bytes while a scene plays shows whether its textures
fit the budget. When they don't, textures keep being dropped and uploaded
again, which shows up as `texture_uploads` every frame.

## Current Limits

The current dynamic path uploads the planned frame geometry span rather than a
fully compacted drawable-only span. Retained mesh extraction still allocates
owned vertex/index vectors per mesh. Geometry upload budgets, ring/fence
policies, and non-contiguous state reordering remain backlog work.

Large content transitions should measure installation separately from steady
state. Record first-use texture uploads, glyph page creation, palette conversion,
and reset rebuilds so a fast warmed scene does not hide a disruptive loading
spike.

Profile the visible runtime before designing around these limits. Start with
[Mesh Basics](/examples/mesh-basics/) and [Text HUD](/examples/text-hud/) while
watching the previous-frame `RenderStats` values.
