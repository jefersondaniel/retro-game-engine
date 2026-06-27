+++
title = "Batching And Performance"
+++

The renderer is retained-mode. Game code mutates retained items; host renderers
extract ordered primitives and may batch adjacent compatible draws without
reordering item semantics.

Draw order is part of correctness, so batching does not sort non-contiguous
items by texture or state. Layer priority, item z, and insertion order remain
the visible ordering model.

Avoid per-frame asset parsing, image conversion, mesh allocation, or repeated
resource creation in game logic. Submit loads early, keep retained IDs in game
state, and use typed mutations for changes.

Render stats are observations: useful for diagnostics and smoke tests, not
runtime knobs. Upload budgets, advanced residency policies, and drawable-only
geometry compaction are tracked separately in the backlog.
