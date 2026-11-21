# 0069. What a frame draws always uploads; the budget paces prewarm

- Status: Accepted
- Date: 2026-11-11
- Supersedes: [0020](0020-per-frame-texture-upload-budget.md) (deferring the textures a frame draws only; its pacing of other uploads stands)
- Amended by: [0082](0082-the-web-host-checks-gl-errors-where-storage-is-allocated.md) (on the web host only a texture's storage allocation is checked, so a failed buffer or region upload no longer fails the frame)

## Context

Under ADR 0020 a texture that a frame drew but whose upload did not fit the
per-frame upload budget was deferred, and every draw sampling it was skipped
that frame. For a new atlas page or a picture fading in, that was a frame or
two of nothing. For a game that adds images to a long-lived atlas during
play (ADR 0068), the deferred texture is a whole page: one new cell, or a page
grown to more rows, which uploads whole, took every sprite on it off the
screen for the frame. A timed game cannot show a character missing a frame.

Precedent: Godot's GLES3 texture updates (`TextureStorage::_texture_set_data`,
godotengine/godot@4.4-stable) and LÖVE's image updates
(`love::graphics::opengl::Image`, love2d/love@11.5) upload on the call, with
no per-frame byte limit, and WebRender applies pending texture-cache updates
before drawing the frame. Bevy limits bytes per frame while preparing assets,
and its sprite renderer skips sprites whose image isn't ready, which is the
behaviour this replaces.

## Decision

- A texture sampled by a batch the frame draws always uploads that frame,
  whole or by region (ADR 0045), whatever the upload budget. It spends the
  budget, and what goes over is counted:
  `TextureUploadStats::over_budget_bytes` in `engine-gl`, and
  `RenderStats::texture_bytes_over_upload_budget` for games. The frame may
  take longer; it never draws without its textures.
- The budget paces prewarm requests only (ADR 0033): upload-only batches,
  after the drawn ones, take what the drawn uploads left, and the first
  upload of a frame is still granted so a large one makes progress. Only
  their uses are ever deferred, so `RenderStats::deferred_texture_uploads`
  now counts prewarm uploads only.
- The planner tells the two apart by `BatchFrame::first_prewarm_batch`, which
  every frame builder already sets; `plan_submission_drawable_batches_into`
  takes the `BatchFrame` so the two can't come from different frames.
- Unchanged: the resident budget, which never evicts what a frame draws
  (ADR 0030), and textures that are still loading, which draw nothing yet.

## Consequences

- A sprite whose texture is ready is drawn on the frame it is first shown,
  every time. Games that create textures during play pay their upload in
  that frame: they keep what one frame adds small (atlas cells instead of
  pages), or prewarm what they can foresee.
- A frame that draws much new content at once, such as the first frame of a
  scene nobody prewarmed, or the frame after a context loss, now uploads it
  all in that frame instead of over several. Loading screens and prewarm keep
  that off frames that matter.
- An upload that fails (an out-of-memory or lost context) still fails the
  frame, as before; this decision is about the budget only.
