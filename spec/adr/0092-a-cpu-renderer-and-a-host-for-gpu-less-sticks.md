# 0092. A CPU renderer and a host for GPU-less sticks

- Status: Accepted
- Date: 2026-11-24

## Context

Some devices that could run these games have no usable GPU: the HDMI game
sticks built on Allwinner's H133 have two Cortex-A7 cores, a display engine
that scales one image to the television, and nothing that runs GLES. A
desktop without working OpenGL and a libretro frontend that offers no GL
context are in the same position. The core already hands a host its frame as
backend-neutral primitives
(`engine_core::host::extract_render_primitives_into`) with textures as CPU
snapshots, and the core knows nothing of GL
([ADR 0003](0003-workspace-crate-boundaries.md)). Issue 107 asks for a CPU
renderer on those grounds.

## Decision

Two crates join the workspace:

- `engine-soft` draws the retained scene into a caller's RGBA8 buffer
  (`SoftRenderer::render` into a `FrameBuffer`). Of the engine's crates it
  depends on `engine-core` alone, builds for every target, and draws quads
  and meshes in the core's order with every blend mode, colour transform,
  palette and clip. Sampling is nearest; `TextureFilter::Linear` is drawn as
  nearest. Where texture coordinates are stepped in fixed point, which is
  every quad and nearly every mesh, the rounding of the step moves a
  coordinate by less than a millionth of a texel across the widest frame,
  and a coordinate nearer than that to the edge between two texels may show
  either. An upright quad whose side is within a 256th of a pixel of its
  texel count is read a texel a pixel, where that shows the same texels as
  its true step. The few mesh triangles worked out a pixel at a time have
  limits of their own, recorded in `spec/backlog.md`. Which hosts draw with
  it, and when, is
  [ADR 0095](0095-the-cpu-renderer-draws-desktop-and-libretro-games.md).
- `engine-sunxi` is a host for such sticks on Linux: ION buffers shown as a
  display-engine layer, HDMI PCM sound, gamepads from `/dev/input`. It is
  compiled on Linux only. A game ships for it with a launcher that calls
  `engine_sunxi::run`; `engine::run!` does not reach it. It adds no
  dependency the workspace did not have (`libc`, as `engine-native`).

`engine-sunxi` is a device host beside the five, not a sixth: "all five
hosts" in `spec/principles.md` does not include it, a game need not support
it to be portable, and a change must keep it building and its tests passing
(`cargo test --workspace`) without having to be run on a stick.

## Consequences

A game runs on a device with no GPU, and the same renderer is there for the
hosts that have one that does not work. Indexed images are looked up through
their palettes on the CPU as they are drawn and never converted to stored
RGBA, which the palette principle is reworded to cover
([ADR 0096](0096-an-indexed-image-takes-its-palette-where-it-is-drawn.md)).
`engine-sunxi` was written for and verified on one device; another
Allwinner board is likely to need work in `display.rs`, and what the host
does not give a game (present colour and filter, keyboard and pointer,
rumble, two asset roots) is listed in its `//!` comment. What the renderer
still owes is in `spec/backlog.md` ("Software Renderer Mesh Follow-ups",
"Software Renderer Vector Loops For Other Processors", "CPU Renderer
Follow-ups").
