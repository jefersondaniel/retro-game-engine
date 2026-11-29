+++
title = "Advanced Text"
weight = 70
+++

## What This Page Adds

[Text and fonts](@/concepts/text-fonts.md) covers showing, measuring, and
laying out text. This page covers using an artist's pixel font, how
TrueType text stays sharp, and what to expect from large character sets.

| Font kind | Best for | How letters are drawn |
|---|---|---|
| TrueType | Menus, dialogue, many sizes, many languages | The engine draws each letter from its outline, at the size needed |
| Bitmap | Pixel-art games with letters drawn by an artist | Copied exactly from the font's picture |

## Bitmap Fonts

A bitmap font is two things: a picture holding every letter, and a
description saying where each letter is in the picture and how far to move
before the next one. The most common description format is AngelCode BMFont
(`.fnt`), which many font tools export. One line per letter looks like:

```text
char id=65 x=0 y=0 width=8 height=8 xoffset=0 yoffset=0 xadvance=8 page=0
```

The engine does not read `.fnt` itself (formats vary too much). Your code
reads the description and the picture, then builds a `BitmapFontData`. Each
`.fnt` field has a matching builder call:

| `.fnt` field | Builder call |
|---|---|
| `id` (the character code) | `BitmapGlyph::new(char)` |
| `x`, `y`, `width`, `height` | `.source_rect(BitmapGlyphRect::xywh(x, y, w, h)?)` |
| `xoffset`, `yoffset` | `.offset_px(vec2(x, y))` |
| `xadvance` | `.advance_px(a)` |
| `page` | `.page(BitmapFontPageId::new(page))` |
| `lineHeight` (in the `common` line) | `BitmapFontMetrics::native_glyph_height_px(...)` and `.line_gap_px(...)` |

A font with one 128 x 128 page and the letter A:

```rust
// `page_pixels`: the font picture's RGBA bytes, decoded from its PNG (for
// example with the `png` crate, or inside your own loader).
let page_id = BitmapFontPageId::new(0);
let page = BitmapFontPageData::rgba(page_id, uvec2(128, 128), page_pixels)?;

let data = BitmapFontData::builder(
    BitmapFontMetrics::native_glyph_height_px(8).line_gap_px(2.0),
)
.default_advance_px(8.0) // for characters the font lacks
.space_advance_px(4.0)
.page(page)
.glyph(
    BitmapGlyph::new('A')
        .page(page_id)
        .source_rect(BitmapGlyphRect::xywh(0, 0, 8, 8)?)
        .advance_px(8.0),
)
// ... one .glyph(...) per character line in the .fnt file
.build()?;

let font = ctx.renderer.create_bitmap_font(data)?;
```

`build` checks the font: missing pages, rectangles outside the picture,
duplicate characters. The resulting `Font` works exactly like a TrueType
one, and `font_size_px` scales it: at its native height it is pixel-exact.

Each font page must fit the device's maximum texture size
(`ctx.renderer.max_texture_size()`, often 4096 or 2048 on older phones).
Unlike ordinary images, font pages are not cut into tiles:
`create_bitmap_font` returns an error for a page that is too large. Font
tools can export several smaller pages instead of one big one; pages of
1024 x 1024 or less work everywhere.

Indexed (palette) font pictures are supported too, in two ways:

- `BitmapFontColorMode::preserve_palette(mask)` turns the picture into colors
  once, with its palette. Text draws the artist's colors, and the text color
  tints them.
- `BitmapFontColorMode::palette_lookup(mask)` keeps the picture's palette
  indices and colors them as it draws, like a palette variant of a sprite.
  The page's palette is the default, and each text item can choose another
  with `.palette(...)`. Use it when one set of letters comes in several color
  sets: one font holds them all, and text in different sets still draws
  together.

```rust
// One font, letters drawn in white and in gold.
let page = BitmapFontPageData::indexed(
    page_id,
    uvec2(width, height),
    indices,
    white_palette,
    BitmapFontColorMode::palette_lookup(MaskPolicy::Index0Transparent),
)?;
// ... build `data` with this page and its glyphs, as above ...
let font = ctx.renderer.create_bitmap_font(data)?;
let name = ctx.renderer.create_text(TextInit::new(font, hud).text("PLAYER 1"))?;
let score = ctx.renderer.create_text(
    TextInit::new(font, hud).text("1000").palette(gold_palette),
)?;
// Back to the font's own palette later:
ctx.renderer.update_text(score, TextMutation::new().clear_palette())?;
```

A text palette must have a color for every index the font's letters use,
and index 0 stays transparent under `MaskPolicy::Index0Transparent` whatever
the palette says. Fonts without palette-lookup pages ignore a text item's
palette.

One font can hold palette-lookup pages beside RGBA ones (`rgba` or
`premultiplied_rgba`), for letters drawn as pixel art next to letters drawn
in their own colors. Its palette-lookup pages share one mask. A text draws
each letter from its own page, in the text's order, so where letters overlap
the later one is on top whatever its page. The text's palette colors only
the palette-lookup letters, and its filter (`TextOptions::filter`) applies
only to the RGBA ones: palette-lookup pages are always sampled nearest. When
the two kinds meet the pixel grid differently, `TextOptions::palette_lookup_offset`
moves the palette-lookup letters by a fixed amount in layer units, whatever
the text's scale:

```rust
let options = TextOptions::default()
    .filter(TextureFilter::Linear)
    .palette_lookup_offset(vec2(0.375, 0.375));
let title = ctx.renderer.create_text(
    TextInit::new(mixed_font, hud).text("START").options(options),
)?;
```

Letters that switch kind mid-line split the line into one draw per run of
one kind, so a font with a single kind of page batches exactly as before.

## How TrueType Text Stays Sharp

Font sizes and positions are in game pixels. On a big or high-density
screen, the engine draws TrueType letters at the screen's real resolution
instead, so text looks sharp on a 4K monitor while your layout is unchanged.
Line breaks and positions never move when the window size changes.

`TextSnap::Always` (and `Auto`, the default) puts letters on whole screen
pixels, which keeps still text crisp; `Never` lets sliding text move
smoothly between pixels.

`TextSnap::WhenMinified` puts letters on whole pixels only while the game
is drawn with fewer pixels than its game resolution, as on a small
handheld screen, and leaves them exactly where you placed them otherwise.
Drawn smaller, a letter between two pixels loses different rows and
columns of its art depending on where it falls, so the same letter can
look different twice in one word; snapped, every copy comes out the same.
Use it for pixel-art text that must keep its exact sub-pixel place at full
size.

## Hard Edges

TrueType letters are smoothed: pixels on a letter's edge are partly
transparent. For hard edges, as in older games and pixel-art text, turn
smoothing off when you create the font:

```rust
let data = TtfFontData::from_bytes(bytes)?.smoothing(FontSmoothing::None);
let font = ctx.renderer.create_ttf_font(data)?;
```

A pixel is then drawn fully when the letter covers at least half of it, and
not at all otherwise. Smoothing belongs to the font: to draw one file both
ways, create two fonts from it.

## Many New Characters At Once

The engine prepares each letter the first time it is shown, at most 128 new
letters per frame, to keep frames smooth. Text with many characters not seen
before, such as the first screen of Japanese or Chinese dialogue, can
therefore appear over a few frames. If it must appear at once, create it on
a loading screen first, placed off screen or fully transparent: visible
text has its letters prepared even where it cannot be seen. Hidden text
(`visible(false)`) prepares nothing, so it does not help here.

## What Text Cannot Do Yet

Each character is drawn as one letter shape, with kerning, from one font.
That means no joined or reordered scripts (Arabic, Hebrew right-to-left,
Devanagari, Thai) and no switching fonts or colors inside one text item. For
a mixed-style line, use several text items side by side, placed with
`measure_text`.

A TrueType font can name fallback fonts with `TtfFontData::with_fallback`:
a character the font lacks is drawn by the first fallback that has it, at
the same size and on the same baseline, while lines keep the font's own
height. A Latin font with a Japanese fallback writes a mixed line in one text
item. Without one, a missing character draws the font's placeholder glyph or
blank space, and the engine logs each one once, so you can see which ones
your font needs.

The [Text HUD example](@/examples/text-hud.md) shows the TrueType options.
