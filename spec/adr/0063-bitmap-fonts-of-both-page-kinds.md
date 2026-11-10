# 0063. Bitmap fonts of both page kinds, drawn in letter order

- Status: Proposed
- Date: 2026-11-10
- Amends: [0057](0057-palette-text-hard-edged-fonts-and-font-metrics.md) (a font no longer has to be drawn one way), [0062](0062-premultiplied-alpha-textures-and-image-filters.md) (its last consequence)

## Context

A bitmap font can mix letters drawn as pixel art through a palette with
letters drawn in their own colors, sampled linearly. `BitmapFontData::build`
rejected a font with both palette-lookup and RGBA pages (ADR 0057), so such a
font had to be two fonts and each line two texts, one per kind. Where letters
overlap, through negative spacing or offsets, the second text was then on
top of the first whatever their order in the line. The two kinds may also
meet the pixel grid differently: a renderer that draws its nearest-sampled
art a fraction of a pixel off from its smooth art moves one kind of letter
and not the other.

## Decision

- A bitmap font may hold palette-lookup pages and RGBA pages (straight or
  premultiplied). Its palette-lookup pages share one mask; `build` rejects
  lookup pages with different masks.
- A text draws every letter from its own page, in the text's order. A
  palette-lookup letter goes through the text's palette or its page's own;
  an RGBA letter is drawn from its page's pixels and ignores the palette.
  `TextOptions::filter` applies to RGBA pages; palette-lookup pages are
  always sampled nearest, as before.
- Batching is unchanged: consecutive letters of one texture share a batch,
  and a change of texture starts a new one, keeping the order. A font of one
  page, or one kind of page, extracts and batches exactly as before.
- `TextOptions::palette_lookup_offset(Vec2)` moves palette-lookup letters by
  a fixed amount in layer units, after the text's scale, leaving RGBA letters
  in place. Zero by default.

Precedent: Godot draws a line glyph by glyph as canvas commands in order, and
a font's glyph textures can differ in kind (color RGBA pages beside coverage
pages, each drawn its own way); its 2D batcher starts a new batch when the
texture changes. Bevy's `extract_text2d_sprite` starts a new sprite run when
consecutive glyphs change atlas texture, in glyph order. LÖVE sorts a text's
draw commands by texture, which gives up order between pages; that is the
behavior this decision avoids. The offset follows Direct3D 9's half-pixel
convention, where 2D quads are moved a fraction of an output pixel to choose
which pixels nearest-sampled art covers.

## Consequences

- One text item per line, whatever its font's page kinds, with no item per
  letter.
- A line whose letters switch kind often draws as one batch per run of one
  kind: more draw calls than two texts would take, for such fonts only.
- Breaking for code that builds `TextOptions` with a struct literal: add
  `palette_lookup_offset: Vec2::ZERO`, or use `TextOptions::default()`.
- The offset is in layer units, not output pixels: under a layer that scales,
  it scales with the layer.
