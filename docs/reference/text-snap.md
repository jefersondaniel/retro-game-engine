+++
title = "TextSnap"
+++

`TextSnap` controls whether the renderer rounds each letter's
position to a whole pixel after moving the layer and projecting
the scene. Set it in [`TextOptions`](@/reference/text-options.md).
For a still score, start with `Auto`, currently the same as `Always`.

Choose `Never` to preserve fractional positions when a label travels
with the camera. Snapped letters can make a
[moving layer rebuild](@/concepts/layers-transforms.md#what-a-layer-costs).
`WhenMinified` snaps only when the scene is drawn smaller than the
logical viewport on at least one axis.

## Use it

With `use engine::prelude::*;`, pass `moving_label(font, layer)` to
`ctx.renderer.create_text` in `new`. Keep the ID to change x in
`frame`. Compare `Never` with `Always` while moving by half a pixel
at a time.

<!-- BEGIN COMPILED: moving-label -->

```rust
pub fn moving_label(font: Font, layer: LayerId) -> TextInit {
    let options = TextOptions::default()
        .snap(TextSnap::Never)
        .filter(TextureFilter::Linear);
    TextInit::new(font, layer)
        .text("Bonus")
        .position(vec2(12.5, 40.0))
        .options(options)
}
```
<!-- END COMPILED: moving-label -->

[Filtering](@/reference/texture-filter.md) controls how the letter
picture is sampled. The CPU renderer uses nearest sampling even
when the label requests `Linear`.

<!-- API: engine::TextSnap -->

## Continue

See the [Text HUD example](@/examples/text-hud.md) for a moving label.
