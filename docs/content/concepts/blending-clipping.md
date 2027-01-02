+++
title = "Blend colors and clip drawings"
weight = 140
+++

Draw the same orange square four ways, then cut a rectangle in half and
move it. Use the [Paint listing](@/concepts/frame-images.md#complete-program)
as `src/lib.rs` in the [Quick Start](@/quick-start/_index.md) project.
Run `cargo run --features native`. No files to load. Compare the middle
row **before pressing Right** so each square has just one coat of color.

## Blend modes

A blend decides how an incoming pixel combines with the color underneath.
In `Course::new`, after the two crosses, Paint stretches one white pixel
into four squares. Each gets the same orange tint at half opacity.
Only the position and blend mode change.

<!-- BEGIN COMPILED: paint-blend -->

```rust
        let pixel = ctx
            .renderer
            .create_image(ImageData::rgba8(1, 1, vec![255; 4])?)?;
        let modes = [
            BlendMode::Alpha,
            BlendMode::Add,
            BlendMode::Subtract,
            BlendMode::Multiply,
        ];
        for (i, mode) in modes.into_iter().enumerate() {
            ctx.renderer.create_sprite(
                SpriteSource::Image(pixel),
                SpriteInit::new(layer)
                    .position(vec2(28.0 + 72.0 * i as f32, 68.0))
                    .scale(vec2(48.0, 48.0))
                    .color_mod(Color::rgba(1.0, 0.5, 0.0, 0.5))
                    .blend(mode),
            )?;
        }
```
<!-- END COMPILED: paint-blend -->

Read from left to right. The table gives the math for **one pass** over
gray (0.5, 0.5, 0.5). Each triple is red, green and blue on a scale from
zero to one. These are calculated values before rounding to display pixels.

| Mode | How to get the color | Result | Try it for |
| --- | --- | --- | --- |
| `Alpha` | Average orange and gray at this opacity | (0.75, 0.5, 0.25) | A translucent panel |
| `Add` | Add half the orange to gray | (1, 0.75, 0.5) | A glow |
| `Subtract` | Take half the orange away from gray | (0, 0.25, 0.5) | Removing warm light |
| `Multiply` | Multiply gray by orange, then mix halfway back to gray | (0.5, 0.375, 0.25) | A tinted shadow |

Why does subtracting orange leave blue? Orange here has no blue, so all
the background blue survives. Red falls to zero. Results stop at zero
and one. Adding more red to the second square can't make it any redder.

For a shadow that halves the background under an opaque shape, use
`BlendMode::alpha_src_dst_u8(0, 128)` for an approximate half. The first
weight controls the source, the second the background, and 255 means full
strength. Transparent pixels leave the background alone in these modes.
Watch out for [`BlendMode::None`](@/reference/blend-mode.md). It replaces
even the pixels where the sprite is transparent.

## Color effects, `color_mod` and `ColorTransform`

To change the source before blending, try setting the last number in
`Color::rgba` to 1.0 and restarting. The first square should now cover
the gray completely. To flash a single sprite, apply
`ColorTransform::flash(Color::WHITE)` with a sprite mutation, then
`clear_color_transform()` on a later frame. The [color transform](@/reference/color-transform.md)
applies grayscale and inversion first, multiplies by `color_mod`, then
adds the flash color and clamps the result. To fade the game picture, use
[the display tint](@/concepts/frame-images.md#why-the-squares-change-too).

## Clipping

A clip limits where pixels can land. Here is the last sprite in `new`.
It reuses the white pixel from the squares.

<!-- BEGIN COMPILED: paint-clip -->

```rust
        let stamp = ctx.renderer.create_sprite(
            SpriteSource::Image(pixel),
            SpriteInit::new(layer)
                .position(vec2(28.0, 136.0))
                .scale(vec2(48.0, 24.0))
                .clip(ItemClip::local_xywh(0.0, 0.0, 0.5, 1.0)?),
        )?;
```
<!-- END COMPILED: paint-clip -->

The arguments are left, top, width and height. **Local** units belong to
the original picture. Half of its one pixel becomes 24 units after scaling
by 48. The full height becomes 24. Look for a square below the first
blend. Tap Right to move it 40 units. The cut travels with the sprite.

Now replace the local clip with `ItemClip::screen_xywh(28.0, 136.0, 24.0, 24.0)?`
and restart. The opening stays fixed in logical screen coordinates. Tap
Right once. The new stamp falls outside the opening. The old print remains
because Paint keeps earlier frames. Press Enter to clear the trail and
return the stamp to the opening.

For a health bar, vary the local width with the fraction of health left.
Clip sizes must be positive and finite. At zero, hide the item with
`visible(false)`. Show it again and update the clip together when health
returns. Use `clear_clip()` to restore the full picture.

For a group, use `set_layer_clip` with `LayerClip::screen_xywh` for a fixed
window or `LayerClip::layer_xywh` for one that moves with the layer.
Only the overlap of item and layer clips survives. A rotated clip uses
the upright box around its corners, so extra pixels can show near the edges.

Next, [draw a mesh](@/concepts/meshes.md).
