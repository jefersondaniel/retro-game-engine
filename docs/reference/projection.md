+++
title = "Projection"
+++

`Projection` selects the policy for fitting logical content to physical pixels. It makes the choice between preserved aspect ratio, crisp integer enlargement and full-area stretching explicit in startup or runtime viewport configuration.

Projection does not change the game's logical positions or create a camera. Letterbox bars and output scaling also affect pointer mapping, which the host applies when building the next sampled input snapshot.

## Use it

The integer-scale constructor selects Projection::IntegerScale while supplying a logical size. Use the other ViewportConfig constructors for alternative fitting policies.

The checked example uses `use engine::prelude::*;`. Functions receiving
`FrameContext`, layers or handles run inside an initialized game callback; the
parameters identify setup supplied by the caller.

<!-- BEGIN COMPILED: reference-viewport -->

```rust
pub fn resize_logical(ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
    ctx.renderer
        .set_logical_viewport(ViewportConfig::integer_scale(uvec2(320, 180)))?;
    // Input was sampled before this callback; the next frame uses the new fit.
    Ok(())
}
```
<!-- END COMPILED: reference-viewport -->

<!-- API: engine::Projection -->

## Render resolution

`RenderResolution` has three values. `RenderResolution::Output`, the default,
rasterizes at the output's physical resolution, so rotated or scaled sprites
and TrueType text stay smooth on large screens.
`RenderResolution::Logical` (in `GameConfig::render_resolution`, or
`Renderer::set_render_resolution` at run time) renders each frame at the
logical size and scales it to the output, using nearest filtering by
default. Individual pixels can differ between renderers. Libretro uses
its own output size and quality options. Pair `Logical` with
`Projection::IntegerScale` for even pixels when the screen is large
enough for a whole-number scale.
`RenderResolution::LogicalCapped` also draws offscreen, but limits the image to
what the output shows, so a screen smaller than the logical size sets its size.
`PresentFilter` (`GameConfig::present_filter`,
`Renderer::set_present_filter`) chooses nearest or linear scaling of the image.
In a browser, with a logical render resolution and `Letterbox` or
`Stretch`, the canvas's backing store is
kept at about the logical size and the browser scales it onto the page, with
the canvas's `image-rendering` set from the filter (`pixelated` or `auto`);
a cleared frame that the image would only copy 1:1 is drawn straight onto the
canvas.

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

`ClearMode::Always`, the default, starts every frame from the clear color.
`ClearMode::Never` (`Renderer::set_clear_mode`) draws each frame over the one
before, for trails or pictures painted over several frames. Screens keep
nothing between frames, so those frames go into the offscreen image, which
the engine keeps. `Logical` and `LogicalCapped` have it anyway, except that
in a browser a cleared frame the image would only copy 1:1 goes straight to
the canvas. `Output` and libretro normally start from the clear color
when no earlier image was kept. Libretro can already have an image when
drawing larger and scaling down. `FrameImage::Kept`
(`Renderer::set_frame_image`) keeps cleared frames too. Set it before
drawing the frame you want to preserve. A new or resized image starts
without the old pixels.
`Renderer::repeat_frame` shows the last frame again instead of drawing it,
under either clear mode: for frames in which a game changed nothing, and for
frames it isn't ready to show yet. Only an image that holds the last frame
can show it again. Without one the host draws as usual. Use
`FrameImage::Kept` before the frame you need to preserve. In a browser,
a frame that went
straight to the canvas is shown again by the canvas itself, while the canvas
keeps its size and the page wasn't hidden; a present color or `Never` asked
on such a repeated frame shows once the repeats end.

<!-- API: engine::ClearMode -->

<!-- API: engine::FrameImage -->

## Present color

`Renderer::set_present_color` changes the whole picture as it is shown,
after every layer drew: each channel is multiplied, then added to, as a
screen-wide fade. It never changes the image itself, so a kept image shown
again with `PresentColor::identity()` looks as it was drawn. It is applied in
the copy that already brings the offscreen image to the screen, so it adds
no image or pass there: two uniforms the copy multiplies and adds with, under
the identity too. `Output` and libretro use an image, and a copy each frame,
while it is not the identity; back at the identity they draw straight to the
output again, and the image stays allocated.

<!-- API: engine::PresentColor -->

## Continue

Related types: [ViewportConfig](@/reference/viewport-config.md), [InvalidLogicalViewport](@/reference/invalid-logical-viewport.md), [Renderer](@/reference/renderer.md).

[Viewport and projection](@/concepts/viewport-projection.md) explains fitting and pointer mapping. [Logical Viewport](@/examples/logical-viewport.md) demonstrates runtime changes.
