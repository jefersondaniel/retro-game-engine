# 0100. Libretro frames no larger than the screen, by default

- Status: Accepted
- Date: 2026-11-28
- Amended by: [0101](0101-libretro-frames-smaller-than-the-game-are-supersampled.md) (a frame smaller than the game is drawn larger and scaled down, core option "Output quality") and [0111](0111-libretro-frames-repeat-their-edges.md) (the frame's right and top edges are drawn again past it)
- Supersedes: [0099](0099-engine-files-maps-files-with-memmap2.md) (its dependency set only)
- Amends: [0011](0011-logical-viewport-and-coordinates.md), [0040](0040-logical-render-resolution.md) and [0049](0049-capped-offscreen-image-and-present-filter.md) (libretro no longer always draws at the logical size)

## Context

The libretro host submitted every frame at the logical size and announced a
2048x2048 maximum. On a Rockchip RK3126 Linux handheld (Mali-400 MP2, GLES
2.0, 245 MB, 480x272 panel) with a vendor RetroArch 1.7.4, whose GL driver
allocates the frontend's framebuffer texture at 2 x next_pow2(max side)
(upstream rounds to a power of two without the x2), a 1280x720 game got a
4096x4096 texture. Measured there, same game:

| Submitted / announced maximum | fps | GPU busy |
|---|---|---|
| 1280x720 / 2048 (before) | 14.6 | 89% |
| drawn at 1280x720, downsampled to 480x270 / 512 | 36 | 54-59% |
| drawn at 480x270 / 512 | 59.8 | 34-36% |

Libretro has no environment call that reports the screen (all 83 calls of
`libretro.h`, and RetroArch's `GET_*` handlers, checked). From `retro_run`,
with the frontend's context current, `eglQuerySurface` on the current draw
surface returned 480x272 there, stable at frames 0, 60 and 600. GPU cores
we know of leave the size to an internal-resolution core option the person
sets (not re-checked for this decision); none learns the screen.

Measured on the same device afterwards, with a game built on this decision
at 1280x720 logical (Auto and the growth below repeated on the final code,
with the same results):

| Output size | fps | GPU busy |
|---|---|---|
| Auto (screen 480x272, frames 480x270) | 59.8 | 32-34% |
| 512 | 59.7-60.0 | 35-36% |
| Game resolution | 13.6 | 96-97% |

A diagnostic build there that reported a 1024x576 screen grew twice at
startup: from the provisional 512x480 to 640x480 for the game's first
640x480 logical size, then to 1024x576 once it switched to 1280x720. Each
time RetroArch 1.7.4 called `hw_context_destroy`, then `hw_context_reset`,
inside the `SET_SYSTEM_AV_INFO` call; it accepted, and the game ran on at
36 fps.

## Decision

- A core option, "Output size" (`rge_output_size`): `auto` (default),
  `full` ("Game resolution", the logical size), or a cap on the longest side
  (1280, 1024, 768, 640, 512, 384). Read at `load_game`, like "Renderer"
  (ADR 0095).
- `Auto` follows ADR 0049's rule, no more pixels than the screen shows: the
  logical size fitted within the screen held either way round, whichever is
  larger, never larger than the logical size. The screen is the frontend's
  current EGL draw surface, asked only on Linux and Android, only from an
  EGL the frontend already loaded (`dlopen` with `RTLD_NOLOAD`, then
  `dlsym`; the global scope if no library has the usual name). Unknown, or
  smaller than 128 on a side, means the logical size. Sampled at the first
  frame, after each context reset and every 60 frames; a change counts once
  two samples agree. Desktop GLX and WGL frontends, macOS, iOS and the CPU
  renderer get the logical size.
- The maximum announced is the largest frame the core means to draw. At
  load: the chosen size as base and maximum, except `Auto` with OpenGL on
  ARM Linux and Android, which announces the logical size within 512 and a
  maximum of 512 on each side cut to the logical size (512x512 for
  1280x720, 320x180 for 320x180) before any context exists. Each frame: an
  output within the accepted maximum is a `SET_GEOMETRY`; one beyond it is
  asked for with `SET_SYSTEM_AV_INFO`, queued once the frame was submitted
  and sent after `run` returns (`Runtime::request_system_av_info`); the
  frame that asks, like all frames, fits the maximum the frontend holds.
  The maximum never shrinks; soft and context resets keep it. The aspect
  announced is the logical one.
- Refusals are not fatal and not repeated. After one refused
  `SET_SYSTEM_AV_INFO` no larger frame is asked for again for that content;
  after one refused `SET_GEOMETRY` it is not sent again. Each is logged
  once, and frames go on within the maximum the frontend holds, each with
  its own size in `video_refresh`.
- The game keeps its logical coordinate space, pointer mapping and the 2048
  logical limit. A shared GL context fills its output with the scene
  (`Projection::Stretch`), since the output already has the logical shape,
  rounded.
- Dependency set: as in 0099, with `libc` for `engine-libretro` on Linux and
  Android (already in every native graph).

## Consequences

- The handheld case goes from 14.6 to 59.8 fps with no setting changed,
  measured. A larger screen on ARM costs one video reinit at the first
  frame, a game that resizes past its maximum one more; RetroArch 1.7.4
  was seen doing both inside the call, and the game kept running.
- RetroArch 1.22.2 on desktop Linux, drawing through EGL, reports its
  window to the probe (960x540 for a 320x180 game at its default 3x).
- Under libretro, `RenderResolution::Logical` no longer guarantees the same
  pixels as other hosts on a small screen; `full` restores that.
- Rejected: the logical size by default (the measured 14.6 fps); guessing the
  screen from `GL_VIEWPORT`, the GPU's name or a probe of the frontend's
  framebuffer (none says what the screen shows); drawing at the full size
  and downsampling (36 fps measured); starting at the full size on ARM and
  shrinking (the frontend allocates the large texture first, on 245 MB).
