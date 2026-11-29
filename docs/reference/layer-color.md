+++
title = "LayerColor"
+++

`LayerColor` is a color effect on everything a layer draws, set with `Renderer::set_layer_color`. It multiplies each item's finished color and then adds to it, before the result clamps and blends. Changing it never rebuilds the layer, so it suits fades that run every frame.

Identity multiplies by white and adds nothing, and every layer starts there. Multiply and add values are signed and unclamped, and the add's alpha is not used. A layer color can also grey and invert what the layer draws: the sampled color is greyed on top of the item's own [ColorTransform](@/reference/color-transform.md) and inverted when either the item or the layer inverts, before the multiply and add. Greying, inverting or adding draws the layer with the color effects shader; a multiply alone keeps the plain one.

## Use it

Each constructor names an effect, and the builder methods set the two parts directly. Set a color on every layer to fade a whole screen; the clear color is separate.

The checked example uses `use engine::prelude::*;`. Functions receiving
`FrameContext`, layers or handles run inside an initialized game callback; the
parameters identify setup supplied by the caller.

<!-- BEGIN COMPILED: reference-layer-color -->

```rust
/// A screen fade: every layer moves toward one color with one small update per
/// layer. `amount` runs from zero, unchanged, to one, solid `color`.
pub fn fade_screen(
    ctx: &mut FrameContext<'_>,
    layers: &[LayerId],
    color: Color,
    amount: f32,
) -> anyhow::Result<()> {
    for layer in layers {
        ctx.renderer
            .set_layer_color(*layer, LayerColor::fade_to(color, amount))?;
    }
    Ok(())
}

/// Dim the world behind a menu, a blue tint brightened by a little red.
pub fn dim_world(ctx: &mut FrameContext<'_>, world: LayerId) -> anyhow::Result<()> {
    let dim = LayerColor::tint(Color::rgb(0.4, 0.4, 0.6)).add(Color::rgb(0.05, 0.0, 0.0));
    ctx.renderer.set_layer_color(world, dim)
}
```
<!-- END COMPILED: reference-layer-color -->

<!-- API: engine::LayerColor -->

## Continue

Related types: [Color](@/reference/color.md), [ColorTransform](@/reference/color-transform.md), [LayerId](@/reference/layer-id.md), [BlendMode](@/reference/blend-mode.md).

[Layers and transforms](@/concepts/layers-transforms.md#fading-a-layer) explains how a layer color works and when to choose it over drawing on top of the frame.
