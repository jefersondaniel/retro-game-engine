+++
title = "FrameContext"
+++

`FrameContext` is the per-frame service bundle. It contains the monotonic frame
counter, elapsed `dt`, immutable sampled inputs, previous render diagnostics,
and mutable access to `Assets`, `Renderer`, `Audio`, and host effects.

Use it in one direction: read input and diagnostics, update your game state, and
submit renderer/audio/asset commands. `Game::frame(ctx)` must not block on file
I/O, parsing, audio decoding, or host APIs.

Host effects are requests to the runner, such as quit, output-size changes,
window-title changes, console/report errors, or graphics reset requests. They
are not portable gameplay callbacks.
