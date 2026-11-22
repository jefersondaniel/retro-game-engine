# 0075. Repeated frames under both clear modes

- Status: Accepted
- Date: 2026-11-11
- Amended by: [0084](0084-the-web-host-lets-the-compositor-scale-a-logical-frame.md) (on the web, where frames go straight to the canvas, the canvas holds the last frame while its store keeps its size)

## Context

`Renderer::repeat_frame` ([0060](0060-clear-mode-keeps-the-frame-in-an-offscreen-image.md))
shows the last frame again. Hosts honoured it only under `ClearMode::Never`;
under `Always` they drew as usual, which shows the same picture when the
game changed nothing.

Games also have frames they aren't ready to show although something
changed: a new screen whose textures are still uploading, or whose text
waits for a font file still on its way. Engines keep the old picture until
the new one is ready: Godot's threaded resource loading lets the current
scene keep drawing until the next one has loaded, and Unity's
`allowSceneActivation = false` keeps the current scene until the loaded one
is activated. Here the game's screens are already changed when it finds it
must wait, so the picture to keep is the last one shown. Under `Always`, the request did
nothing, so the half-ready frame was drawn: text missing until the font
arrives, sprites drawn before their uploads finished.

Under `Always`, the offscreen image already holds the last frame whenever
the render resolution has one (`Logical`, and `LogicalCapped` on native
and web hosts) or `FrameImage::Kept` asks for it. The image remembers
whether it does (0060).

## Decision

- Hosts honour `repeat_frame` under either clear mode whenever their
  offscreen image holds the last frame. They draw none of the frame's
  layers, still draw its prewarm quads so uploads go on, and present the
  kept image, as 0060 describes for `Never`.
- Without such an image (`Output` and libretro under `Always` and
  `FrameImage::WhenNeeded`, or an image just made or resized) hosts draw
  as usual. A game that must not show a frame keeps an image with
  `FrameImage::Kept`.
- The request still lasts one render.

## Consequences

- A repeated `Always` frame costs less than before where there is an image:
  no clear and no layer draws, only the copy to the output.
- A game that changed something and asked for a repeat sees the change one
  frame later, when it stops asking. Before, it was shown at once under
  `Always`; a game that only repeats frames in which nothing changed sees
  the same picture as before.
- The guarantee depends on the image. `Output` and libretro give it only
  under `FrameImage::Kept`, which costs a copy per frame while it is set.
- The native retained-frame smoke checks it: `always-held` keeps the square
  where it was on `logical-capped` and under `FrameImage::Kept`, and draws
  it where it went on `output`.
