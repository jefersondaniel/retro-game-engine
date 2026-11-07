+++
title = "BitmapFontColorMode"
[extra]
generated_by = "docs-generator"
+++

`BitmapFontColorMode` states how indexed bitmap-font page colors become renderable glyph pixels. PreservePalette keeps the authored palette colors and separately applies an index mask and text-color modulation rule.

This policy belongs to page conversion, not a live palette shader. Text color can still modulate the resulting page according to the supported modulation mode; retain the original indexed metadata in your helper if you need to rebuild a differently colored font.

## Use it

This complete pure-data builder creates one glyph from a one-pixel indexed page. A real helper supplies its parsed pages and glyphs through the same API.

The checked example uses `use engine::prelude::*;`. Functions receiving
`FrameContext`, layers or handles run inside an initialized game callback; the
parameters identify setup supplied by the caller.

<!-- BEGIN COMPILED: reference-bitmap-font -->

```rust
pub fn tiny_bitmap_font() -> anyhow::Result<BitmapFontData> {
    let page_id = BitmapFontPageId::new(0);
    let page = BitmapFontPageData::indexed(
        page_id,
        uvec2(1, 1),
        vec![1],
        Palette::from_colors(vec![Color::BLACK, Color::WHITE])?,
        BitmapFontColorMode::PreservePalette {
            mask: MaskPolicy::Index0Transparent,
            modulation: PaletteTextModulation::MultiplyTextColor,
        },
    )?;
    let glyph = BitmapGlyph::new('!')
        .page(page_id)
        .source_rect(BitmapGlyphRect::xywh(0, 0, 1, 1)?)
        .advance_px(2.0);
    BitmapFontData::builder(BitmapFontMetrics::native_glyph_height_px(1).line_gap_px(1.0))
        .page(page)
        .glyph(glyph)
        .duplicate_glyphs(DuplicateGlyphPolicy::Reject)
        .build()
}
```
<!-- END COMPILED: reference-bitmap-font -->

<a id="api-engine-3a-3aBitmapFontColorMode"></a>

## API: `engine::BitmapFontColorMode`

```rust
enum BitmapFontColorMode
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/font/bitmap.rs#L97)

Available in the checked configurations: libretro, native, wasm.

How an indexed bitmap font page (`BitmapFontPageData::indexed`) turns its
palette indices into colors.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::BitmapFontColorMode::PaletteLookup](#api-engine-3a-3aBitmapFontColorMode-3a-3aPaletteLookup) | <code>PaletteLookup { mask: engine::MaskPolicy }</code> | Kept as indices and drawn through a palette on the GPU, like a `PaletteVariant`. The page's palette is the default; a text item can draw with another (`TextInit::palette`), so one font serves every color set its letters come in without a copy of its pages for each. The text color still multiplies the result. |
| [engine::BitmapFontColorMode::PaletteLookup::field::mask](#api-engine-3a-3aBitmapFontColorMode-3a-3aPaletteLookup-3a-3afield-3a-3amask) | <code>mask: engine::MaskPolicy</code> | Controls whether index zero becomes transparent when the GPU looks the page's indices up in its palette. The text item's palette, or the page's own, supplies every other index. |
| [engine::BitmapFontColorMode::PreservePalette](#api-engine-3a-3aBitmapFontColorMode-3a-3aPreservePalette) | <code>PreservePalette { mask: engine::MaskPolicy, modulation: engine::PaletteTextModulation }</code> | Converted to RGBA once, with the page's palette, when the page is built. Text draws the artist's colors, multiplied by the text color. |
| [engine::BitmapFontColorMode::PreservePalette::field::mask](#api-engine-3a-3aBitmapFontColorMode-3a-3aPreservePalette-3a-3afield-3a-3amask) | <code>mask: engine::MaskPolicy</code> | Controls whether index zero becomes transparent during CPU page conversion. Other indices must resolve through the supplied palette. |
| [engine::BitmapFontColorMode::PreservePalette::field::modulation](#api-engine-3a-3aBitmapFontColorMode-3a-3aPreservePalette-3a-3afield-3a-3amodulation) | <code>modulation: engine::PaletteTextModulation</code> | Declares how the resulting palette colors interact with retained text tint. MultiplyTextColor preserves authored colors when tint is white. |
| [engine::BitmapFontColorMode::palette_lookup](#api-engine-3a-3aBitmapFontColorMode-3a-3apalette-5flookup) | <code>fn palette_lookup(mask: engine::MaskPolicy) -&gt; Self</code> | Keep the page's indices and draw them through a palette on the GPU. `mask` applies to every palette the font is drawn with, its own and any a text item chooses. |
| [engine::BitmapFontColorMode::preserve_palette](#api-engine-3a-3aBitmapFontColorMode-3a-3apreserve-5fpalette) | <code>fn preserve_palette(mask: engine::MaskPolicy) -&gt; Self</code> | Keeps palette colors while applying the chosen index mask. Selects MultiplyTextColor modulation for the resulting text page. |

<a id="api-engine-3a-3aBitmapFontColorMode-3a-3aPaletteLookup"></a>

#### `engine::BitmapFontColorMode::PaletteLookup`

```rust
PaletteLookup { mask: engine::MaskPolicy }
```

Kept as indices and drawn through a palette on the GPU, like a
`PaletteVariant`. The page's palette is the default; a text item can
draw with another (`TextInit::palette`), so one font serves every
color set its letters come in without a copy of its pages for each.
The text color still multiplies the result.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/font/bitmap.rs#L109)

<a id="api-engine-3a-3aBitmapFontColorMode-3a-3aPaletteLookup-3a-3afield-3a-3amask"></a>

#### `engine::BitmapFontColorMode::PaletteLookup::field::mask`

```rust
mask: engine::MaskPolicy
```

Controls whether index zero becomes transparent when the GPU looks the page's indices up in its palette. The text item's palette, or the page's own, supplies every other index.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/font/bitmap.rs#L109)

<a id="api-engine-3a-3aBitmapFontColorMode-3a-3aPreservePalette"></a>

#### `engine::BitmapFontColorMode::PreservePalette`

```rust
PreservePalette { mask: engine::MaskPolicy, modulation: engine::PaletteTextModulation }
```

Converted to RGBA once, with the page's palette, when the page is
built. Text draws the artist's colors, multiplied by the text color.

Retains authored palette RGB with an explicit mask and text-color modulation policy. Conversion creates ordinary immutable RGBA page data.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/font/bitmap.rs#L100)

<a id="api-engine-3a-3aBitmapFontColorMode-3a-3aPreservePalette-3a-3afield-3a-3amask"></a>

#### `engine::BitmapFontColorMode::PreservePalette::field::mask`

```rust
mask: engine::MaskPolicy
```

Controls whether index zero becomes transparent during CPU page conversion. Other indices must resolve through the supplied palette.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/font/bitmap.rs#L101)

<a id="api-engine-3a-3aBitmapFontColorMode-3a-3aPreservePalette-3a-3afield-3a-3amodulation"></a>

#### `engine::BitmapFontColorMode::PreservePalette::field::modulation`

```rust
modulation: engine::PaletteTextModulation
```

Declares how the resulting palette colors interact with retained text tint. MultiplyTextColor preserves authored colors when tint is white.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/font/bitmap.rs#L102)

<a id="api-engine-3a-3aBitmapFontColorMode-3a-3apalette-5flookup"></a>

#### `engine::BitmapFontColorMode::palette_lookup`

```rust
fn palette_lookup(mask: engine::MaskPolicy) -> Self
```

Implementation bounds:

```rust
impl engine::BitmapFontColorMode
```

Keep the page's indices and draw them through a palette on the GPU.
`mask` applies to every palette the font is drawn with, its own and
any a text item chooses.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/font/bitmap.rs#L123)

<a id="api-engine-3a-3aBitmapFontColorMode-3a-3apreserve-5fpalette"></a>

#### `engine::BitmapFontColorMode::preserve_palette`

```rust
fn preserve_palette(mask: engine::MaskPolicy) -> Self
```

Implementation bounds:

```rust
impl engine::BitmapFontColorMode
```

Keeps palette colors while applying the chosen index mask. Selects MultiplyTextColor modulation for the resulting text page.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/font/bitmap.rs#L113)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::BitmapFontColorMode
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::BitmapFontColorMode
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::BitmapFontColorMode
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::BitmapFontColorMode
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::BitmapFontColorMode
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::BitmapFontColorMode
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::BitmapFontColorMode
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::BitmapFontColorMode
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::BitmapFontColorMode
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::BitmapFontColorMode
```

```rust
impl<Q, K> equivalent::Equivalent<K> for Q where Q: core::cmp::Eq + ?core::marker::Sized, K: core::borrow::Borrow<Q> + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.Into.html)

```rust
impl<T, U> core::convert::Into<U> for T where U: core::convert::From<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryFrom.html)

```rust
impl<T, U> core::convert::TryFrom<U> for T where U: core::convert::Into<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryInto.html)

```rust
impl<T, U> core::convert::TryInto<U> for T where U: core::convert::TryFrom<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/alloc/borrow/trait.ToOwned.html)

```rust
impl<T> alloc::borrow::ToOwned for T where T: core::clone::Clone
```

[Trait documentation](https://doc.rust-lang.org/stable/core/any/trait.Any.html)

```rust
impl<T> core::any::Any for T where T: 'static + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.Borrow.html)

```rust
impl<T> core::borrow::Borrow<T> for T where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.BorrowMut.html)

```rust
impl<T> core::borrow::BorrowMut<T> for T where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.From.html)

```rust
impl<T> core::convert::From<T> for T
```

</details>



## Continue

Related types: [BitmapFontData](/reference/bitmap-font-data/), [BitmapFontDataBuilder](/reference/bitmap-font-data-builder/), [BitmapFontPageData](/reference/bitmap-font-page-data/), [BitmapGlyph](/reference/bitmap-glyph/).

[Advanced text](/advanced/advanced-text/) covers bitmap-font construction and current text limits. [Text and fonts](/concepts/text-fonts/) explains how the resulting Font is used.
