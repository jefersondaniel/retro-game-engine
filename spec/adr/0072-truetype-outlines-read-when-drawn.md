# 0072. TrueType outlines read when a glyph is drawn

- Status: Superseded by [0090](0090-symphonia-decodes-mp3-and-ogg-vorbis.md) (dependency set only; the font decisions stand)
- Date: 2026-11-11

## Context

`fontdue`, which drew TrueType text since [0013](0013-text-rendering.md),
turns the outline of every glyph a font maps into line segments when the font
is parsed, and keeps them. Memory then grows with the number of glyphs, not
with the text drawn: Liberation Sans (2,620 glyphs, a 0.4 MB file) took 7 MB
once parsed, and a Japanese face of 13,932 glyphs (BIZ UDGothic, 4.6 MB) took
69 MB and 70 ms on a desktop CPU. Phones and TV sticks with 1 GB of memory
can't keep that for one font, and most of those glyphs are never drawn.
Variable fonts with PostScript outlines (`CFF2`) drew nothing at all.

## Decision

- `engine-core` reads fonts with `skrifa`, the font reader Chrome uses, and
  fills glyphs with `ab_glyph_rasterizer`. `fontdue` is gone.
- Parsing a face keeps the font's bytes and reads only what laying out text
  needs every frame: the glyph of each character it maps, every glyph's
  advance, its kerning and line metrics, chosen as FreeType chooses them. A
  glyph's outline is read from the bytes when the glyph cache first draws it
  at a size.
- Characters come from every Unicode and Windows (symbol, BMP, full
  Unicode) subtable of `cmap`, in formats 4, 6, 10, 12 and 13, a later
  subtable winning where two disagree, as with `fontdue`. Macintosh
  subtables are left out: their codes are Mac Roman bytes, which `fontdue`
  read as characters, so it drew some control characters with Mac glyphs.
- Kerning is the first horizontal `kern` subtable listing pairs (format 0)
  or classes (format 3), as `fontdue` read it.
- Layout is unchanged: advances, kerning, line metrics and every glyph's
  pixel box are those `fontdue` gave, its box rounded outwards to whole
  pixels. Outlines are scaled without hinting, as before. Edge pixels can
  differ by up to about a fifth of full coverage, as curves are now filled
  exactly rather than as short lines.
- `TtfFontData::from_static(&'static [u8])` reads a font compiled into the
  program without copying it. `from_bytes` and `from_collection` copy what
  they are given, as before.
- TrueType (`glyf`), PostScript (`CFF`, `CFF2`) outlines and collections read
  the same way. Variable fonts draw their default instance.
- Dependency set, by crate: as in [0068](0068-atlases-reuse-freed-space-and-free-what-nothing-draws.md),
  with `fontdue` replaced by `skrifa` and `ab_glyph_rasterizer` in
  `engine-core`, both without default features but `std`.

## Consequences

- A font costs its file plus what its maps take, however many glyphs it has.
  Beyond its bytes, on a desktop CPU: Liberation Sans 240 KB in 0.25 ms, the
  Japanese face 480 KB in 0.56 ms, Noto Sans CJK (a 31 MB variable
  collection) 1.1 MB in 2 ms. Drawing a glyph the first time reads its outline
  from the file, a few microseconds each; the glyph cache keeps the pixels as
  before.
- The web build grows: `skrifa` reads more of the font format than `fontdue`.
  A game's wasm measured 1.66 MB gzip-compressed before and 1.81 MB after
  (1.22 to 1.32 MB with brotli). `ttf-parser` with `ab_glyph` is likely smaller
  (not measured) but can't hint.
- `skrifa` also hints outlines, with the TrueType interpreter or FreeType's
  automatic hinter. Hinting moves stems onto whole pixels and rounds
  advances, which changes widths; it isn't used yet, and offering it is a
  separate decision.
- Text still isn't shaped: `GPOS` kerning, ligatures and fallback faces stay
  out, as in 0013.
