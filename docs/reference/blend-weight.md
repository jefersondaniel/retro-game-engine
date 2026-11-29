+++
title = "BlendWeight"
+++

`BlendWeight` is one weight of a [`BlendMode::AlphaSrcDst`](@/reference/blend-mode.md) blend: how much of the sprite, or of the screen behind it, survives, from `0.0` to `1.0`. The weight is kept at full float precision, so content that counts weights in other units than 255ths, such as out of 256, keeps its exact values: the source is scaled in the shader, not rounded to a byte first.

Weights compare and hash by their value, so blend modes stay usable as batching keys: two items with the same weights can share a draw. A weight outside `0.0..=1.0`, or not finite, is refused when it is made.

## Use it

The helper draws a sprite with weights written out of 256, as a content format might store them.

The checked example uses `use engine::prelude::*;`. Functions receiving
`FrameContext`, layers or handles run inside an initialized game callback; the
parameters identify setup supplied by the caller.

<!-- BEGIN COMPILED: reference-blend-weight -->

```rust
/// A translucent draw whose weights count out of 256, as some content formats
/// write them: `208` and `48` stay exactly 0.8125 and 0.1875.
pub fn weighted_out_of_256(
    ctx: &mut FrameContext<'_>,
    item: ItemId,
    src: u16,
    dst: u16,
) -> anyhow::Result<()> {
    let weight = |value: u16| (f32::from(value) / 256.0).min(1.0);
    let blend = BlendMode::alpha_src_dst(weight(src), weight(dst))?;
    ctx.renderer
        .update_sprite(item, SpriteMutation::new().blend(blend))
}
```
<!-- END COMPILED: reference-blend-weight -->

<!-- API: engine::BlendWeight -->

## Continue

Related types: [BlendMode](@/reference/blend-mode.md), [Color](@/reference/color.md).

[Blend and clip](@/concepts/blending-clipping.md) explains the weighted blend's equation.
