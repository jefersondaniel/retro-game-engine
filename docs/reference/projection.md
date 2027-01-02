+++
title = "Projection"
+++

Choose a `Projection` to fit the game area into the space the host gives
it. The choice changes where game coordinates land on the screen.
It leaves the camera and the positions of your objects alone.

## Compare three fits {#use-it}

For a 320 × 180 game in an 800 × 600 output, the fit calculation gives
these sizes in physical pixels.

| Projection | Picture | Unused space |
| --- | --- | --- |
| `Letterbox` (default) | 800 × 450 at 2.5× | 75 above and below |
| `IntegerScale` | 640 × 360 at 2× | 80 on each side and 120 above and below |
| `Stretch` | 800 × 600 | None. A circle becomes taller than it is wide. |

`IntegerScale` uses the largest whole multiplier that fits. If even 1×
is too large, it falls back to the letterbox calculation.

Import `engine::prelude::*` and pass your settings to `choose_fit` before
returning them from `Game::config`. To change the fit during play, use
[ViewportConfig](@/reference/viewport-config.md).

<!-- BEGIN COMPILED: choose-fit -->

```rust
pub fn choose_fit(config: &mut GameConfig) {
    config.internal_resolution = uvec2(320, 180);
    config.projection = Projection::IntegerScale;
}
```
<!-- END COMPILED: choose-fit -->

<!-- API: engine::Projection -->

## Render resolution

Projection sets the space the picture occupies. `RenderResolution`
chooses how many pixels the renderer draws to fill that space.
Set `GameConfig::render_resolution` at startup or call
`Renderer::set_render_resolution` during play.

- `Output` (default) draws at the output resolution. Rotated sprites and
  text can use the extra pixels on a large screen.
- `Logical` draws at the game's size and scales the image for display.
  Pair it with `IntegerScale` for evenly sized pixels when the output is
  large enough.
- `LogicalCapped` also draws into an image, but limits its size to the
  space the picture occupies on a smaller output.

`PresentFilter` chooses nearest (default) or linear filtering when scaling
the image. Set `GameConfig::present_filter` or call
`Renderer::set_present_filter`. Individual pixels can differ between
renderers. Libretro has its own output size and quality options.

In a browser, `Logical` and `LogicalCapped` limit the picture to the
game's logical size with `Stretch` or `Letterbox`. With `Stretch`, the
picture fills the canvas. With `Letterbox`, the canvas keeps the output's
shape, so its pixel count includes the bars. For a 320 × 180 game on a
390 × 844 output, the canvas holds 320 × 693 pixels, nearly four times
as many as the picture alone.

The browser scales the canvas onto the page using `pixelated` or `auto` according to
the filter. When a cleared frame would only need a 1:1 copy, the engine
can draw it straight onto the canvas.

Call this helper from `Game::frame` to switch resolution. It leaves the
projection and filter alone.

<!-- BEGIN COMPILED: reference-render-resolution -->

```rust
/// A display option: chunky pixels at the game's resolution, or smooth
/// rotation and scaling at the screen's.
pub fn set_pixel_perfect(ctx: &mut FrameContext<'_>, pixel_perfect: bool) {
    ctx.renderer.set_render_resolution(if pixel_perfect {
        RenderResolution::Logical
    } else {
        RenderResolution::Output
    });
}
```
<!-- END COMPILED: reference-render-resolution -->

<!-- API: engine::RenderResolution -->

<!-- API: engine::PresentFilter -->

## Clear mode

`ClearMode::Always` starts each frame with the clear color by default.
For trails or a picture painted over several frames, use
`Renderer::set_clear_mode` with `ClearMode::Never`. The renderer keeps
an image to draw over. A new or resized image has no old pixels.

To keep a particular frame even when clearing, set
`Renderer::set_frame_image` to `FrameImage::Kept` **before** drawing
that frame. Otherwise, switching to `Never` can start with the clear
color. This is common with `Output`. Libretro may already have an image
if it drew at a larger size and scaled down. Logical resolutions usually
keep an image, except for the direct browser path described above.

`Renderer::repeat_frame` asks to show the last picture for one more
render. Without a saved picture, the host draws as usual. With the
default `Output` and `FrameImage::WhenNeeded` settings, the browser
clears and redraws even if the canvas stays visible at the same size.
If an unfinished frame must stay hidden, set `FrameImage::Kept` before
drawing the frame you want to repeat.

With `Logical` or `LogicalCapped`, the browser can also repeat a frame
drawn directly to the canvas with the identity present color. The canvas
must keep its size and the page must stay visible. Changes to the present
color or a switch to `Never` during such repeats take effect when drawing
resumes.

<!-- API: engine::ClearMode -->

<!-- API: engine::FrameImage -->

## Present color

Use `Renderer::set_present_color` for a fade across all layers. At
presentation the renderer multiplies each color channel and then adds
an offset. The stored pixels stay unchanged. Repeat a kept image with
`PresentColor::identity()` to restore its original colors.

When the renderer already copies an image to the screen, it applies
the color in that pass. With `Output` or libretro, a nonidentity color
requires an image and a copy each frame. Returning to the identity
allows direct drawing again. The image stays allocated.

<!-- API: engine::PresentColor -->

## Continue

Related types: [ViewportConfig](@/reference/viewport-config.md), [InvalidLogicalViewport](@/reference/invalid-logical-viewport.md), [Renderer](@/reference/renderer.md).

[Viewport and projection](@/concepts/viewport-projection.md) explains fitting and pointer mapping. [Logical Viewport](@/examples/logical-viewport.md) demonstrates runtime changes.
