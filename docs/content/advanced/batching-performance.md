+++
title = "Performance"
weight = 50
+++

## When To Care

A typical 2D game, with a few hundred sprites and some text, runs well
without any of this. Read on when:

- the game slows down with many sprites, such as thousands of bullets or
  particles;
- it targets slow phones or handheld devices;
- a new level or screen stutters when it first appears.

Measure before changing anything: the [numbers below](#measure-with-render-stats)
show where the time goes.

## How Drawing Works

The graphics chip (GPU) draws from its own copies of your images, called
**textures**. Each frame, the engine turns your sprites, text, and meshes
into **draw calls**, requests to the GPU to draw a group of shapes. Draw
calls are the main cost: each takes time no matter how few sprites it
draws, so 1,000 sprites in 1 draw call are far cheaper than 1,000 sprites in
1,000.

The engine groups sprites into one draw call, a **batch**, when they are
drawn one after another and share the same texture and settings. It never
reorders your sprites to group them, because that would change what covers
what. So the way to fewer draw calls is to make neighbors in drawing order
look alike to the GPU.

## What Splits A Batch, And What To Do

| Splits a batch | What to do |
|---|---|
| Sprites from different image files, interleaved | Pack pictures that are drawn together into one spritesheet |
| Alternating blend modes (normal, add, normal, add) | Put glows and other additive sprites on their own layer or `z`, so they draw together |
| Different clips | Group clipped items, or clip a whole layer once |
| Text between sprites | Put text on its own layer (a HUD layer above the world) |
| A mesh between sprites | Meshes and sprites never share a batch; keep meshes next to each other in drawing order |

These do **not** split a batch: different positions, sizes, rotations, flips,
colors, or different pictures of the same spritesheet. A whole level drawn
from one tileset is one batch.

Indexed (palette) sprites up to 512 pixels on a side share large shared
textures, so they batch together whatever their palettes; bigger ones, and
full-color images, each use their own texture.

## Measure With Render Stats

`ctx.render_stats` describes the last frame that was drawn:

| Field | Meaning |
|---|---|
| `draw_calls` | Draw calls sent to the GPU: the main number to watch |
| `batches` | Groups the engine formed; close to `draw_calls` |
| `primitive_counts.quads`, `.meshes`, `.total` | How many sprites and text letters (quads) and meshes were drawn |
| `texture_uploads` | Images copied to the GPU in that frame |
| `deferred_texture_uploads` | Images that did not fit this frame's upload allowance and wait for a later frame |
| `resident_texture_bytes` | GPU memory used by textures |
| `buffer_uploads`, `uploaded_vertex_bytes` | Shape data sent to the GPU |

Log them while playing to see a scene's cost:

```rust
if ctx.input.keyboard().key(KeyboardKey::F3).pressed() {
    let stats = ctx.render_stats;
    engine::log::info!(
        "{} draw calls for {} quads, {} uploads",
        stats.draw_calls, stats.primitive_counts.quads, stats.texture_uploads
    );
}
```

Many quads with few draw calls is a well-batched scene. A draw call count
close to the quad count means neighbors keep switching texture or settings;
the table above shows what to group.

## First Appearance Stutters

An image is copied to the GPU the first time it is drawn. To keep frames
smooth, the engine copies at most about 8 MiB per frame; a level that shows
many new images at once has some of them appear a frame or two late. For
content that must be visible the moment it appears, use a loading screen that
**prewarms** it: [Loading screens](/concepts/assets-loading/#loading-screens)
shows how.

## Texture Size And Memory

Two queries help a game that builds or splits its own images, such as a
sprite packer:

- `ctx.renderer.max_texture_size()` is the largest image side, in pixels, the
  device's GPU accepts; older phones accept less than desktops.
  Larger images still draw as sprites, cut into tiles, but not on meshes
  ([Large pictures on a mesh](/concepts/meshes/#large-pictures-on-a-mesh)).
  Packing your own atlases no larger than this avoids the tiling.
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

## Work Your Game Controls

- Load files when a screen starts, not in the middle of play.
- Create sprites once and change them; do not destroy and recreate them each
  frame.
- Change text only when the shown value changes: changing text lays out its
  letters again.
- Avoid rebuilding large meshes, palette variants, or bitmap fonts every
  frame; change positions and transforms instead.
- Move heavy calculations to a [background worker](/concepts/background-work/).

The [Mesh Basics](/examples/mesh-basics/) and [Text HUD](/examples/text-hud/)
examples are good places to watch the numbers change.
