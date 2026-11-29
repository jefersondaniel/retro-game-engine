+++
title = "AlphaMode"
+++

`AlphaMode` says how a full-color image's red, green and blue relate to its
alpha. `Straight` colors are what PNG files and most pictures hold: a pixel's
color as seen, whatever its alpha. `Premultiplied` colors are already
multiplied by their alpha, so a fully transparent pixel is all zero.
`ImageData::rgba8` makes straight pixels and `ImageData::premultiplied_rgba8`
premultiplied ones; `BitmapFontPageData::rgba` and
`BitmapFontPageData::premultiplied_rgba` do the same for bitmap font pages.

The renderer blends premultiplied color in every case: it multiplies straight
colors by their alpha as it draws, and draws premultiplied ones as they are.
So a blend mode, a tint or a color transform gives the same result for an
image of either kind. What differs is sampling between pixels. A
`TextureFilter::Linear` sample of premultiplied pixels weighs each pixel's
color by its alpha, so a transparent pixel adds nothing; a sample of straight
pixels mixes in whatever color a transparent pixel holds, and a dark or
colored fringe shows around a smoothly scaled sprite. Godot's premultiplied
alpha, Bevy's `AlphaMode::Premultiplied` and SDL's premultiplied blend modes
are the same idea.

The engine never converts pixels between the two: the game multiplies, once,
when it loads them, rounding as its pictures expect.

## Use it

The function premultiplies decoded pixels, rounding down, and creates an image
that sprites sample linearly.

The checked example uses `use engine::prelude::*;`. Functions receiving
`FrameContext`, layers or handles run inside an initialized game callback; the
parameters identify setup supplied by the caller.

<!-- BEGIN COMPILED: reference-alpha-mode -->

```rust
/// A smoothly scaled sprite from straight RGBA pixels: their colors are
/// multiplied by alpha once, here, so linear sampling never mixes in the
/// color a transparent pixel holds.
pub fn smooth_sprite_image(
    ctx: &mut FrameContext<'_>,
    width: u32,
    height: u32,
    mut rgba: Vec<u8>,
) -> anyhow::Result<Image> {
    for pixel in rgba.chunks_exact_mut(4) {
        let alpha = u16::from(pixel[3]);
        for channel in &mut pixel[..3] {
            // Rounded down; round as the pictures' source expects.
            *channel = (u16::from(*channel) * alpha / 255) as u8;
        }
    }
    let data =
        ImageData::premultiplied_rgba8(width, height, rgba)?.with_filter(TextureFilter::Linear);
    assert_eq!(data.alpha_mode(), AlphaMode::Premultiplied);
    ctx.renderer.create_image(data)
}
```
<!-- END COMPILED: reference-alpha-mode -->

<!-- API: engine::AlphaMode -->

## Continue

Related types: [ImageData](@/reference/image-data.md), [TextureFilter](@/reference/texture-filter.md), [BitmapFontPageData](@/reference/bitmap-font-page-data.md), [BlendMode](@/reference/blend-mode.md).
