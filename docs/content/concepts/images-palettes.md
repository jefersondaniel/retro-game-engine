+++
title = "Recolor pictures with palettes"
weight = 60
+++

Give two players different colors while keeping one copy of their picture.
Start with the two crosses in [Paint](@/concepts/frame-images.md#complete-program).
Use that listing as `src/lib.rs` in the [Quick Start](@/quick-start/_index.md)
project and run `cargo run --features native`. You need no picture files.

## Images

For an ordinary picture each pixel can carry its own red, green, blue and
alpha values. Paint makes one white pixel that way with `ImageData::rgba8`
and stretches it into the [four squares](@/concepts/blending-clipping.md).
For a file loaded with `load_image`, check `image_status` and `image_error`
as in [loading assets](@/concepts/assets-loading.md). Dimensions can already
be available during `Installing`, before the image is `Ready`.

For the crosses, each pixel holds a **number** instead. A **palette** lists
the colors those numbers stand for. This lets you change just the arms
while leaving the center white.

<a id="palettes-recoloring-for-free"></a>

## Read the picture one row at a time

Here are the nine bytes in the order the renderer reads them.

| Row | Left | Middle | Right |
| --- | --- | --- | --- |
| Top | 0 | 1 | 0 |
| Middle | 1 | 2 | 1 |
| Bottom | 0 | 1 | 0 |

In `Course::new`, just after creating `layer`, make one indexed image.
Each trip through the loop pairs it with a palette and a rule for
transparency. The result is a **variant** that a sprite can draw.

<!-- BEGIN COMPILED: paint-palette -->

```rust
        let dots = IndexedImageData::new(3, 3, vec![0, 1, 0, 1, 2, 1, 0, 1, 0])?;
        let picture = ctx.renderer.create_indexed_image(dots)?;
        let blue = Color::rgb(0.1, 0.3, 1.0);
        let red = Color::rgb(1.0, 0.2, 0.1);
        for (x, ink) in [(100.0, blue), (184.0, red)] {
            let colors = Palette::from_colors(vec![Color::BLACK, ink, Color::WHITE])?;
            let variant =
                ctx.renderer
                    .palette_variant(picture, colors, MaskPolicy::Index0Transparent)?;
            ctx.renderer.create_sprite(
                SpriteSource::PaletteVariant(variant),
                SpriteInit::new(layer)
                    .position(vec2(x, 16.0))
                    .scale(vec2(12.0, 12.0)),
            )?;
        }
```
<!-- END COMPILED: paint-palette -->

Compare the corners, arms and centers. The corners use index 0.
`Index0Transparent` hides them even though the palette lists black.
Change the mask to `MaskPolicy::Opaque` and restart. Look for four black
corners on each cross. This rule honors each color's alpha, so a transparent
first color would still give you holes.

Now change the bottom row to `0, 2, 0`. Both crosses should gain a white
bottom arm. To change only the left cross, edit `blue` instead.

## Changing a palette later

Keep a variant handle and call `update_palette_variant` with a new palette
to change **every sprite using that handle**. Asking twice for the same
picture, colors and mask can return the same handle. Cloning a palette
shares its colors and won't give you independent flashes.

For a flash on just one player, make a separate white variant once.
Keep the player's item ID and original source. Use
[`SpriteMutation::source`](@/concepts/typed-mutations-diagnostics.md)
to switch that item to the white variant, then restore its original source.
Other variants sharing the old colors keep them.

## Where indexed images come from

Generate the numbers as above or have a [custom loader](@/advanced/custom-asset-pipelines.md)
return the indices and colors separately. Supply one byte per pixel in row
order. A palette needs 1 to 256 colors with finite channels. For this
picture, removing white makes variant creation fail. Index 2 needs a third
entry even when index 0 is masked.

### Loading many indexed images

For animation, build each palette once and clone it for successive frames.
If your decoder reuses a buffer, lend it through `IndexedImageView`.
`create_indexed_image_from_view` copies the bytes before returning.
Leave out `with_largest_index` unless you know the maximum. The engine
trusts that value. Too high can reject a valid palette. Too low can let a
short palette through and leave missing colors transparent.

## Freeing images

`unload_indexed_image` removes its variants too. Use
`unload_indexed_image_if_unused` to keep the picture while an item uses
a variant. See [resource lifetime](@/concepts/resource-lifetime.md) for
cleanup and [atlases](@/concepts/sprite-sheets-atlases.md) for grouping
many small pictures with `create_indexed_image_in`.

Next, [compare the four blends](@/concepts/blending-clipping.md).
