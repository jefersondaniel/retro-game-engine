# 0073. TrueType fonts draw missing characters from fallback faces

- Status: Accepted
- Date: 2026-11-11

## Context

A text item draws with one font ([0013](0013-text-rendering.md)). A
character that font lacks draws its placeholder glyph, so a line mixing
scripts, such as Japanese words in a Latin sentence, needs one font that has
both. Few fonts do, and games often cannot choose: the font comes with the
content, and the text with the player's language. Engines handle it with a
fallback list per font: Godot's `Font.fallbacks`, the browser's
`font-family` list, `cosmic-text`'s font fallback. Since
[0072](0072-truetype-outlines-read-when-drawn.md) a large face costs about
its file size, so one can back many fonts.

## Decision

- `TtfFontData::with_fallback(self, &TtfFontData) -> Self` adds a fallback
  face, and that face's own fallbacks after it. Faces are shared through
  `Arc`; a face already in the list, or the font's own, isn't added twice.
- Each character draws from the font's face when it has a glyph for it, else
  from the first fallback that does, else from the font's face (its missing
  glyph). The choice depends only on the character, so measuring, wrapping
  and drawing agree, and the glyph cache keeps its key: font, size, scale,
  character.
- A fallback glyph is scaled to the same pixel size (em) and stands on the
  same baseline. Line height, ascent and descent are the font's own; a taller
  fallback doesn't move lines. Smoothing is the font's own.
- Kerning applies only when one face draws both letters of a pair.
- The missing-glyph warning names only characters no face has.

## Consequences

- One text item writes mixed scripts, and a game can give every font one
  shared fallback for a script, chosen once.
- A fallback's letters keep their own design and proportions: they aren't
  scaled to the font's cap height or x-height. Lines don't grow for a
  fallback with a larger ascent, so its tallest letters can reach outside the
  line, as with a fixed CSS `line-height`.
- Still no shaping: scripts whose letters join or reorder need more than a
  fallback (0013).
