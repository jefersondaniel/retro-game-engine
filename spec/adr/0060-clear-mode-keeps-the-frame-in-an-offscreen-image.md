# 0060. A clear mode that keeps the frame in an offscreen image

- Status: Proposed
- Date: 2026-11-09

## Context

Every frame starts with a clear to `Renderer::clear_color`. Some games draw
over the frame before instead: trails, smears, pictures painted over several
frames, and older content made for engines that never cleared a persistent
screen buffer. A game can't do that by leaving out the clear, because no
host promises what the screen holds between frames:

- WebGL clears the drawing buffer after compositing unless the context was
  made with `preserveDrawingBuffer`, which "can have significant performance
  implications" and is fixed when the context is made
  ([WebGL 1.0, the drawing buffer](https://registry.khronos.org/webgl/specs/latest/1.0/#THE_DRAWING_BUFFER)).
- EGL's default swap behavior, `EGL_BUFFER_DESTROYED`, leaves the color
  buffer undefined after `eglSwapBuffers`
  ([eglSurfaceAttrib](https://registry.khronos.org/EGL/sdk/docs/man/html/eglSurfaceAttrib.xhtml));
  desktop swap chains promise no more.
- A libretro core draws into the frontend's framebuffer, which "could change
  every frame potentially" (`retro_hw_get_current_framebuffer_t` in
  [libretro.h](https://github.com/libretro/RetroArch/blob/master/libretro-common/include/libretro.h)).
  The engine's frontend harness hands over three in turn. Frame duping
  (`RETRO_ENVIRONMENT_GET_CAN_DUPE`) repeats a whole frame; it gives no
  framebuffer to draw over.

Engines keep a picture in a target they own instead. Godot's `SubViewport`
has `render_target_clear_mode` `ALWAYS`, `NEVER` and `ONCE`; with `NEVER` the
viewport's texture is not cleared before drawing
(`servers/rendering/renderer_viewport.cpp` at `c51ff06`, `_draw_viewport`).
LÖVE's default `love.run` clears the screen every frame
(`src/modules/love/callbacks.lua` at `def2451`) and leaves accumulation to a
`Canvas`, which keeps its contents until cleared. macroquad's render targets
do the same.

## Decision

- `ClearMode::{Always (default), Never}`, read and set with
  `Renderer::clear_mode` and `Renderer::set_clear_mode`, decides how each
  frame starts. It changes nothing else: coordinates, the projection fit and
  the bars, which the clear color still fills, stay as they are.
- `Never` frames are drawn into the offscreen image of
  [ADR 0040](0040-logical-render-resolution.md) and
  [ADR 0049](0049-capped-offscreen-image-and-present-filter.md), without
  clearing it, and copied to the output as before. That image is the one
  place frames are kept; the engine never relies on a screen's contents.
- `ViewportConfig::offscreen_fit` takes the clear mode and stays the one
  place that chooses the image. `Logical` and `LogicalCapped` keep their
  image. `Output` gets one only while frames aren't cleared: the size the
  frame covers on the output, copied 1:1. Libretro draws as `Output` does,
  so it has an image only while frames aren't cleared.
- A new or resized image is filled with the clear color, as a new texture's
  texels are undefined. So the first `Never` frame draws over the frame
  before when the image existed already (`Logical` and `LogicalCapped` on
  native and web hosts), and over the clear color otherwise (`Output`, and
  libretro). A resize, a graphics reset or a lost context also starts the
  image from the clear color.
- `SubmissionPlanner::plan_frame_into` takes the clear color as an
  `Option`; `None` plans no clear.

## Consequences

- `Always` frames are unchanged on every host: the same passes, the same
  clear, no new copy or image.
- A `Never` frame skips the clear of the image. Where the image exists
  anyway, it adds no pass; where it doesn't, it adds the image's memory and
  one full-frame copy, as `Logical` does. On tile-based GPUs (Mali, Adreno,
  PowerVR) a framebuffer that isn't cleared at the start of a pass is loaded
  from memory into tile memory first, a read of the whole image per frame
  (see `spec/references/gpu-mali.md` and `gpu-adreno-powervr.md`). That is the
  price of keeping pixels; `Always` keeps the fast path, so only games that
  ask pay it.
- The engine must never invalidate or discard the image's color, which it
  doesn't today.
- A game that needs the frame before its first `Never` frame on every host
  uses `Logical` or `LogicalCapped`, or stops clearing early. A `ONCE` mode
  and general render targets stay out of scope; general render targets
  remain in `spec/backlog.md`.
