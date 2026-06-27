+++
title = "Advanced Audio"
+++

Precise gameplay audio should gate on `Sound::is_ready()` before the first
timing-critical `play()` call. Play-on-loading is convenient for casual SFX and
music, but it can start late and wasm pre-unlock playback is suppressed.

Resident audio supports precise intro-to-loop regions. Streamed browser media
paths can use whole-file looping but do not provide the same region precision in
the current slice.

Future audio work includes initial-paused constructors, seek, fades,
completion callbacks, browser automation coverage, streamed URL sources, and
mobile/libretro audible runtimes.
