# 0011. Logical viewport, projection, and coordinate conventions

- Status: Accepted; amended by [0100](0100-libretro-frames-no-larger-than-the-screen.md) (libretro hands the frontend frames no larger than the screen by default, within a maximum that grows on demand)
- Date: 2026-10-29
- Origin: [0003](../archive/plans/0003-portable-input-wasm.md), [0009](../archive/plans/0009-wasm-runtime-transform-foundations.md), [0021](../archive/plans/0021-logical-resolution-letterbox-viewport.md), [0024](../archive/plans/0024-runtime-logical-viewport.md), [0026](../archive/plans/0026-wasm-runtime-polish.md), [0026.02](../archive/plans/0026.02-wasm-dpr-backing-store.md), [0036.03](../archive/plans/0036.03-libretro-host.md)

## Context

Retro games are authored at a fixed logical resolution and shown on outputs
of any size and pixel density. Rendering, scissor, and pointer math must agree
on every host.

## Decision

- Game coordinates are logical pixels: y-down, angles in positive
  screen-space radians, and `Transform2D` composition `parent * child`.
  Sprites support scale, rotation, a source-pixel origin, and `flip_h` /
  `flip_v`.
- `Renderer` owns one logical viewport (`ViewportConfig { size, projection }`).
  It is not a resource. Games change it with
  `Renderer::set_logical_viewport`, which is validated against
  `max_logical_viewport_size`. The change applies to the current frame's
  render and to the next input sample.
- `Projection::{Letterbox (default), IntegerScale, Stretch}` is game intent on
  `GameConfig`. `IntegerScale` falls back to fractional letterbox below 1x.
  Bars use `Renderer::clear_color`.
- Hosts share the projection math helpers in `engine-core` (`ProjectionFit`)
  for rendering, scissor, and pointer mapping. Pointer positions are logical,
  and positions over letterbox bars count as outside.
- The physical backing store is private to each host: browser
  `devicePixelRatio` on wasm, the drawable size on native. Libretro outputs
  logical geometry and lets the frontend scale, with `set_geometry` updates
  within startup-declared bounds.
- There is no camera object. Cameras and parallax are layer transforms
  computed by game or helper code.

## Consequences

- Games never see physical pixels, except through the text-snapping policy
  ([0013](0013-text-rendering.md)).
- Render targets and multiple viewports would need a new ADR.
