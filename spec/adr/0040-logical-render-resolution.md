# 0040. Optional rendering at the logical resolution

- Status: Accepted
- Date: 2026-10-31
- Amended by: [0100](0100-libretro-frames-no-larger-than-the-screen.md) (libretro draws at the output size its core option chooses, not always the logical size); [0084](0084-the-web-host-lets-the-compositor-scale-a-logical-frame.md) (on the web the canvas store is capped at the logical size and the compositor scales it with the present filter; a frame the image would copy 1:1 is drawn straight onto the canvas)

## Context

[ADR 0011](0011-logical-viewport-and-coordinates.md) has native and web hosts
rasterize straight to the physical output, while libretro renders at the
logical size and lets the frontend scale. Rotated, scaled, and fractionally
placed sprites therefore look smooth on desktop and in browsers but blocky
under libretro, and games that recreate low-resolution looks (where every
effect lands on the logical pixel grid) cannot match their originals. 0011
said render targets need their own ADR. This one adds a single
presentation target, not general render targets.

## Decision

- `RenderResolution::{Output (default), Logical}` is game intent, set at
  startup with `GameConfig::render_resolution` and at run time with
  `Renderer::set_render_resolution`. It changes only how hosts rasterize;
  logical coordinates, pointer mapping, and projection fits are unchanged.
- With `Logical`, native (desktop, Android, iOS) and web hosts render the
  frame into an RGBA8 framebuffer object of exactly the logical size, with
  a projection fit of 1:1 (so TrueType text rasterizes at logical size),
  then clear the drawable to the clear color and draw that texture over the
  projection fit's content rect with nearest filtering. Libretro ignores
  the setting: it always renders at the logical size.
- The target and its present program are created on first use, resized
  with the logical viewport, deleted on graphics reset, and abandoned on
  context loss. Shader sources and quad math live in `engine-gl`
  (`present_shader_source`, `present_quad`) for both GL backends.

## Consequences

- Every host shows the same pixels for the same frame in `Logical` mode,
  and a captured frame is a screenshot at the game's resolution.
- One extra full-screen draw and a logical-size texture per frame;
  framebuffer objects with RGBA8 color are core in GLES2/WebGL1, so the
  baseline holds.
- Fractional `Letterbox` scales give uneven pixel sizes with nearest
  filtering; `Projection::IntegerScale` avoids that. A smooth upscale
  filter, general render targets, and post-processing stay under "Advanced
  2D Renderer Features" in `spec/backlog.md`.
