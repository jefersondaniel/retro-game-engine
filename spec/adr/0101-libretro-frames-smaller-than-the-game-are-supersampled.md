# 0101. Libretro frames smaller than the game are supersampled, and text can snap only when minified

- Status: Accepted
- Date: 2026-11-28
- Amended by: [0111](0111-libretro-frames-repeat-their-edges.md) (the frame's right and top edges are drawn again past it)
- Amends: [0044](0044-cached-layer-runs.md) (`TextSnap::WhenMinified` text bakes its layer only while minified), [0049](0049-capped-offscreen-image-and-present-filter.md) (a host may draw the scene larger than the output; that present is linear), [0060](0060-clear-mode-keeps-the-frame-in-an-offscreen-image.md) (libretro frames go through the offscreen image while supersampled), [0100](0100-libretro-frames-no-larger-than-the-screen.md) (a frame smaller than the game is drawn larger and scaled down by default) and [0013](0013-text-rendering.md) (`TextSnap::WhenMinified`)

## Context

Since ADR 0100 a 1280x720 game on a 480x272 handheld (Mali-400 MP2,
GLES 2) is drawn at 480x270. Palette images are sampled nearest, so a
2.67x minification keeps about three source texels in eight per axis:
strokes break, identical letters come out different, slow scrolls crawl.
Drawing the scene larger and scaling it down with linear filtering fixes
that. Measured there during a fight, median / minimum fps, and seconds
under 58: at the frame's size 60.4 / 59.4, none; at 1.5 times 59.6 /
52.5, 4 of 44; at 2 times 58.4 / 42.6, 22 of 45. Cost grows with the
factor squared, plus one copy. Desktop captures at 1.5 and 2 looked
clean; 4/3 and 5/3 looked worse, the present blending an uneven number
of texels per frame pixel. Godot's `scaling_3d_scale` (to 2.0) does the
same, and falls back to bilinear when it downsamples
(`servers/rendering/renderer_viewport.cpp` at `c51ff06`).

Bitmap text snapped to the scene's pixel grid also looked much better
minified on that device, but games that reproduce another runtime need
exact sub-pixel text placement at full size, which `TextSnap::Always`
takes away.

## Decision

- A libretro core option, "Output quality" (`rge_output_quality`):
  `fast` (the scene at the frame's size), `smooth` (default, 1.5 times
  the frame per side), `sharp` (2 times). The scene size is
  `round(factor x frame)` per side, held between the frame and the
  logical size; none when the frame is not smaller than the game. It
  applies to any frame smaller than the game, whether `Auto` or a
  longest-side cap chose it, and with OpenGL only: the CPU renderer
  ignores it. Read at load and whenever the frontend reports a changed
  option; the frontend's geometry and maximum do not change.
- The host owns the policy. `engine_glow::GlowRenderer::render_supersampled`
  takes the scene size; nothing in `engine-glow` is keyed on the context's
  kind. The scene goes into the offscreen image, presented with
  `PresentFilter::Linear` whatever the game's filter, its texture
  coordinate at `highp` where GLES has it. Text and scissors follow the
  image's pixels. Sizes need not be powers of two: GLES 2 renders to
  NPOT textures without mipmaps or repeat.
- The image is optional. If the driver refuses it (a GL error when its
  storage is allocated, or an incomplete framebuffer; not an error already
  pending before, which fails the frame as any GL error found does), the
  frame is drawn as `render` draws it, the drawable is bound again, the GL
  errors are read off, and the refusal is logged. That context then tries
  only scenes of fewer pixels, each once, so Smooth can follow a refused
  Sharp; a new context tries every size. The host logs what was drawn
  (`GlowRenderer::supersampled_scene`), not what was asked for. Frames
  through the image present to the framebuffer the host handed over, with
  no per-frame query.
- While supersampled, every libretro frame goes through the image, so
  `ClearMode::Never`, `repeat_frame` and the present color work as on any
  offscreen image. Switching quality or size resizes it, which clears it
  once.
- `TextSnap::WhenMinified` snaps glyph origins as `Always` does (floor,
  one delta for all four corners) while the scene target (the offscreen
  image when there is one, else the output) is smaller than the logical
  viewport on either axis, and is an exact no-op otherwise: it bakes no
  layer transform at the logical size and above (ADR 0044). `Auto`,
  `Always` and `Never` are unchanged.

## Consequences

- On the handheld the default costs about 1 fps median and some dips, and
  removes most of the broken strokes; `fast` restores ADR 0100's frames,
  and a cap chosen for speed wants it beside the cap.
- The scene image costs memory (720x405 RGBA, about 1.1 MB, for the case
  above) and a full-frame copy; it stays allocated after a switch to
  `fast` until the context goes, as a kept image does.
- Rejected: MSAA (smooths polygon edges, not the texels sampled inside a
  sprite, and GLES 2 has no multisampled offscreen image); a 4-tap palette filter in the sprite shader (four index and
  four palette reads per pixel); snapping every sprite to the grid (bakes
  every moving layer, ADR 0044, opens seams between tiles, and turns slow
  scrolls into steps); a frame snapped to the screen's exact size (no
  visible gain, and it blanked the screen on the device's RetroArch);
  power-of-two scene sizes (the ratio then varies by axis and screen).
- Not measured: Sharp on other GPUs, and round instead of floor for
  `WhenMinified`, which would halve the worst displacement.
