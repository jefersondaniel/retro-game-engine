# 0057. Palette text, hard-edged TrueType fonts and font metrics

- Status: Accepted
- Date: 2026-11-06

## Context

A fighting game draws its bitmap fonts in several color sets ("banks"): one
image of the letters, many palettes. `BitmapFontColorMode::preserve_palette`
turns a page into RGBA once, with one palette, so each color set needed its
own font and its own copy of the pages, and text in two color sets drew from
two textures. Sprites already solve this with palette variants: indices on
the GPU, one palette row per palette, each vertex carrying its row (ADR 0030).

The same game has TrueType fonts that ask for hard edges, and places a line of
text by its baseline: the top of the drawn line is the baseline less the
font's ascent. The engine always smoothed TrueType letters and didn't say
where a font's baseline sits.

Precedent:
- **Godot** (b47a795): `FontFile.antialiasing` on the font resource, and
  `Font.get_ascent(font_size)` / `get_descent`.
- **LÖVE** (def2451): `"mono"` hinting chosen when a font is created
  (FreeType's monochrome render mode), and `Font:getAscent()` / `getDescent()`,
  whose descent is negative.
- **Bevy** (3cc7161f5): `FontSmoothing::{None, AntiAliased}` on each text's
  `TextFont`. With `None`, coverage above 127 becomes opaque and the rest
  transparent.

None draws text through a palette. This engine already draws sprites through
palettes, so text follows its own pattern for that.

## Decision

- **Palette text.** `BitmapFontColorMode::palette_lookup(mask)` keeps a page's
  indices.
  - `create_bitmap_font` gives each such page an index texture and a palette
    row for its own palette. Text extraction emits `RenderTexture::Indexed`
    quads, as palette variants do, so hosts need nothing new.
  - `TextInit::palette(Palette)`, `TextMutation::palette(Palette)` and
    `TextMutation::clear_palette()` choose the palette one text item is drawn
    with.
  - The item holds one use of that palette's row (`PaletteRows`, refcounted)
    until it changes palette or font, is destroyed, or goes with its layer or
    font. Unloading the font releases its own rows and lists its index
    textures as released.
  - The font's mask applies to every palette, and a text palette must cover
    every index the font draws, as `palette_variant` checks.
  - Fonts that aren't palette-lookup ignore a text palette.
  - All pages of a font use one mode and one mask; `BitmapFontData::build`
    rejects a mix.
  - `BitmapFontPageData::indices()` returns a palette-lookup page's indices,
    and its `rgba_pixels()` is empty.
- **Hard-edged TrueType.**
  - `FontSmoothing::{AntiAliased, None}`, Bevy's name, set on the font with
    `TtfFontData::smoothing(..)` and read with `font_smoothing()`.
  - It is per font, as in Godot and LÖVE, rather than per text as in Bevy,
    because the glyph cache is keyed by font: the two kinds of glyph can't
    mix, and the cache key doesn't grow.
  - With `None`, a rasterized pixel is opaque when the outline covers at
    least half of it (coverage 128 of 255, Bevy's threshold), and
    transparent otherwise.
- **Font metrics.** `Renderer::font_metrics(font, font_size_px)` returns
  `FontMetrics { ascent, descent, line_height }` in logical pixels, or `None`
  while the font loads. It errors on size 0, like `measure_text`.
  - TrueType values come from the line metrics layout already uses, with
    `descent` negative, as LÖVE gives it.
  - A bitmap font's ascent is its glyph height at that size: a glyph with no
    offset stands with its bottom row on the baseline. Its descent is 0.

## Consequences

- One bitmap font serves every color set of its letters, and text in
  different sets on one layer batches.
- Palette rows are shared with palette variants, so a 256-row palette page
  holds both.
- Adding a `BitmapFontColorMode` variant and a public `TextInit` field breaks
  exhaustive matches on the mode and struct literals of `TextInit`. Both
  normally go through the constructors.
- An unsmoothed glyph is thresholded at the raster scale, so on a high-density
  screen its edges are hard but finer than the logical pixel. Hard logical
  pixels would need rasterizing at the logical size and stretching, which the
  glyph cache doesn't do.
