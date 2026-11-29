+++
title = "GrayscaleWeights"
+++

`GrayscaleWeights` decides how a `ColorTransform` desaturation weighs red, green and blue into gray. The default is Rec.601 luma; palette-style effects authored for other content often use their own weights.

Custom weights are finite, non-negative, and sum to one, so white stays white. Weights are per item and travel with the color transform, so changing them every frame costs no texture upload.

## Use it

The helper builds a palette-style flash, `(color + add) * mul`, as `color_mod = mul` with an add of `add * mul`, half-desaturated with custom gray weights, and draws a shadow sprite with a weighted blend that only darkens its visible pixels.

The checked example uses `use engine::prelude::*;`. Functions receiving
`FrameContext`, layers or handles run inside an initialized game callback; the
parameters identify setup supplied by the caller.

<!-- BEGIN COMPILED: reference-palette-effect -->

```rust
/// A palette-style flash, `(color + add) * mul` over a half-gray sprite, and a
/// translucent shadow that darkens only the shadow's visible pixels.
pub fn hit_flash(ctx: &mut FrameContext<'_>, item: ItemId, shadow: ItemId) -> anyhow::Result<()> {
    let (add, mul) = (Color::rgb(0.25, 0.0, 0.0), 1.5);
    let gray = GrayscaleWeights::new(0.3125, 0.4375, 0.25)?;
    ctx.renderer.update_sprite(
        item,
        SpriteMutation::new()
            .color_mod(Color::rgb(mul, mul, mul))
            .color_transform(
                ColorTransform::identity()
                    .add(Color::rgb(add.r * mul, add.g * mul, add.b * mul))
                    .desaturate(0.5)
                    .with_grayscale_weights(gray),
            ),
    )?;
    ctx.renderer.update_sprite(
        shadow,
        SpriteMutation::new().blend(BlendMode::alpha_src_dst_u8(0, 160)),
    )
}
```
<!-- END COMPILED: reference-palette-effect -->

<!-- API: engine::GrayscaleWeights -->

## Continue

Related types: [ColorTransform](@/reference/color-transform.md), [Color](@/reference/color.md), [BlendMode](@/reference/blend-mode.md).

[Blend and clip](@/concepts/blending-clipping.md) explains the color transform order and composition.
