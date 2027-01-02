+++
title = "The CPU renderer"
weight = 125
+++

The engine normally draws with OpenGL, on the graphics chip. It can also
draw the same game on the processor alone, with no graphics driver at all.
This page explains what that is for, how to turn it on, when it turns itself
on, and what looks different.

You do not change your game for it. It is chosen when the game starts, by
the person running it.

## What It Is For

- **A machine where OpenGL does not work.** A virtual machine or remote
  desktop without graphics acceleration, an old or broken driver, a libretro
  frontend whose video driver offers no OpenGL. Without the CPU renderer the
  game does not start there.
- **Trying a game for a device that has no graphics chip.** Some cheap HDMI
  game sticks have none. Running your game with the CPU renderer on your
  desktop shows the picture such a device will draw, before you put the
  game on one.
- **Comparing.** When something looks wrong, drawing the same frame the
  other way tells you whether the graphics driver is involved.

It is available on desktop (Linux, Windows, macOS) and in libretro cores.
Android, iOS and the browser always draw with OpenGL.

## Turn It On: Desktop

Pass `--renderer` when you start the game:

```bash
cargo run --features native -- --renderer software
```

or set the `RGE_RENDERER` environment variable, which the flag overrides:

```bash
RGE_RENDERER=software cargo run --features native
```

| Value | What draws |
|---|---|
| `auto` (the default) | OpenGL. If OpenGL cannot start, the CPU renderer |
| `opengl` | OpenGL. If it cannot start, the game stops with the error |
| `software` | The CPU renderer |

Any other value stops the game with a message naming these three, so a typo
never picks a renderer for you.

## Turn It On: Libretro

A core has an option, **Renderer**, in the frontend's core options (in
RetroArch: Quick Menu > Core Options): Auto, OpenGL or CPU. It is read when
content is loaded, so change it and load the game again.

Set to CPU, the core asks the frontend for no graphics context, so the
frontend's video driver does not matter. Like every core made with this
engine it needs a frontend that takes 32-bit frames (XRGB8888).

A frontend offers only these three values. A value that is none of them,
such as one saved by another version of your game, is read as Auto.

## When It Turns Itself On

Left on `auto`, the game first tries OpenGL exactly as it always has. The
CPU renderer takes over only when OpenGL is not there to use:

- on desktop, when no OpenGL context can be created for the window, or the
  one created does not have what the engine needs;
- in a libretro core, when the frontend refuses every OpenGL context the
  core asks for. RetroArch under a video driver that is not OpenGL, such as
  `vulkan`, does one of two things. If it may switch drivers for a core
  (`driver_switch_enable = "true"` in its configuration), it switches to
  OpenGL and the core draws with OpenGL. If it may not, it refuses, and the
  core draws on the CPU.

The game tells the person this happened, because the CPU renderer is slower
and nothing else would explain it: on desktop the window's title ends in
"(CPU renderer)" and the reason is printed to standard error; in RetroArch a
message appears on screen. A renderer you chose yourself is not announced.

An OpenGL error that is not "OpenGL is missing" still stops the game. The
fallback is for machines without OpenGL, not a way to hide a defect.

When you test, name the renderer. A test left on `auto` passes on a machine
whose OpenGL is broken without ever drawing a frame with OpenGL.

## What Looks Different

The CPU renderer draws the same scene in the same order: every blend mode,
color transform, palette, clip, mesh, [kept frame and present
color](@/concepts/viewport-projection.md). On the engine's own test scenes most
captured frames are identical, byte for byte, to OpenGL's. The differences:

| What | OpenGL | CPU renderer |
|---|---|---|
| `TextureFilter::Linear` | Smooths a scaled or rotated image | Shows the nearest pixel, as `Nearest` does |
| `PresentFilter::Linear` | Smooths the picture when it is scaled to the window | Scales with the nearest pixel |
| Edges of rotated and scaled sprites, and of meshes | The graphics chip's rule | The same rule computed exactly; a pixel on an edge can differ |
| The largest image and the largest viewport | What the graphics chip allows | 4096 pixels a side. A libretro core's viewport is limited to 2048 with either renderer |
| A window larger than 4096 pixels a side under `RenderResolution::Output` | Drawn at the window's size | Drawn at 4096 on the longer side and scaled up |

If your game depends on linear filtering to look right, check it once with
`--renderer software`.

`ctx.render_stats` counts differently. On OpenGL `draw_calls` and `batches`
are what was sent to the graphics chip. The CPU renderer has neither: it
puts in both the number of sprites and meshes it drew this frame, which on a
frame where nothing changed is zero. It also counts sprites that are off the
screen under `culled_items`, where OpenGL can count them among
`primitive_counts`. Do not write game logic that waits for a number of draw
calls.

[Record a slow frame](@/advanced/diagnose-performance.md) on a native host
and compare render time at two resolutions. Keep the scene and window
size fixed. Include drawing buffers in your [memory budget](@/advanced/memory.md).

## How Fast It Is

It depends mostly on how many pixels your game draws, less on how many
sprites. On a 2023 laptop processor the engine's benchmark scenes that
cover the screen take about one millisecond a frame at 1280x720 on one core,
and the renderer uses a second core when there is one. That is many times
what a graphics chip needs for the same frame, and a slower processor needs
more. A picture that did not change is not drawn again.

Two settings decide how many pixels there are:

- [`RenderResolution`](@/concepts/viewport-projection.md). Under `Output`, the
  default, the picture is drawn at the window's size, so a 640x360 game in
  a 4K window draws 36 times the pixels it would under `Logical`. Under
  `Logical` it is drawn at your game's size and scaled, which is also what
  a libretro core does unless its core option "Output size" caps it. The
  core option "Output quality" does not apply: the CPU renderer draws the
  frame's pixels only.
- The window's size. Resizing the window smaller makes `Output` cheaper.

On x86-64 the renderer uses AVX2 when the processor has it (those since
about 2013) and SSE2 otherwise; it checks when the game starts. You build
your game the usual way: no flag turns this on, and the same program runs on
both.

## When It Does Not Start

| Symptom | Check |
|---|---|
| "RGE_RENDERER is ...; it takes auto, opengl or software" | The value is misspelled; it is lower case |
| "OpenGL could not start ..., and neither could the CPU renderer" | There is no display at all: run inside a graphical session |
| The title says "(CPU renderer)" and you expected OpenGL | Standard error has the reason OpenGL gave. Start with `--renderer opengl` to stop there with the full error |
| A libretro core is slow and a message said "drawing on the CPU" | The frontend gave the core no OpenGL context: in RetroArch choose the `gl` video driver (Settings > Drivers > Video) |
