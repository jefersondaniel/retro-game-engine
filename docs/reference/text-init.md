+++
title = "TextInit"
+++

`TextInit` describes a new retained label using a font and layer. Add text, font size, position and layout options before passing it to Renderer::create_text; the renderer owns the resulting ItemId.

The constructor takes font before layer and defaults to 16px text size. An empty string is valid, while zero font size is rejected on creation. Pending fonts can be assigned before installation, avoiding a separate polling loop for simple labels.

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

<!-- API: engine::TextInit -->

## Continue

Related types: [Font](/reference/font/), [TextMutation](/reference/text-mutation/), [TextOptions](/reference/text-options/), [BitmapFontData](/reference/bitmap-font-data/).

[Text and fonts](/concepts/text-fonts/) connects fonts to retained labels. [Add text and sound](/tutorials/add-text-and-sound/) builds a changing score display.
