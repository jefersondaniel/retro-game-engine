# Layer Rebuild Measurements

What one item changing on a large layer costs, and where the time goes. Taken on
2026-11-03 on the three devices described in
[geometry-upload-measurements](./geometry-upload-measurements.md): Mali-450 (Cortex-A7),
Mali-T720 and Adreno 308 (both Cortex-A53, running 32-bit code). Tracked by issues #43
and #45.

## Method

A scratch app (not committed) ran at 60 Hz, armv7, release build, 320x180 logical, with
2x2 sprites. Each scene ran 30 warm-up frames and 90 sampled frames, twice per run.
Separate `main` and branch APKs alternated, `main`, branch, `main`, branch, and each
figure is the median of those runs. CPU is `CLOCK_THREAD_CPUTIME_ID` per frame on the
render thread, so it excludes GPU work and time asleep. Stage timers were temporary and
are in both builds. These are synthetic scenes on one sample of each device.

Function profiles come from `simpleperf` in the NDK, which needs an APK marked
`android:debuggable` and `setprop security.perf_harden 0` on the two API 27 phones:

```sh
adb push $NDK/simpleperf/bin/android/arm/simpleperf /data/local/tmp/
adb shell /data/local/tmp/simpleperf record --app <package> -e cpu-cycles -f 3000 \
  --duration 15 -o /data/local/tmp/perf.data          # add -g --call-graph dwarf for callers
```

## Where the time went

One recolor on a layer of 8,000, CPU per frame on `main` (`44714c3`):

| Stage | Mali-450 | Mali-T720 | Adreno 308 |
|---|---|---|---|
| Extracting the items | 52.3 ms | 37.9 ms | 35.6 ms |
| Batching and writing vertices | 9.3 ms | 4.5 ms | 4.0 ms |
| Copying into the frame's upload | 2.4 ms | 1.7 ms | 1.6 ms |
| Dropping the primitives | 2.3 ms | 1.2 ms | 1.0 ms |
| `glBufferData`, 2 MB | 1.3 to 2.0 ms | 1.4 ms | 3.4 ms |
| Draw calls | 0.4 ms | 0.6 ms | 2.3 ms |
| Whole frame | 70.5 ms | 48.4 ms | 50.0 ms |

**Uploading is not the problem.** Replacing a 2 MB buffer takes 2 to 7% of the frame.
On Adreno 308 the first draw afterwards pays too: the call graph shows
`rb_vbo_cache_buffer` and `ioctl_kgsl_sharedmem_write`, and `rb_vbo_alloc` asks the
kernel for memory. Source kind barely matters: atlas images, sprite regions and palette
variants were within about 1 ms of a plain image at 8,000.

On Mali-T720 and Adreno 308, the profile of the same scene puts about 31% of the thread's
cycles in `memcpy` and `memmove` and 18 to 19% in SipHash. Mali-450 has not been
profiled. A `RenderPrimitive` is 264 bytes on armv7 and each one was moved several
times, including a swap with itself in `retain_visible`. Each sprite took several map
lookups, and `sin` and `cos` of a rotation of 0 ran twice. Link-time optimization with one codegen unit changed
the frame by at most 3 ms on any device.

## Each change's effect

Prototypes, each including those above it. One recolor at 8,000, whole frame:

| Change | Mali-450 | Mali-T720 | Adreno 308 |
|---|---|---|---|
| `main` | 69.7 ms | 48.4 ms | 50.4 ms |
| A cheap hash for ids, no self-swap | 50.7 ms | 37.0 ms | 37.4 ms |
| Transform only when needed, fewer lookups | 46.8 ms | 34.1 ms | 34.8 ms |
| Primitives sharing their texture through an `Arc` | 34.6 ms | 28.0 ms | 28.7 ms |
| Sprites in an array, in creation order | 33.1 ms | 23.2 ms | 25.3 ms |

- The array result points to cache misses: instructions per cycle were 0.47 on Adreno 308
  before it, and on the two phones, alternating builds, it removed 4 to 5 ms of extraction
  with no change to what the code computes.
- The last row also has two changes that do not affect this scene (below), and comes from
  a later session than the rows above it.
- Writing a quad's 64 floats in one call instead of 16 at a time gained nothing.
- The `Arc` prototype allocates on every extraction, which breaks the rule that warmed
  extraction allocates nothing, so it is not in the engine. A table of a run's textures
  that primitives index into should give the same gain without allocating. Not built yet.

## `main` against the implementation

The implementation has the hash, the self-swap, the on-demand transform, fewer lookups,
and items in arrays with draw order entries holding their slot (`renderer/item_store.rs`),
plus glyph preparation below. CPU per frame (ms), `main` → branch:

| Scene | Mali-450 | Mali-T720 | Adreno 308 |
|---|---|---|---|
| 8,000 items, nothing changes | 1.68 → 1.78 | 3.54 → 3.50 | 1.62 → 1.62 |
| 8,000 items: one recolor | 71.0 → 45.0 | 48.4 → 29.8 | 50.0 → 31.7 |
| 8,000 items: one `z` change | 76.5 → 46.8 | 53.4 → 31.1 | 54.1 → 32.8 |
| 8,000 items: create or destroy | 80.4 → 52.2 | 54.7 → 33.0 | 53.1 → 33.2 |
| 8,000 items: every item moves | 82.0 → 50.1 | 57.9 → 35.2 | 58.6 → 36.4 |
| 8,000 sprite regions: one recolor | 70.6 → 45.1 | 48.9 → 30.5 | 50.6 → 32.3 |
| 8,000 palette variants: one recolor | 69.7 → 43.9 | 48.1 → 29.5 | 49.9 → 31.5 |
| 1,000 items: one recolor | 10.9 → 7.4 | 9.7 → 9.3 | 10.0 → 6.9 |
| 200 sprites, nothing changes | 1.61 → 1.54 | 2.83 → 2.88 | 2.16 → 2.13 |
| 200 sprites, 100 texts, nothing changes | 3.13 → 1.71 | 5.32 → 3.10 | 3.25 → 2.06 |
| 200 sprites, 500 texts, nothing changes | 9.00 → 1.56 | 9.85 → 3.16 | 8.26 → 2.16 |

The idle rows moved by 0.1 ms or less. Mali-T720 clocks move between runs at 1,000 items,
as in earlier notes, so its 1,000-item row says little.

## Correctness

- 45 scene changes held still and compared by screenshot with `main`: pixel-identical on
  all three devices. They extend the set in
  [draw-order-measurements](./draw-order-measurements.md) with new text and letters, text
  changed while its layer is hidden, a clip hiding text, slots reused by new text and
  sprites, rotated sprites and rotation set back to 0, a clip in an item's own space,
  sprite regions and palette variants, and text between another layer's items.
- Unit tests cover what must still prepare glyphs, text finishing over the glyph budget
  and after a late font load, a reused slot not answering for its old item, and tiles
  keeping their order when one is culled. The randomized draw order test
  (`tests/draw_order.rs`) passes. Each of these changes was deliberately broken in turn,
  and a test failed each time.

## Glyph preparation

Every frame used to look up each letter of every visible text, even on layers reused as
they were: 12 to 16 µs per 20-letter text, 6 to 8 ms for 500 of them. A layer now
prepares its glyphs only when its contents, its baked transform, the output or the raster
scale changed, or when the last attempt was incomplete because a font was loading or
the frame's glyph budget ran out.

## Splitting a large layer

Still over a frame's budget at 8,000 on one layer, so the next step is pieces. These
scenes split 8,000 sprites across N layers on `main`, with no engine change, one layer
standing in for one piece. CPU per frame (ms):

| Scene | Mali-450 | Mali-T720 | Adreno 308 |
|---|---|---|---|
| 1 piece: nothing changes | 1.6 | 3.5 | 1.6 |
| 32 pieces: nothing changes | 2.1 | 5.0 | 2.5 |
| 64 pieces: nothing changes | 2.8 | 6.7 | 3.0 |
| 128 pieces: nothing changes | 4.4 | 9.5 | 4.0 |
| 1 piece: one recolor | 70 | 48 | 50 |
| 32 pieces: one recolor | 4.8 | 8.6 | 4.4 |
| 64 pieces: one recolor | 4.2 | 8.6 | 4.0 |
| 1 piece: 8 scattered recolors | 69.9 | 48.2 | 50.0 |
| 32 pieces: 8 scattered recolors | 16.4 | 13.2 | 13.1 |
| 32 pieces: 32 scattered recolors | 56.8 | 43.7 | 43.9 |
| 32 pieces: every item moves | 69.1 | 53.4 | 52.7 |
| 1 piece: every item moves | 82.0 | 57.9 | 58.6 |

Splitting beats one piece in every changing scene, even when every piece changes. Godot
does this for tilemaps: `TileMapLayer` groups cells into quadrants of 16 x 16 by default,
each its own canvas item, and redraws dirty ones (`rendering_quadrant_size`,
`modules/tilemap/tile_map_layer.cpp`, b251066). An engine version would key pieces by draw
order, not position, so that inserting an item shifts nothing else, and needs per-piece
stamps, which an ADR must cover: ADR 0053 has a layer's runs share theirs.

## An index buffer shared by runs of quads

A prototype binding one 4,096-quad index buffer once per frame, as LÖVE does
(`Graphics::createQuadIndexBuffer`, ef388d4), changed idle frames by about 0.1 ms or less,
up to 0.5 ms on Mali-T720 at 64 and 128 runs. In a single run each, frames that change a
layer's index count fell by about 6 ms on Mali-450, where such a frame spends 5.3 ms more
in draw calls, and by 2 ms on Mali-T720. It would halve the number of GL buffers, which
matters more once layers split into pieces.

## A geometry upload budget

Not worth building on this evidence. Upload is at most 7% of these frames, so a budget
on it could save at most about 3 ms of 50, and delaying geometry would draw stale frames.
