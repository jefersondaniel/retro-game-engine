# 0053. Each layer keeps its own draw order

- Status: Accepted
- Date: 2026-11-03
- Supersedes: the shared-priority stamp rule of
  [0044](0044-cached-layer-runs.md). The order itself,
  `(layer.priority, item.z, insertion_order)` from
  [0009](0009-retained-mode-renderer.md), is unchanged

## Context

Creating or destroying one item, or changing its `z`, made the next frame collect
and sort every item in the scene (issue #40). At 8,000 items that cost 16 to 19 ms
of CPU on our low-end devices, nearly all of it collecting and sorting
([measurements](../references/draw-order-measurements.md)). Layers sharing a
priority paid far more: every order rebuild restamped their runs, so one bullet at
the default priority re-extracted and re-uploaded the level beside it, 67 to 93 ms.

Godot also keeps a list per parent and re-sorts only a dirty one
(`children_order_dirty`, `renderer_canvas_cull.cpp`, b251066). Those lists hold
sibling order, and `z_index` goes through separate buckets filled while walking the
tree each frame. Our layers are flat, and unchanged runs are not walked at all, so
`z` stays in the sort key. Bevy sorts its whole phase each frame (`sort_phase_system`,
ae61521), the cost we are removing. LÖVE has no retained order to keep.

## Decision

- **Each layer owns its order.** `LayerOrder` holds the layer's items sorted by
  `(z, insertion_order)`. There is no global item list. A layer's priority never
  changes, so only per-layer order and the list of runs can go out of date.
- **Changes wait for the frame.** Creating an item adds it to a short list; destroying
  one or changing its `z` marks the layer stale. The next frame settles each changed
  layer in one pass, however many changes it collected, without scratch allocation.
- **A run is a span of its layer's list.** Layers sharing a priority are merged, with
  a binary search for where each run ends.
- **The order stamp is the run boundaries.** A layer's order revision moves only when
  one of its run boundaries does. Contents and boundaries together fix which items a
  run holds, so hosts may keep reusing it. A layer's runs still share one stamp, which
  extraction relies on to reset what the layer reports.

## Consequences

- A small change beside a large scene now costs about what hiding an item does: at
  8,000 items, 19.2, 16.0 and 15.8 ms became 1.6, 3.8 and 2.0 ms on Mali-450, Mali-T720
  and Adreno 308. Bullets sharing the level's priority went from 92.7, 67.0 and 67.7 ms
  to 1.6, 3.8 and 1.7 ms, unless they land between the level's items.
- Creating and destroying an item now costs about the same as hiding one on a small
  layer, so docs no longer steer games to pools for speed.
- One item changing on a very large layer is still expensive, 49 to 79 ms at 8,000
  items, because that layer is extracted and uploaded again. Settling and a `z` change
  add only 3 to 9 ms of that, but a game with most of its items on one layer still pays it (backlog:
  Geometry Upload Budgeting).
- A frame where every item on a large layer changes `z` still sorts that layer, as
  before. The sort does not take advantage of nearly sorted input.
- Merging costs `runs * (layers + log items)` for layers sharing a priority, on frames
  where anything changed. A linear scan over layers is enough for the few that
  normally share one; a heap would suit many.
- Each layer keeps the capacity of its largest lists, at worst about 160 bytes per item
  it ever held at once, so that changes do not allocate. With no GPU that was at most about
  1 MB beyond `main`. On Mali-450 Android's native heap figure reached about 2.2 MB beyond
  `main` after 25 minutes of heavy churn, though live allocations stayed flat
  ([measurements](../references/draw-order-measurements.md)). This corrects figures first
  written here as 80 bytes and about 1 MB. The order is only valid after settling, so everything reading it goes
  through `rebuild_draw_order_if_dirty`.
