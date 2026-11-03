# 0052. Each layer run keeps its geometry in GPU buffers of its own

- Status: Accepted
- Date: 2026-11-03
- Supersedes: the shared buffers and tail upload of the host cache in
  [0044](0044-cached-layer-runs.md)

## Context

ADR 0044 kept one vertex and one index buffer for the whole frame. A changed
run moved everything after it, and hosts uploaded from that run to the end of
the frame with `glBufferSubData`, so a small change cost as much as what was
drawn above it (issue #28). Uploading only the changed run looked like the fix.

Measured on Mali-450, Mali-T720 and Adreno 308, it is not
([measurements](../references/geometry-upload-measurements.md)). What a partial
update costs does not follow the bytes sent:

- On Mali-450, updating 256 bytes takes CPU time proportional to the buffer's
  **capacity**: about 14 ms per MB, so 56 ms at 4 MB, or 17 fps from one small
  change. Buffers only grew, so one large scene left every later scene paying.
  The rate fits a whole-buffer copy read from uncached memory, though the driver
  is closed, so that is inferred.
- On Adreno 308 the first draw afterwards takes about 1.25 ms per MB of capacity.
- On Mali-T720 a small update of a busy large buffer can stall about 65 ms.

Vendors point the same way. Arm recommends replacing whole buffers and keeping
volatile data apart from static data; Imagination recommends splitting dynamic
from static; Qualcomm warns of drivers keeping copies of an entire buffer; and
Apple documents `glBufferSubData` waiting for the GPU
([Mali](../references/gpu-mali.md),
[Adreno, PowerVR, Apple](../references/gpu-adreno-powervr.md)). Engines do not
patch a long-lived shared buffer per frame either: LÖVE's `SpriteBatch` and
`Mesh` (ef388d4) own their buffers, SDL (d6fbbbe) and Godot (b251066) rotate
several, and Bevy (ae61521) rewrites whole vectors with
`RawBufferVec::write_buffer`, through wgpu rather than a GL driver. We follow
LÖVE because retained runs have the same shape as its retained batches.

## Decision

- **A slot per run.** `engine_gl::GeometrySlot` names a vertex and an index
  buffer. Each run owns one for as long as it exists, and a batch's positions
  refer to its slot (`Batch::geometry`, `DrawCommand::geometry`). Prewarm
  primitives use one more slot while requested. Hosts bind the slot when it
  changes between draws, which makes attribute pointers stale.
- **Whole replacement only.** `BufferAction` is `Replace` (`bufferData` of a
  slot's whole store, `DYNAMIC_DRAW`, created on first use) or `Release`. No host
  calls `bufferSubData` on geometry, and capacity is no longer tracked
  (`BufferUpdatePath::BufferData`). A changed run replaces its own vertices, and
  its indices only if they differ, whatever its size. A run with nothing to draw
  replaces its store with nothing.
- **A list that changes moves no geometry.** Adding, removing or reordering runs
  lays out batch records again; a run found later in the list keeps its slot. A
  run that is gone releases its slot, and releases are applied first, so a slot
  reused in the same frame gets new buffers.
- **Geometry lives on the GPU.** The CPU keeps each run's indices but no vertices.
  So a frame the host does not confirm with `LayerRunCache::commit_uploaded`, for
  any reason, makes the next frame extract every run and send everything.

## Consequences

- A changed run costs what it holds, independent of draw order. A 1 MB scene with
  one small run changing dropped from 8.0, 10.2 and 7.5 ms of CPU per frame to
  2.2, 3.9 and 2.3 ms on the three GPUs, and a change on the top layer from
  16.4 ms to 2.2 ms on Mali-450. Rebuilds no longer copy the frame's tail twice.
- Two binds per run are added. Idle scenes rose by about 0.1 ms or less, and the
  extreme of 1,000 interleaved runs by at most 1.6%. Draw calls still dominate
  such a scene, and docs still tell games to give each layer its own priority.
- GL buffer objects grow with the run count, two per run. A shared index buffer
  for runs of quads would halve that (backlog: Geometry Upload Budgeting).
- One item changing on a large layer still replaces that whole layer, so keeping
  what changes on its own layer matters as much as before.
- A change on the top layer sends no fewer bytes than before, but stays cheap.
- Replacing stores allocates in the driver on every changed run. A 20-minute soak
  on Mali-450 with heavy churn showed no errors and no memory growth. Mali-T720,
  Adreno 308, Mesa and WebGL1 were checked for correct pixels; other drivers,
  including PowerVR and Apple's, have not been measured.
