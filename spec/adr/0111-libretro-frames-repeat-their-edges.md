# 0111. Libretro frames repeat their right and top edges

- Status: Accepted
- Date: 2026-12-31
- Amends: [0100](0100-libretro-frames-no-larger-than-the-screen.md) and [0101](0101-libretro-frames-smaller-than-the-game-are-supersampled.md) (what is drawn beside the frame)

## Context

A libretro frontend hands an OpenGL core a framebuffer of its own size.
RetroArch's "gl" driver makes it square, a power of two on a side: 2048x2048 for
a 1280x720 frame. The frame lies at its bottom left, and the core's clear fills
all of it, which is the cheap way to start a frame on a tile-based GPU.

With "Bilinear Filtering" on, RetroArch samples between texels when it scales
the frame. Along the frame's right and top edges it then mixes in the texels past
them, which hold the clear color. A game whose clear color differs from its
backdrop gets a line of that color down the right side of the screen. It was
seen on a TV stick (Mali-450), and is there in RetroArch 1.22.2 on a desktop.

## Decision

- What draws into the frontend's framebuffer is drawn again one pixel to the
  right and one pixel up, clipped to the column and the row past the frame
  (`engine_gl::EdgeRepeat`). They hold what the frame's last column and row hold,
  whatever drew them.
- A frame presented from the scene image, such as a supersampled one (ADR 0101),
  repeats its last draw: two more quads. A frame drawn straight to the
  framebuffer repeats its draws, but for those whose clip stays off the edge.
- Always, as libretro doesn't tell a core whether the frontend smooths, nor how
  large it shows the frame. A frame shown at its own size has no line to remove,
  and a core that can read the screen's size (ADR 0100) could guess that. But the
  frontend's own viewport and aspect settings resize such a frame too, and the
  line would come back with them.
- `scripts/tests/libretro_frontend.py` hands out framebuffers sized as
  RetroArch's, and checks both edges on every capture.

## Considered and rejected

- **Drawing one more column and row of the scene.** A backdrop that ends with the
  game's screen ends there, and the line stays.
- **Clearing only the frame.** What lies past it is then undefined, and a clear
  of part of a framebuffer can make a tile-based GPU load the rest.
- **Copying the edge out of the frame.** Reading a frame being drawn makes a
  tile-based GPU finish it first.
- **Always drawing to an offscreen image first.** Two quads would do for every
  frame, but each would cost an image of its size and a copy.
- **Handing over a frame one pixel smaller.** It loses a column, and scales a
  frame of the screen's own size.

## Consequences

- A frame drawn straight to the framebuffer costs up to three times its draw
  calls, and a column and a row of pixels.
  In a heavy scene at 1280x720 on a TV stick (four Cortex-A53 at 1.2 GHz,
  Mali-450) that took 0.65 ms of CPU time and under 1% of the frame rate.
- `RenderStats::draw_calls` counts the repeated draws of a frame drawn straight
  to the framebuffer. As before, it leaves out what presenting a scene image
  draws.
- The repeated draws use each texture's last filter of the frame. Where one frame
  draws the same page with two filters, what is past an edge can be sampled with
  the other one. Beside a transparent texel that can let some of the clear color
  in.
- The pixel past the corner keeps the clear color. It has less than a quarter of
  the weight, over half a pixel of the frame each way, however large the frontend
  shows that; repeating it too would cost another round of draws.
- **What a frontend mixes in where its framebuffer ends is out of reach.** RetroArch
  built for desktop OpenGL takes black there, for every core: with smoothing on,
  the left and bottom edges are darker, and so are the right and top ones of a
  frame as large as the framebuffer. Built for OpenGL ES it repeats the edge.
- The CPU renderer's frames are uploaded by the frontend into a texture of its
  own, so this doesn't reach them.
