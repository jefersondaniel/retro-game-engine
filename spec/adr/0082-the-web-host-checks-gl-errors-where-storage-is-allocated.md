# 0082. The web host checks GL errors only where texture storage is allocated

- Status: Accepted
- Date: 2026-11-21
- Amends: [0045](0045-region-texture-uploads.md) (on the web host a failed region upload no longer leaves the resident at its old revision) and [0069](0069-what-a-frame-draws-always-uploads.md) (on the web host a failed buffer or region upload no longer fails the frame)

## Context

The hosts called `getError` after every buffer action and every texture
upload, so that a failed upload failed the frame and the shared plans kept
only the applied prefix (ADR 0045, 0052, 0069). In a browser that call is not
a read of a flag: Chromium answers it from the GPU process and waits until
that process has run every command sent before it
(`GLES2Implementation::GetGLError`, chromium/src at 0f91637efc2b). Measured
under Chromium 108 on Mali GPUs, two calls inside a frame took its callback
from 1.3 to 32 ms on a Mali-G52 TV and from 1.1 to 13 ms on a Mali-450 stick;
a fight made about 2.5 a frame, and in desktop Chrome they were 40% of the
callback. Native GL drivers answer `glGetError` from the client side, so the
native host's checks are cheap.

A check can also read an error that is not the game's. Chromium 108's web
view on the Mali-450 stick logs `GL_INVALID_ENUM` while it creates the
canvas's own framebuffer, and there the first check, made after a
`bufferData` that can't raise it, read `INVALID_ENUM` and failed its frame,
which stops the game: four starts of four, each at that frame. With
`getError` answered `NO_ERROR` by the page the same build ran, and drew
correctly. The error is read once a run and never again. Engines that run in browsers don't poll:
Godot's GLES3 renderer makes no `glGetError` call after its uploads
(`drivers/gles3`, godotengine/godot@4.4-stable), and three.js (r170) calls
`getError` only to describe a shader program that failed to link.

## Decision

- The web host calls `getError` only after `texImage2D`, where a texture's
  storage is allocated (first upload, a whole re-upload). Buffer actions,
  region uploads into an existing texture (`texSubImage2D`), draws and state
  changes are not checked.
- A check reads `getError` until no error is left, since GL keeps one flag
  per kind and gives one a call: with no error that is one call. It can't
  tell its own error from one an earlier, unchecked call left, so it judges
  by kind: `OUT_OF_MEMORY` fails the allocation whoever set it
  (the texture is deleted and the frame fails, which stops the game, as
  before); `CONTEXT_LOST_WEBGL`
  fails it and the loss path takes over; any other error is taken for an
  earlier call's, since the allocation's own arguments are valid by
  construction: the texture is kept and the error goes to the console through
  the host's rate-limited diagnostics.
- On the web host an action counts as applied once its calls are made. Only
  host-side errors (no buffer handle, a range outside the frame's data) still
  stop a plan part way. The shared plans in `engine-gl` and the native host
  are unchanged.

## Consequences

- A frame that creates no texture makes no `getError` call; one that does
  makes one per creation.
- A buffer upload that failed is not retried: Chromium leaves the buffer with
  an empty store and skips the draws that read it (`INVALID_OPERATION`), so
  that layer run is missing from the picture until its data changes and is
  uploaded again. A failed region upload leaves those texels stale until the
  texture is uploaded whole: the plan has moved past that revision, so later
  region uploads don't send them. Both are read at the next allocation
  check, or not at all if none follows. Current Chromium creates WebGL contexts that are lost on a
  real `OUT_OF_MEMORY` from the driver (`GLES2CommandBufferStub`), so the
  common cause of such a failure becomes a context loss and a rebuild;
  Chromium 108 asked for this only through a context attribute WebGL did not
  set, so there the draws are skipped.
- An `OUT_OF_MEMORY` left by an unchecked upload fails the next texture
  creation's frame, which stops the game as a checked one did, only later.
  Nothing new stops the game: any error stopped it before, and now only
  these two kinds do.
