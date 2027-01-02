+++
title = "Pixel fonts and missing characters"
weight = 70
+++

Draw a sign from just two letters, then try a character the sign
doesn't have. The same question comes up in a menu when a player's
name contains a letter you didn't plan for.

Choose a **bitmap font** when you want to place every dot yourself and
know the alphabet in advance. For names or dialogue, start with a
**TrueType font**. You can check which characters it covers and give
it another font to try. If you only need a score, start with
[loading a font and changing a label](@/concepts/text-fonts.md).

## Bitmap fonts

Open the 640 × 360 [Quick Start](@/quick-start/_index.md) game.
In `src/lib.rs`, put this function below the imports. In `Course::new`,
just after creating `world`, add `add_sign(ctx.renderer, world)?;`.
Keep the character and launcher. The sign needs no extra files.

<!-- BEGIN COMPILED: pixel-sign -->

```rust
pub fn add_sign(renderer: &mut engine::Renderer, layer: LayerId) -> engine::Result<ItemId> {
    let id = BitmapFontPageId::new(0);
    let rows = ["#.#.###", "#.#..#.", "###..#.", "#.#..#.", "#.#.###"];
    let pixels = rows
        .iter()
        .flat_map(|row| row.bytes())
        .flat_map(|dot| [255, 255, 255, if dot == b'#' { 255 } else { 0 }])
        .collect();
    let page = BitmapFontPageData::rgba(id, uvec2(7, 5), pixels)?;
    let mut data = BitmapFontData::builder(BitmapFontMetrics::native_glyph_height_px(5))
        .page(page)
        .default_advance_px(4.0)
        .space_advance_px(2.0);
    for (letter, x) in [('H', 0), ('I', 4)] {
        data = data.glyph(
            BitmapGlyph::new(letter)
                .page(id)
                .source_rect(BitmapGlyphRect::xywh(x, 0, 3, 5)?)
                .advance_px(4.0),
        );
    }
    let font = renderer.create_bitmap_font(data.build()?)?;
    renderer.create_text(
        TextInit::new(font, layer)
            .text("HI HI")
            .font_size_px(40)
            .options(TextOptions::default().filter(TextureFilter::Nearest))
            .position(vec2(200.0, 32.0)),
    )
}
```
<!-- END COMPILED: pixel-sign -->

Run `cargo run --features native`. Look above and to the right of the
character for two white copies of HI. Use the top bar of the I to check
the width and the middle bar of the H to check the height of a single dot.

Here is the source picture enlarged as a grid. Each `#` is solid white
and each dot is transparent. The middle column belongs to neither letter.

```text
x  0123456
   #.#.###
   #.#..#.
   ###..#.
   #.#..#.
   #.#.###
```

A **glyph** is the picture for one character. The rectangle for I starts
at column 4 and takes three columns. Its **advance** is the distance to
the next starting point. Set it to four to leave one empty column after
the letter. The space has no picture and advances by two.

The font's native height is five. At size 40 each source dot spans eight
game pixels. The four letters and one space take `(4 × 4 + 2) × 8 = 144`
game pixels, including the final advance. That's the width to expect from
`text_size`. For the difference between that width and the painted area,
see [text layout](@/concepts/text-layout.md).

Change the string to `"H?I"`. The missing question mark leaves a gap
of four source pixels. The line now measures 96 game pixels. Change
`default_advance_px` to 2 and measure again. Only the missing character's
share should shrink. To draw a question mark, extend the picture and
register its rectangle too. Bitmap fonts have no automatic TrueType fallback.

## Bring your own sheet

Your game reads the description file, if any. The engine takes decoded
pixels and glyph records. For a text `.fnt` export, use this checklist
when replacing the grid in `add_sign`.

| Field | Where it goes |
|---|---|
| `page` | Give each picture a distinct `BitmapFontPageId` and use that ID on its glyphs. |
| `id` | Convert the character number to a Rust `char`. Check that the exporter uses Unicode. |
| `x`, `y`, `width`, `height` | Pass the rectangle in page pixels to `BitmapGlyphRect::xywh`. Count from the top left. |
| `xoffset`, `yoffset` | Use `offset_px` to move the ink relative to the pen. |
| `xadvance` | Use `advance_px` to move the pen, even if the ink is narrower. |
| `lineHeight` | Choose a native height and set `line_gap_px` to the remaining distance between rows. |

For a blank space use `space_advance_px`. Check errors from `build`
for duplicate letters, unknown page IDs and rectangles outside a page.
If installation fails, compare **each** page's dimensions with
`renderer.max_texture_size()`. The renderer won't split a font page.
Export smaller pages and update the page IDs.

For colored letters, choose how the [page](@/reference/bitmap-font-page-data.md)
stores its colors. An indexed picture holds a color number per pixel.
`preserve_palette` converts those numbers to colors once. With
`palette_lookup`, the same sign can use a different palette per text item.
Supply every index used. With `MaskPolicy::Index0Transparent`, index zero
stays clear even if the new palette gives it a color. Use `clear_palette`
on a text mutation to return to the page's colors.

You can mix these pages with RGBA pictures. Only lookup letters take the
palette override. They always use nearest sampling and share a mask.
Switching between lookup and RGBA letters splits the drawing into runs
to preserve overlap order. If only the lookup letters need a small
position correction, `palette_lookup_offset` moves them in layer units
independent of the text scale.

## What text cannot do yet

A font can have every letter and still be unsuitable for a language.
The engine lays out characters in order. It doesn't join letters into
contextual forms or reorder a line for right-to-left reading. Test whole
words as well as individual letters.

For a single-line title, put these optional functions beside `add_sign`.
`title_font` checks the primary font and parses the second only if needed.
The error for an uncovered character is a choice this helper makes.
Without the check the engine uses the primary font's missing glyph,
which can be blank.

<!-- BEGIN COMPILED: covered-title -->

```rust
pub fn title_font(bytes: &[u8], extra: &[u8], title: &str) -> engine::Result<TtfFontData> {
    let main = TtfFontData::from_bytes(bytes)?;
    if title.chars().all(|ch| main.has_glyph(ch)) {
        return Ok(main);
    }
    let combined = main.with_fallback(&TtfFontData::from_bytes(extra)?);
    if let Some(ch) = title.chars().find(|&ch| !combined.has_glyph(ch)) {
        anyhow::bail!("Neither font covers {ch:?}");
    }
    Ok(combined)
}

pub fn compare_titles(
    renderer: &mut engine::Renderer,
    layer: LayerId,
    bytes: &[u8],
    extra: &[u8],
) -> engine::Result<()> {
    let title = "ff \u{FB00}"; // Two separate letters, then one double-f glyph.
    let data = title_font(bytes, extra, title)?;
    for (x, smoothing) in [
        (200.0, FontSmoothing::AntiAliased),
        (400.0, FontSmoothing::None),
    ] {
        let font = renderer.create_ttf_font(data.clone().smoothing(smoothing))?;
        renderer.create_text(
            TextInit::new(font, layer)
                .text(title)
                .font_size_px(40)
                .position(vec2(x, 76.0)),
        )?;
    }
    Ok(())
}
```
<!-- END COMPILED: covered-title -->

The first pair is two ordinary f characters from the supplied font.
The escape `\u{FB00}` asks for **one** character, the double-f
ligature (ﬀ). The engine won't combine two letters into it for you.

Choose a second TrueType font whose U+FB00 drawing has two stems joined
by a crossbar. Check it in a font preview first. `has_glyph` tells you
that the font maps a character to a glyph. It can't tell you what the
artist drew. Put the file at `assets/fonts/extra.ttf`. In `Course::new`,
after the sign, add three lines.

Use `compare_titles(ctx.renderer, world, main, extra)?;` with two
byte slices. Define `main` with
`let main = include_bytes!("../assets/fonts/kenney_pixel.ttf");`
and `extra` with `let extra = include_bytes!("../assets/fonts/extra.ttf");`
just above the call.

Both files are compiled into the game. In each group, look for a gap
between the first two letters and a continuous bar across the second
pair. Compare the tops of the joined letters in the smoothed group on
the left and the hard-edged group on the right. For a control, pass
`main` twice. The supplied font lacks U+FB00, so the helper should
report the missing ligature.

`with_fallback` searches in the order you add fonts. The first match wins.
The main font sets line height, baseline and smoothing. Kerning, the
spacing adjustment for a particular pair, applies only within one face.
Check tall accents against the line above before choosing a line gap.

## How TrueType text stays sharp

Three settings affect different steps. Change one at a time.

- **Position.** `TextSnap::Auto` currently acts like `Always`. It rounds
  glyph origins after the layer and viewport transforms. Try `Never` for
  fractional movement. `WhenMinified` rounds only when the output is
  smaller than the logical viewport on at least one axis.
- **Sampling.** In the sign, switch `Nearest` to `Linear` to compare
  copying a source pixel with blending nearby pixels. Check the H's
  crossbar at the same window size. Final
  [screen scaling](@/concepts/viewport-projection.md) can also affect edges.
- **Outline coverage.** TrueType uses the drawing resolution to prepare
  glyphs. Layout stays in game units. Smoothing controls how much of an
  edge pixel is filled when preparing the picture.

## Hard edges

For a binary edge, call `.smoothing(FontSmoothing::None)` on the font
data before installation. Coverage values of 128 or more out of 255
become opaque and the rest transparent. Create two fonts to compare
both settings on the same word. This setting has no effect on the
hand-drawn sign.

## Many new characters at once

The engine limits new TrueType glyph rasters to 128 per frame. Repeated
copies of an already prepared glyph at the same size can reuse it. A
page of unfamiliar letters may take several frames to fill in. Try the
actual text during loading at the intended size. Keep the item visible
but off screen while preparing it. A hidden item skips that work.
Compare the first showing with the second in the
[text example](@/examples/text-hud.md) or your own menu.
