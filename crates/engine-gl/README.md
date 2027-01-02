# rge-gl

`rge-gl` plans how to draw a frame with OpenGL, OpenGL ES or WebGL.
The browser host executes the plan with WebGL. The native and libretro
hosts use `rge-glow` for their OpenGL paths.

**Writing a game?** Depend on `rge-engine`. You can
[reduce the number of draws](https://jefersondaniel.com/retro-game-engine/advanced/batching-performance/)
by changing how you arrange your scene. You don't need this crate directly.

## Writing a renderer

Import the crate as `engine_gl`. Its host interfaces can change, so
keep it on the same release as the core.

A batch groups neighboring shapes that the graphics driver can draw
together. Suppose three sprites use two separate textures in the
order A, B, A. The planner keeps three batches. Moving the last
sprite ahead of B to save a draw could change which sprite covers
the other.

Use `SubmissionPlanner::plan_frame_into` to turn batches into commands.
Reuse `SubmissionScratch` across frames. Inspect the plan's
`draw_commands()` to check which draws remain and in what order.
The host still has to upload the data and issue the commands.

Unit tests check batch order and splits at the configured size limit.
They run without a graphics context. To check the resulting pixels,
[draw and present a frame](https://jefersondaniel.com/retro-game-engine/advanced/host-rendering/)
in your host.
