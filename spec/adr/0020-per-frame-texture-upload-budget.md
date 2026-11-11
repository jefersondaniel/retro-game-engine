# 0020. Per-frame texture upload budget with deferred draws

- Status: Superseded by [0042](0042-game-set-texture-budgets.md) (who sets the budget) and [0069](0069-what-a-frame-draws-always-uploads.md) (deferring what a frame draws); its pacing of other uploads stands
- Date: 2026-10-29

## Context

Hosts upload a texture the first time it is drawn, or when its revision changes.
Native and libretro had no limit, so a large preload or a rebuild after a
graphics reset uploaded everything in one frame. wasm had a local cap of two
glyph-atlas uploads that stopped submitting the rest of the frame when it ran
out, which presented a partially drawn frame. Making images ready on the CPU
side is cheap, since pixels are shared `Arc`s; the cost is GPU upload.

## Decision

- `engine-gl`'s texture residency planner enforces a per-frame upload budget
  in bytes (`TextureUploadBudget`, part of `TextureResidencyPolicy`). The
  default is 8 MiB of RGBA8 data per drawable frame. The first upload of a
  frame is always allowed, even if it is larger than the budget, so progress
  is guaranteed.
- Uploads are granted in draw order. A use that doesn't fit is deferred: no
  upload or sampler action is planned for it, and later uses of that texture
  in the same frame are deferred too.
- Hosts skip only the draws whose texture use is deferred
  (`TextureActionPlan::is_draw_deferred`) and submit every other draw in
  order. A deferred texture is planned again next frame. This extends
  "renders nothing until ready" ([ADR 0007](0007-submit-and-forget-loading.md))
  to GPU residency.
- Rebuilding after a reset is paced by the same budget.
- `RenderStats::deferred_texture_uploads` reports how many textures were
  deferred in the last render; `Renderer::has_pending_work`
  ([ADR 0033](0033-texture-prewarm.md)) is the loading-screen check. The
  budget is host policy and is not configurable from game code.
- The wasm-only glyph upload cap is removed. All three hosts share this
  behavior through `engine-gl` (wasm directly, native and libretro through
  `engine-glow`).

## Consequences

- No frame uploads much more than the budget. The rare exception is a single
  texture larger than the budget.
- When the budget is exceeded, content appears over a few frames instead of
  all at once. That includes a texture whose revision changed: its draws are
  skipped for a frame rather than shown stale.
- Textures that change every frame and together exceed the budget can starve
  textures later in draw order. That case is already pathological.
- Geometry upload budgets, chunked or ring buffers, and prompt deletion after
  unload stay in the backlog.
