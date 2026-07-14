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

`TextInit` defaults to an empty string, 16 logical pixels, z 0, position zero,
white, identity color transform, alpha blend, no clip, and default options.
Font size must be non-zero.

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
