# 0060. A clear mode that keeps the frame in an offscreen image

- Status: Accepted
- Date: 2026-11-09
- Amended by: [0101](0101-libretro-frames-smaller-than-the-game-are-supersampled.md) (supersampled libretro frames always go through the image); [0084](0084-the-web-host-lets-the-compositor-scale-a-logical-frame.md) (on the web, cleared frames at the logical resolutions can go straight to the canvas, so the first `Never` frame starts from the clear color unless `FrameImage::Kept` was set)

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

Drawing over a kept picture also makes the number of times a frame is drawn
visible: hosts render once per display refresh, so on a 120 Hz display, or
while a game waits for uploads and changes nothing, the same translucent
picture would be drawn over itself several times per game step.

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
- `FrameImage::{WhenNeeded (default), Kept}`, read and set with
  `Renderer::frame_image` and `Renderer::set_frame_image`, decides whether
  cleared frames go into the image too. `Renderer::required_frame_image` is
  `Kept` while frames aren't cleared, whatever the game set.
- `ViewportConfig::offscreen_fit(resolution, frame_image, output)` stays the
  one place that chooses the image. `Logical` and `LogicalCapped` keep their
  image. `Output` gets one only under `FrameImage::Kept`: the size the frame
  covers on the output, copied 1:1. Libretro draws as `Output` does.
- The image remembers whether it holds the last frame shown. It doesn't when
  it is new or resized (its texels are undefined), or once a frame went
  straight to the output. Then it is filled with the clear color before it is
  drawn into, so a `Never` frame never shows pixels older than the frame
  before. The first `Never` frame therefore draws over the frame before when
  that frame went into the image (`Logical`, `LogicalCapped` on native and
  web hosts, or `FrameImage::Kept`), and over the clear color otherwise.
- `Renderer::repeat_frame` asks the next render to show the last frame again
  rather than draw it. Under `Never`, with an image that holds the last
  frame, hosts draw none of the frame's layers into it and present it as it
  is; the frame's prewarm quads still draw, so uploads go on. Otherwise hosts
  draw as usual. The request lasts one render. [0075](0075-repeated-frames-under-both-clear-modes.md)
  honours it under `Always` too.
- `SubmissionPlanner::plan_frame_into` takes the clear color as an
  `Option`; `None` plans no clear. `plan_repeat_frame_into` plans no clear
  and only the frame's prewarm batches. Every frame builder marks where
  those start: the layer run cache, and
  `BatchPlanner::build_frame_with_prewarm_into` for flat extraction, which
  gives the drawn and prewarm primitives apart
  (`RenderPrimitiveScratch::drawn`, `prewarm`) and never merges a prewarm
  quad into a drawn batch. `BatchPlanner::build_frame_into` counts every
  primitive as drawn, so a repeat of its frame draws nothing.
- `Renderer::set_present_color(PresentColor)` changes the whole picture as
  it is shown: the copy that brings the image to the output multiplies each
  channel, adds, and clamps. The image itself is never changed, so a kept
  frame shown again under the identity looks as it was drawn. Some older
  engines faded the screen this way, on top of fading what each frame drew;
  a game matching one needs the two roundings that gives, which only a
  change applied at the copy reproduces. While it isn't the identity,
  `required_frame_image` is `Kept`, so `Output` and libretro get an image to
  copy from.

## Consequences

- `Always` frames under `FrameImage::WhenNeeded` take the same passes as
  before on every host: no extra image or pass, only a little bookkeeping
  (the host's choice of how the frame starts, and the repeat request it
  takes). Leaving the image for a direct frame only sets a
  flag; going back to it costs one clear command, not a pass.
- A `Never` frame skips the clear of the image. Where the image exists
  anyway, it adds no pass; where it doesn't, it adds the image's memory and
  one full-frame copy, as `Logical` does. On tile-based GPUs (Mali, Adreno,
  PowerVR) a framebuffer that isn't cleared at the start of a pass is loaded
  from memory into tile memory first, a read of the whole image per frame
  (see `spec/references/gpu-mali.md` and `gpu-adreno-powervr.md`). That is the
  price of keeping pixels; `Always` keeps the fast path, so only games that
  ask pay it. `FrameImage::Kept` costs a copy per frame where the resolution
  has no image, and only while a game asks for it.
- A present color adds no image or pass where the image exists: the copy
  already made multiplies and adds with two uniforms, under the identity
  too. Where it doesn't (`Output`, libretro), anything but the identity
  costs the image and a copy per frame. Back at the identity, frames go
  straight to the output again; the image stays allocated, as a kept image
  does after `Never`.
- A repeated frame draws nothing but its prewarm quads into the image, so a
  game that calls `repeat_frame` when its simulation didn't advance builds up
  translucent pictures once per step at any display rate.
- The engine must never invalidate or discard the image's color, which it
  doesn't today.
- A `ONCE` mode and general render targets stay out of scope; a game gets
  "clear once, then keep" by setting `Always` for one frame, then `Never`.
  General render targets remain in `spec/backlog.md`.
