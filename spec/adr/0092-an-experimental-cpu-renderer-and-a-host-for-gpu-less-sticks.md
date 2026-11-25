# 0092. An experimental CPU renderer and a host for GPU-less sticks

- Status: Accepted
- Date: 2026-11-24

## Context

Some devices that could run these games have no usable GPU: the HDMI game
sticks built on Allwinner's H133 have two Cortex-A7 cores, a display engine
that scales one image to the television, and nothing that runs GLES. The core
already hands a host its frame as backend-neutral primitives
(`engine_core::host::extract_render_primitives_into`) with textures as CPU
snapshots, and the core knows nothing of GL
([ADR 0003](0003-workspace-crate-boundaries.md)). Issue 107 asks for a CPU
renderer on those grounds; this is the experiment it called for, built on
the one device where there was no other way to draw.

## Decision

Two crates join the workspace, both marked as experiments in their `//!`
comments and neither part of what a release promises:

- `engine-soft` draws the retained scene into a caller's RGBA8 buffer
  (`SoftRenderer::render` into a `FrameBuffer`). Of the engine's crates it
  depends on `engine-core` alone, builds for every target, and draws quads
  and meshes in the core's order with every blend mode, colour transform,
  palette and clip. Sampling is nearest. Where texture coordinates are
  stepped in fixed point, which is every quad and nearly every mesh, the
  rounding of the step moves a coordinate by less than a millionth of a
  texel across the widest frame, and a coordinate nearer than that to the
  edge between two texels may show either. An upright quad whose side is
  within a 256th of a pixel of its texel count is read a texel a pixel,
  where that shows the same texels as its true step. The
  few mesh triangles worked out a pixel at a time have limits of their own,
  recorded in `spec/backlog.md`. `TextureFilter::Linear` and the present
  colour are not implemented.
- `engine-sunxi` is a host for such sticks on Linux: ION buffers shown as a
  display-engine layer, HDMI PCM sound, gamepads from `/dev/input`. It is
  compiled on Linux only and is not reached from `engine::run!`. It adds no
  dependency the workspace did not have (`libc`, as `engine-native`).

The five hosts and `spec/principles.md` are unchanged: "all five hosts" does
not include this one, and a change need not keep it building beyond
`cargo test --workspace`.

## Consequences

A game can be run on the stick today by a launcher that calls
`engine_sunxi::run`. Indexed images are looked up through their palettes on
the CPU at draw time and never converted to stored RGBA, which keeps the
intent of the principle from [ADR 0030](0030-gpu-palettes-atlases-and-large-images.md)
but not its words ("on the GPU"): making this a released host, or wiring
`engine-soft` into one (libretro without a GL context is issue 107's first
target), needs a superseding ADR for that principle and one for when the CPU
renderer is chosen, with the maintainer's acknowledgement. What is owed
before then is in `spec/backlog.md` ("Software Renderer Mesh Follow-ups",
"Software Renderer Vector Loops For Other Processors").
