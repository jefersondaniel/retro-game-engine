# 0066. Frame stages recorded only when compiled in, and a present quad that stays

- Status: Accepted
- Date: 2026-11-10

## Context

A frame that comes late on a slow device can be late for many reasons: the
game's own work, preparing assets, mixing audio, extracting and uploading
geometry, texture uploads, the present pass, or a wait in the swap, the
driver or the scheduler. `RenderStats` count what the scene submitted, one
render behind what the game sees, and say nothing about time. Measuring
where a frame's time goes needs clocks read around each stage, and those
reads cost time themselves, which is unacceptable in the builds players run
on the slowest hosts. Separately, the logical-resolution present pass sent
the same 64-byte quad to the GPU on every presented frame, and the counters
didn't count that pass at all.

## Decision

- A cargo feature, `frame-stages` (on `engine`, `engine-native` and
  `engine-glow`), compiles in a frame-stage recorder for native hosts.
  Without it the frame loop reads no clock, writes no record and has no
  extra branch: the instrumentation expands to nothing.
- The game asks for a sample with `HostEffect::SampleFrameStages(
  FrameStageSampling::Start | Stop)`. Recording starts with the next frame
  and stops after the asking one; the host then writes the sample as CSV
  (the app's external files directory on Android, the temporary directory
  elsewhere) and logs one line saying where. Hosts that don't record, and a
  native host built without the feature, ignore the request.
- Each record holds the frame number, its entry and return times on the
  monotonic clock (`CLOCK_MONOTONIC` on Unix, so it joins with compositor
  timestamps), the `dt` given, flags (focus, a reset `dt`, no surface, a
  graphics reset, a capture), the elapsed and thread CPU time of each host
  stage (preparation, the game's callback, rumble and saved data, audio
  fill, render, swap, host effects) and each renderer stage (setup,
  extraction, planning, geometry upload, submission, present), the audio
  refill (queued before, pushed, and the output's underrun, drop and error
  counts since the reading before), and this render's own counters with the
  present pass apart. A stage that didn't run, or a clock that couldn't be
  read, is an empty field, never a zero.
- Records go into storage made when the runtime starts (4096 records):
  sampling allocates and logs nothing. A sample longer than that keeps its
  first records and is marked invalid, rather than dropping frames.
- `RenderStats` keep their scene-only meaning. The present pass's draw and
  upload are counted apart (`PresentPass`), in the recorder.
- The present quad stays in its buffer. `PresentQuadUpload` (in
  `engine-gl`, used by the native and web presenters) sends it again only
  when the physical output size or the fitted content rect changes, or the
  buffer is new (a new presenter after a graphics reset or context loss).
  The present filter and color don't move it.

Precedent: Bevy compiles its tracing spans in only with its `trace` feature
([bevy features](https://github.com/bevyengine/bevy/blob/main/docs/cargo_features.md)),
so builds without it pay nothing; Godot keeps its profiler and frame-time
monitors to debug builds (`DEBUG_ENABLED`) and reports CPU and GPU frame
times apart ([RenderingServer.get_frame_setup_time_cpu](https://docs.godotengine.org/en/stable/classes/class_renderingserver.html#class-renderingserver-method-get-frame-setup-time-cpu)).
Android's frame-pacing guide separates the game's work from waiting on the
display queue, which is why elapsed and thread CPU time are recorded side
by side ([Android frame pacing](https://developer.android.com/games/sdk/frame-pacing)).
Keeping a static vertex buffer and re-uploading it only when it changes is
the ordinary use of `GL_STATIC_DRAW` in GLES2 and WebGL1.

## Consequences

- A measurement compares two builds that differ only in the feature: the
  difference is the recorder's own cost plus run-to-run variation.
- Thread CPU covers the calling thread only, not audio or driver threads or
  the GPU; elapsed time well above it shows waiting without saying on what.
- Windows records elapsed time only (no thread CPU clock is read there).
- The web and libretro hosts don't record; the web keeps the quad as well.
- One `glBufferData` of 64 bytes less per presented frame; no frame-rate
  gain is claimed for it.
