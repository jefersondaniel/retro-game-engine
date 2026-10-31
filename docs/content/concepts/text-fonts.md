+++
title = "Text And Fonts"
weight = 140
+++

## Fonts Are Assets, Text Is Retained State

Load a TTF font, create text once, and mutate its content later:

```rust
let font = ctx.assets.load_ttf("game/font.ttf");
let hud = ctx.renderer.create_layer(LayerConfig { priority: 100 })?;
let score = ctx.renderer.create_text(
    TextInit::new(font, hud)
        .text("Score: 0000")
        .font_size_px(24)
        .position(vec2(16.0, 16.0))
        .color(Color::rgb(1.0, 0.9, 0.4)),
)?;
```

The text item can exist while the font is loading and draws once glyph data is
available. Update the same item instead of loading the font or recreating text:

```rust
ctx.renderer.update_text(
    self.score_text,
    TextMutation::new().text(format!("Score: {:04}", self.score)),
)?;
```

Generated or embedded TTF bytes can use the synchronous constructor:

```rust
let font = ctx
    .renderer
    .create_ttf_font(TtfFontData::from_bytes(ttf_bytes)?)?;
```

Use this only when bytes are already in memory. Normal content should load
through `Assets` so parsing stays outside the game callback.

**Font collections.** A `.ttc` file packs several fonts (faces) into one,
for example a regular and a bold weight. `load_ttf` uses the first face; pick
another with `TtfFontData::from_collection`:

```rust
let regular = ctx.assets.load_ttf("fonts/ui.ttc");                  // face 0
let bold = ctx.renderer.create_ttf_font(TtfFontData::from_collection(ttc_bytes, 1)?)?; // face 1
```

`TextInit` defaults to an empty string, 16 logical pixels, z 0, position zero,
white, identity color transform, alpha blend, no clip, and default options.
Font size must be non-zero.

## Measuring Text

Laying out a menu, a speech box, or a centered title means knowing how big
the text is before deciding where to put it. `measure_text` answers that for
any string, without creating an item:

```rust
// Center "ROUND 1" on screen.
if let Some(size) = ctx.renderer.measure_text(font, 32, "ROUND 1")? {
    let screen = ctx.renderer.viewport().size.as_vec2();
    let position = (screen - size) / 2.0;
    ctx.renderer.update_text(self.title, TextMutation::new().position(position))?;
}
```

The size is in logical pixels: the widest line by the number of lines times
the line height. It is `None` while the font is still loading (or failed),
so try again on a later frame. It allocates nothing, so measuring every
frame is fine.

`text_size(item)` measures a text item that already exists, after its
wrapping and scale, for example to size a box drawn behind a label:

```rust
if let Some(size) = ctx.renderer.text_size(self.label)? {
    self.resize_panel(ctx, size + vec2(16.0, 8.0))?; // 8 px of padding around it
}
```

## Stretching Text

`scale` stretches a text item, independently on each axis, around its
position. Wrapping and alignment happen first, so the stretched block keeps
its layout:

```rust
// A wide "K.O." banner: twice as wide as tall.
ctx.renderer.create_text(
    TextInit::new(font, hud)
        .text("K.O.")
        .font_size_px(32)
        .scale(vec2(2.0, 1.0)),
)?;
```

`scale_uniform(s)` stretches both axes equally, and negative values mirror.
Glyphs are stretched, not redrawn at the new size: bitmap fonts stretch
exactly, pixel for pixel, while TrueType text gets soft when enlarged. For
big, crisp TrueType text, raise `font_size_px` instead.

## Layout Options

`TextOptions::default()` uses left alignment, no maximum width,
`TextSnap::Auto`, and nearest filtering.

```rust
let options = TextOptions::default()
    .align(TextAlign::Center)
    .max_width(320.0)
    .filter(TextureFilter::Nearest)
    .snap(TextSnap::Always);
```

Maximum width performs simple whitespace wrapping while explicit newlines start
new paragraphs. Alignment positions lines relative to the text position.
`TextSnap::Auto` currently behaves like `Always`, snapping final glyph origins
in physical output space for stable HUD text. Use `Never` for smoothly tweened
labels. Logical layout does not change when output scale/DPR changes.

Nearest filtering preserves hard pixel edges; linear filtering can suit scaled
anti-aliased TTF output. Test the choice at the actual output scale.

## TTF And Bitmap Fonts

TTF fonts are rasterized into reusable atlas pages. The host's physical output
scale can trigger sharper rerasterization while positions and font sizes remain
logical. Glyph creation and dirty page uploads are budgeted, so a large new
character set can appear over more than one render rather than blocking one
frame.

Legacy formats remain helper-owned. A parser converts them into validated
`BitmapFontData`, then game code calls `Renderer::create_bitmap_font`. Bitmap
fonts use their authored glyph/page metrics and can preserve indexed palette
colors or modulate by text color according to their color mode.

## Current Typography Boundary

The current TTF layout is one Unicode codepoint to one glyph with horizontal
kerning and simple whitespace wrapping. It does not provide complex shaping,
fallback fonts, locale-aware line breaking, rich text, LCD/subpixel rendering,
or MSDF text. Do not use it for scripts that require shaping without a helper or
future framework slice.

Unloading a font removes retained text that references it. Query font status or
error only when a UI needs to expose loading failure; ordinary pending text can
simply wait to draw.

**Next:** [Audio](/concepts/audio/) completes the main game-facing services.
Study [Text HUD](/examples/text-hud/) for TTF options. For bitmap content, write
a helper-owned loader that converts authored pages and metrics into validated
`BitmapFontData`; [Content-Driven Games](/advanced/content-driven-games/)
explains that translation boundary.
