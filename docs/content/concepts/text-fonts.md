+++
title = "Text And Fonts"
weight = 90
+++

## Two Kinds Of Font

Games draw text with one of two kinds of font:

| Kind | What it is | Pick it for |
|---|---|---|
| **TrueType** (`.ttf`, `.ttc`) | Letter outlines that can be drawn at any size | Menus, dialogue, anything with many sizes or languages |
| **Bitmap** | A picture with every letter drawn by an artist, plus a list of where each letter sits | Pixel-art games that want letters exactly as drawn |

Both are used the same way afterwards: you load the font once, create a
**text item** on a layer, and change its text when the game changes. A text
item stays on screen like a sprite until you destroy it.

## Showing Text

Load a font, create the text once, and change it later:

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
the line height. While the font is loading, `None` means try again on a
later frame. A failed font also gives `None`, so check
`ctx.renderer.font_error(font)?` before waiting. Reading the metrics
does not allocate.

`text_size(item)` measures a text item that already exists, after its
wrapping and scale, for example to size a box drawn behind a label:

```rust
if let Some(size) = ctx.renderer.text_size(self.label)? {
    self.resize_panel(ctx, size + vec2(16.0, 8.0))?; // 8 px of padding around it
}
```

**Placing text by its baseline.** A text item's position is the top of its
first line. Games that line text up by the baseline, the line letters stand
on, read the font's metrics:

```rust
// Put the baseline of "HELLO" at y = 200.
if let Some(metrics) = ctx.renderer.font_metrics(font, 24)? {
    let top = 200.0 - metrics.ascent;
    ctx.renderer.update_text(self.greeting, TextMutation::new().position(vec2(16.0, top)))?;
}
```

`ascent` is the distance from a line's top to its baseline, `descent` how far
the lowest letters go below it (negative, as TrueType fonts give it), and
`line_height` the distance between lines, all in logical pixels at that
size. For a bitmap font, the ascent is its glyph height at that size.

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

## Wrapping, Alignment, And Sharpness

`TextOptions` controls layout. Pass it with `.options(...)` on `TextInit` or
`TextMutation`:

```rust
// A dialogue box: wrap at 280 pixels, centered.
let dialogue = ctx.renderer.create_text(
    TextInit::new(font, hud)
        .text("The bridge is out. You will have to find another way across.")
        .position(vec2(160.0, 130.0))
        .options(TextOptions::default().max_width(280.0).align(TextAlign::Center)),
)?;
```

| Option | Default | What it does |
|---|---|---|
| `max_width(w)` | No limit | Wraps at spaces. A word wider than `w` can still overflow. `\n` always starts a new line. |
| `align(...)` | `Left` | `Left`: lines start at the position. `Center`: lines are centered on the position. `Right`: lines end at it. |
| `snap(...)` | `Auto` | `Always` and `Auto` keep still text crisp by placing letters on whole screen pixels. Use `Never` for text that slides smoothly, such as a title gliding in, and for text on a layer that a camera moves: snapped text makes its whole layer rebuild whenever the layer moves ([What a layer costs](@/concepts/layers-transforms.md#what-a-layer-costs)). |
| `filter(...)` | `Nearest` | `Linear` can smooth scaled text. Palette-lookup pages and the CPU renderer use nearest sampling. |

Font sizes and positions are in game pixels. On a large or high-resolution
screen the engine draws TrueType letters with more detail automatically, so
text stays sharp without any change to your layout.

## Bitmap Fonts

A bitmap font is a picture of every letter plus a list of where each letter
sits in it. The engine does not read a particular bitmap font file format,
because there are many; your code reads the font's files (for example
AngelCode BMFont `.fnt` files, which many tools export) and builds a
`BitmapFontData` from them, then calls `ctx.renderer.create_bitmap_font(data)`.
The result is a `Font` used exactly like a TrueType one.
[Advanced text](@/advanced/advanced-text.md) shows how to build one, how one
bitmap font can draw its letters in several palettes, and how to draw
TrueType letters with hard edges.

## What Text Can And Cannot Do

| Works | Does not work yet |
|---|---|
| Latin, Greek, and Cyrillic alphabets, Chinese, Japanese, and Korean characters | Scripts whose letters change shape by position: Arabic, Hebrew right-to-left text, Devanagari, Thai |
| Kerning (letter pairs fitted together) | Several fonts in one text item, bold or colored words inside a line |
| Wrapping at spaces, and fallback TrueType fonts for letters a font lacks (`TtfFontData::with_fallback`) | Letters no font has: they show the font's placeholder or blank space, and the engine logs a warning naming them |

A big new set of characters, such as a first screen of Japanese dialogue, can
take a frame or two to appear while the engine prepares the letters. Show it
first on a loading screen if it must appear instantly.

## Fonts That Load Or Fail

Text can be created before its font has loaded; it appears when the font is
ready. If the font file is missing, the text never appears and the engine
logs why. `ctx.renderer.font_status(font)?` and `font_error(font)?` let a
game check, for example to fall back to another font.
`ctx.renderer.unload_font(font)` frees a font and removes the text using it.

**Next:** [Audio](@/concepts/audio.md) adds sound effects and music. The
[Text HUD example](@/examples/text-hud.md) shows the text options live.
