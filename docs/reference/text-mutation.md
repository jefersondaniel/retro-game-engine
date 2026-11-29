+++
title = "TextMutation"
+++

`TextMutation` updates selected properties of a retained text item. Use it for score strings, font changes or positioning without destroying and rebuilding the label every frame.

Content, font, size and layout-option changes invalidate layout as needed; unrelated properties remain unchanged. Use explicit clear operations for clips or color transforms. Text uses its own mutation type rather than sprite-scale or flip controls.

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

<!-- API: engine::TextMutation -->

## Continue

Related types: [Font](@/reference/font.md), [TextInit](@/reference/text-init.md), [TextOptions](@/reference/text-options.md), [BitmapFontData](@/reference/bitmap-font-data.md).

[Text and fonts](@/concepts/text-fonts.md) connects fonts to retained labels. [Add text and sound](@/tutorials/add-text-and-sound.md) builds a changing score display.
