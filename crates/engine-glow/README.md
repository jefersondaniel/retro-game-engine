# rge-glow

`rge-glow` executes the drawing plans from `rge-gl`. It uploads textures
and geometry and issues OpenGL or OpenGL ES calls for desktop, Android,
iOS and libretro. The browser host has its own WebGL implementation.

**Writing a game?** Depend on `rge-engine`. Your host brings in this
crate when it draws with OpenGL.

## Writing a host

Import the crate as `engine_glow`. Its host interfaces can change, so
keep it on the same release as the core.

1. Create a graphics context and make it current on the calling thread
   before calling `GlowRenderer::new`. Keep that same context current
   for every call that talks to the driver.
2. Call `GlowRenderer::render`, then present the frame in your host.
   If you share a context with a frontend, pass its current framebuffer
   each time. Even if its number is zero, you must supply it.
3. On shutdown, call `delete_with_current_context` while the context
   still works. Dropping the renderer alone makes no driver calls.
   If the context is already lost, use `abandon_after_context_loss`
   and create a new renderer when you have a new context.

Unit tests use a simulated driver to check resource cleanup and skipped
draws when the surface is unavailable. They can't tell you whether a
real window shows the next frame after a reset. See
[Present a frame and recover graphics](https://jefersondaniel.com/retro-game-engine/advanced/host-rendering/)
for a visual check.
