# Draw Order Measurements

Measurements behind [ADR 0053](../adr/0053-draw-order-per-layer.md) (each layer
keeps its own draw order), taken on 2026-11-03 on the three devices described in
[geometry-upload-measurements](./geometry-upload-measurements.md): Mali-450,
Mali-T720 and Adreno 308.

## Method

A scratch app (not committed; only the public API) ran at 60 Hz, armv7, release
build, 320x180 logical. Each scene ran 40 warm-up frames and 170 sampled frames,
and CPU is `CLOCK_THREAD_CPUTIME_ID` per frame on the render thread. Separate `main`
(`cf93750`) and branch APKs alternated: `main`, branch, `main`, branch, with two passes
each, and each figure is the median of those four.

Scenes are 2x2 sprites: a large static layer, plus one tiny layer that changes each
frame unless the row says otherwise. These are CPU costs on one sample of each device,
in synthetic scenes. Mali-T720 and Adreno 308 clocks move between passes, most visibly
at 1,000 items, so compare within a row and treat small differences as noise.

## Where the time went on `main`

Average per rebuild at 8,000 items, from temporary timers (not in the committed code):

| Stage | Mali-450 | Mali-T720 | Adreno 308 |
|---|---|---|---|
| Collect every item | 7.9 ms | 6.6 ms | 5.7 ms |
| Sort | 10.1 ms | 8.4 ms | 8.5 ms |
| Split into runs | 0.3 ms | 0.2 ms | 0.2 ms |

Those stages account for essentially all of the extra frame cost. Splitting into runs
stayed small with few runs; at 200 runs it was about 0.2 ms, similar to collecting.

## `main` against the implementation

CPU per frame (ms), `main` → branch:

| Scene | Mali-450 | Mali-T720 | Adreno 308 |
|---|---|---|---|
| 1,000 items, tiny layer: create or destroy | 4.1 → 1.8 | 6.9 → 2.4 | 4.0 → 2.0 |
| 4,000 items, tiny layer: create or destroy | 11.5 → 1.7 | 10.9 → 3.3 | 10.7 → 2.0 |
| 8,000 items, nothing changes | 1.9 → 1.4 | 4.1 → 3.5 | 2.2 → 2.0 |
| 8,000 items, tiny layer: hide or show | 2.0 → 1.5 | 4.3 → 3.6 | 2.2 → 2.0 |
| 8,000 items, tiny layer: create or destroy | 19.2 → 1.6 | 16.0 → 3.8 | 15.8 → 2.0 |
| 8,000 items, tiny layer: `z` change | 19.2 → 1.5 | 16.0 → 3.7 | 15.9 → 2.0 |
| 8,000 items, tiny layer: 100 created, then 100 destroyed | 20.3 → 2.6 | 17.0 → 4.9 | 16.6 → 2.5 |
| 8,000 items, tiny layer shares their priority: create or destroy | 92.7 → 1.6 | 67.0 → 3.8 | 67.7 → 1.7 |
| 8,000 items on the changed layer: one recolor | 76.2 → 69.4 | 53.1 → 48.9 | 54.8 → 50.6 |
| 8,000 items on the changed layer: one `z` change | 92.6 → 75.6 | 67.1 → 54.0 | 67.6 → 54.1 |
| 8,000 items on the changed layer: create or destroy | 98.1 → 78.6 | 69.2 → 55.4 | 68.4 → 53.7 |
| 200 interleaved runs, nothing changes | 5.6 → 5.7 | 10.0 → 10.0 | 4.7 → 4.9 |
| 200 interleaved runs, tiny layer: create or destroy | 19.0 → 6.1 | 14.4 → 10.3 | 13.0 → 5.1 |

- Idle scenes improved when a scene with no text stopped walking every item to prepare
  glyphs: Mali-450's 8,000-item idle frame fell from 1.8 ms on an earlier build without
  that change to 1.4 ms. Those two figures come from separate sessions, so the cause is
  inferred.
- The changed-layer rows improved when extraction started recording what a run uses
  once per run, rather than with a map lookup per item: Mali-450's recolor fell from
  79.3 ms on that earlier build to 69.4 ms, likewise across sessions.
- With a large layer changing, `z` and create or destroy now cost only 3 to 9 ms more
  than a recolor on these devices. The rest is extraction and upload, which this change
  does not address.
- Interleaved runs that nothing changed stayed within about 0.2 ms. Adreno 308's
  medians mix clock states there, as above.

## Correctness and soak

- 30 scene changes held still and compared by screenshot with `main`: pixel-identical
  on all three devices. They cover growth and removal, reordering, runs splitting and
  rejoining, a layer leaving a shared priority, an item moved away and back in one frame,
  and items created and changed or destroyed in one frame. They draw sprites and a mesh;
  text order is covered by the randomized unit test, not by these captures.
- A randomized unit test (`tests/draw_order.rs`) applies random changes across 40 seeds
  and 200 frames each, and compares every frame with a plain sort. It also checks that a
  run keeping its key and stamp keeps exactly its items, which is what hosts rely on.
- **Soak:** 10 minutes on Mali-450 with runs resizing up to 1 MB and layers created and
  destroyed: 15,134 frames, 16 GB of vertex data, no errors, total memory steady at
  about 41 to 44 MB. `main` ran the same scene for comparison, also without errors.
- **Native heap: not a leak.** Android's native heap figure rose on this change while
  `main`'s held at about 3.9 MB: 25 minutes on Mali-450 took it from 2.5 to 6.1 MB, rising
  ever more slowly and not flat at the end. What is actually live did not grow. A later run
  of the same scene (with the changes in
  [layer-rebuild-measurements](./layer-rebuild-measurements.md), 58,104 frames, 61.8 GB of
  vertex data) counted Rust's allocations next to `mallinfo` on the device. From minute 2
  to minute 25, everything in use stayed between 21.8 and 23.0 MB, Rust's share between 17.6
  and 18.8 MB, and the rest, such as the GL driver's, between 4.21 and 4.26 MB, none with a
  trend. Only where large blocks live moved: memory from `mmap` fell from 16.7 to 15.2 MB
  while the allocator's main heap, which never shrinks, grew from 6.1 to 8.1 MB. That heap
  is what the figure mostly reports. Why this change shifts blocks that way is inferred:
  each layer now holds lists whose sizes vary. Longer runs were not tried, so where the
  heap stops growing is not known. Each layer does keep its largest lists, at worst about
  160 bytes per item it ever held at once: 40-byte entries in two lists that can each
  double. The same changes with no GPU, for 60,000 frames, used 16.7 to 17.4 MB against
  16.3 to 16.4 MB on `main`.
