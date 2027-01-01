+++
title = "Screen Size And Scaling"
weight = 130
+++

## A Fixed-Size Game Screen

Your game draws on a virtual screen of a fixed size that you choose, for
example 320 x 180 pixels. Every position, size, and font size in your game
uses that screen's pixels. The engine then scales the whole picture to fit
whatever it runs on: a small window, a 4K monitor, a phone held sideways.
Your game never needs to know the real window size.

```rust
fn config() -> GameConfig {
    GameConfig {
        internal_resolution: uvec2(320, 180), // the game screen; default 640 x 480
        projection: Projection::IntegerScale, // how it fills the window
        ..GameConfig::default()
    }
}
```

## Choosing The Resolution

Pick a size with the shape (aspect ratio) of the screens you target, small
enough for your art:

| Resolution | Shape | Scales evenly to | Good for |
|---|---|---|---|
| 320 x 180 | 16:9 | 1280 x 720 (4x), 1920 x 1080 (6x), 4K (12x) | Chunky pixel art |
| 384 x 216 | 16:9 | 1920 x 1080 (5x), 4K (10x) | Pixel art with a bit more room |
| 640 x 360 | 16:9 | 1280 x 720 (2x), 1920 x 1080 (3x), 4K (6x) | Detailed pixel art, larger sprites |
| 320 x 240 | 4:3 | 640 x 480, 960 x 720 | A classic console look |

Pixel art looks best when the scale is a whole number. At 2x, every pixel of
your art covers two screen pixels along each axis. At 1.5x with nearest
sampling, some columns cover two pixels and some cover one,
so lines that should be equally thick are not, and moving sprites can shimmer.
To find the scale, divide the screen's width and height by your game's: the
smaller result is the one used. If your game is mainly for one device, choose a
size that divides its screen evenly.

On a screen of a different shape, such as a tall phone or an ultrawide
monitor, the projection below decides what fills the rest.

## Choosing How It Fills The Window

| `Projection` | What you see | Pick it when |
|---|---|---|
| `Letterbox` (default) | The game as large as fits, keeping its shape; bars fill the rest | Most games |
| `IntegerScale` | The game at a whole multiple (2x, 3x, …) of its size, centered; wider bars | Pixel art: every game pixel becomes the same number of screen pixels, so none look uneven |
| `Stretch` | Fills the whole window, distorting the shape | Rarely; only when every pixel of window must be used |

`IntegerScale` falls back to `Letterbox` when the window is smaller than the
game screen. The bars show the clear color (`ctx.renderer.set_clear_color`).

## Choose A Render Resolution

Projection decides where the scene lands on the screen. Render resolution
decides how finely it is drawn there. `GameConfig::render_resolution` takes a
`RenderResolution`:

| Value | What you see |
|---|---|
| `RenderResolution::Output` **(default)** | Drawn at the host's output resolution. Rotated sprites, scaled sprites and TrueType text can use the extra pixels on a large screen. |
| `RenderResolution::Logical` | Drawn at `internal_resolution` first, then scaled to the output. Nearest filtering is the default. This gives a low-resolution look. Renderer and host differences can still change individual pixels. |
| `RenderResolution::LogicalCapped` | Like `Logical`, with the drawing size limited to what the output shows. This saves work when the output is smaller than the game. |

Pick `LogicalCapped` when low-end devices matter, `Logical` for a strict pixel-art look and `Output` (or leave the field
out) for smooth motion and text. Pair `Logical` with
`Projection::IntegerScale`, so every game pixel becomes the same number of
screen pixels:

```rust
fn config() -> GameConfig {
    GameConfig {
        internal_resolution: uvec2(320, 180),
        projection: Projection::IntegerScale,
        render_resolution: RenderResolution::Logical,
        ..GameConfig::default()
    }
}
```

`GameConfig::present_filter` chooses how the image is scaled onto the screen:
`PresentFilter::Nearest` (the default) keeps hard pixels. `PresentFilter::Linear`
softens the joins at fractional scales where supported. The CPU renderer
uses nearest sampling. In a browser, with a logical render resolution
and `Letterbox` or `Stretch`, the canvas is kept near the logical size
and the browser does the last scaling, nearest (`image-rendering: pixelated`) or smooth as the
filter says, which costs a weak GPU far less than filling a canvas the size
of the screen. `IntegerScale` keeps the engine's own scaling.

It can also be a display option. `ctx.renderer.render_resolution()` reads the
current value, and `ctx.renderer.set_render_resolution(..)` switches from the
next rendered frame. Libretro ignores the setting. Its
[Output size](@/advanced/libretro.md#output-size) option chooses the frame
given to the frontend. For a smaller frame, the default GPU quality can
draw at up to 1.5 times the frame's width and height, capped at the game
resolution, then scale down. The CPU renderer draws at the frame's size.

## Drawing Over The Last Frame

Every frame starts from the clear color. To leave trails, or to paint a
picture over several frames, call
`ctx.renderer.set_clear_mode(ClearMode::Never)`: from the next frame on, each
frame draws over the one before. `ClearMode::Always` goes back to clearing.

A screen keeps nothing between frames on any host, so `Never` frames are drawn
into the render resolution's offscreen image, which the engine keeps.
`Logical` and `LogicalCapped` have that image anyway, so stopping clearing
costs no extra pass, and on native hosts the first `Never` frame draws over
the frame before it. In a browser, a cleared frame that the image would only
copy 1:1 can go straight to the canvas instead. With `Output`, and on
libretro when drawing at the frame's own size, cleared frames normally
go straight to the screen. Without a kept image the first `Never` frame
starts from the clear color. Libretro can already have an image when it
draws larger and scales down. To keep earlier frames explicitly,
call `ctx.renderer.set_frame_image(FrameImage::Kept)` before they are drawn;
it costs the same copy while it is set. On phone GPUs, a frame that isn't
cleared also reads the old pixels back in, so leave clearing on unless the
game needs it.

A host can draw at the display's refresh rate. If a game's picture builds up
from frame to frame, a translucent sprite would build up faster on a faster
display. A game whose simulation runs at a fixed rate calls
`ctx.renderer.repeat_frame()` on a frame where it advanced nothing: the frame
before is shown again, not drawn over again. Uploads still go on during it.
A game also calls it on a frame it isn't ready to show, such as a new screen
whose text waits for a font still downloading. The host can repeat a
frame only while it still has that image. `Logical` and `LogicalCapped`
normally keep one on native hosts. A browser can reuse an unchanged
canvas while the page stays visible. A new or resized image has no
previous frame to show. If showing the changed scene would be wrong,
set `FrameImage::Kept` before drawing the frame you want to keep.

`ctx.renderer.set_present_color(..)` changes the whole picture as it is
shown, a screen-wide fade or flash on top of what the layers drew. It changes
only the copy to the screen, never the kept image, so going back to
`PresentColor::identity()` shows the picture as it was drawn.

## Changing The Game Screen While Running

A settings menu can switch the game screen's size or projection, for
example a "pixel perfect" option, or a zoom setting that shows more of the
level:

```rust
// Show twice as much of the level, at the same art size.
ctx.renderer.set_logical_viewport(ViewportConfig::letterbox(uvec2(640, 360)))?;

// Or keep the size and switch to whole-number scaling.
ctx.renderer.set_logical_viewport(ViewportConfig::integer_scale(uvec2(320, 180)))?;
```

The new size applies to drawing at once; mouse and touch positions use it from
the next frame. A size of zero, or one larger than
`ctx.renderer.max_logical_viewport_size()`, is refused and the old size
stays.

Changing the game screen does not resize the window. A desktop game can ask
for a window size with `engine::HostEffect::RequestOutputSize`, which other
platforms ignore.

## Mouse And Touch Positions

`ctx.input.pointer().position()` is already in game-screen pixels, whatever
the window size or scaling: a click on a sprite at `(100, 50)` reads as
`(100, 50)`. Over the bars, outside the game screen, it is `None`.
[Input](@/concepts/input.md#system-pointer-and-text) has the details.

**Next:** [Blending, clipping, color effects](@/concepts/blending-clipping.md)
adds glows, shadows, and flashes. The [Logical Viewport example](@/examples/logical-viewport.md)
switches projections live with `V`.
