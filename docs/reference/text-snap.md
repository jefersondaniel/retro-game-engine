+++
title = "TextSnap"
+++

`TextSnap` decides whether final glyph origins align to physical pixels. It operates after text positioning, layer transforms and viewport projection, so it can keep HUD text crisp even when logical and physical resolutions differ.

Auto currently behaves like Always. Never preserves fractional origins for smooth movement. WhenMinified snaps like Always only while the scene is drawn with fewer pixels than the logical viewport, and keeps exact positions like Never otherwise. This is distinct from texture filtering: a linearly filtered label can still be snapped, and nearest sampling does not by itself snap a moving label.

## Use it

Create a label with a pending TTF handle, then update its string. The example uses the actual font-first TextInit constructor.

The checked example uses `use engine::prelude::*;`. Functions receiving
`FrameContext`, layers or handles run inside an initialized game callback; the
parameters identify setup supplied by the caller.

<!-- BEGIN COMPILED: reference-text -->

```rust
pub struct LabelResources {
    pub font: Font,
    pub item: ItemId,
}
pub fn label(ctx: &mut FrameContext<'_>, layer: LayerId) -> anyhow::Result<LabelResources> {
    let font = ctx.assets.load_ttf("game/hud.ttf");
    let options = TextOptions::default()
        .align(TextAlign::Left)
        .snap(TextSnap::Always)
        .filter(TextureFilter::Nearest);
    let item = ctx.renderer.create_text(
        TextInit::new(font, layer)
            .text("Score: 0")
            .font_size_px(16)
            .position(vec2(8.0, 8.0))
            .options(options),
    )?;
    ctx.renderer
        .update_text(item, TextMutation::new().text("Score: 1"))?;
    Ok(LabelResources { font, item })
}
```
<!-- END COMPILED: reference-text -->

<!-- API: engine::TextSnap -->

## Continue

Related types: [TextOptions](@/reference/text-options.md), [TextureFilter](@/reference/texture-filter.md), [ViewportConfig](@/reference/viewport-config.md).

[Text and fonts](@/concepts/text-fonts.md) connects fonts to retained labels. [Add text and sound](@/tutorials/add-text-and-sound.md) builds a changing score display.
