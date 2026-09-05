+++
title = "BitmapGlyph"
[extra]
generated_by = "docs-generator"
+++

`BitmapGlyph` connects a Unicode character to a page rectangle, drawing offset and horizontal advance. This separates the visible ink rectangle from how far text layout moves before the next character.

Build it fluently while parsing font metadata. Validation occurs when the font is built, checking finite offsets/advance, page existence and bounds. Set an explicit advance when the visible glyph width is not the intended spacing.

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

<a id="api-engine-3a-3aBitmapGlyph"></a>

## API: `engine::BitmapGlyph`

```rust
struct BitmapGlyph
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/font/bitmap.rs#L125)

Available in the checked configurations: android, libretro, native, wasm.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::BitmapGlyph::advance_px](#api-engine-3a-3aBitmapGlyph-3a-3aadvance-5fpx) | <code>fn advance_px(self, advance_px: f32) -&gt; Self</code> | Sets horizontal advance in native font pixels. It controls spacing, not the sampled rectangle width, and must be finite. |
| [engine::BitmapGlyph::ch](#api-engine-3a-3aBitmapGlyph-3a-3ach) | <code>fn ch(&amp;self) -&gt; char</code> | Returns the Unicode character mapped by this glyph definition. |
| [engine::BitmapGlyph::new](#api-engine-3a-3aBitmapGlyph-3a-3anew) | <code>fn new(ch: char) -&gt; Self</code> | Starts metadata for one Unicode character with zero offset and unset page/rectangle/advance. Add visible glyph data before font build validation. |
| [engine::BitmapGlyph::offset_px](#api-engine-3a-3aBitmapGlyph-3a-3aoffset-5fpx) | <code>fn offset_px(self, offset_px: engine::Vec2) -&gt; Self</code> | Sets the native-font pixel offset of glyph ink relative to its layout position. It can differ from the advance to the next character. |
| [engine::BitmapGlyph::page](#api-engine-3a-3aBitmapGlyph-3a-3apage) | <code>fn page(self, page: engine::BitmapFontPageId) -&gt; Self</code> | Selects the font-local bitmap page containing this glyph. Build rejects references to absent pages. |
| [engine::BitmapGlyph::source_rect](#api-engine-3a-3aBitmapGlyph-3a-3asource-5frect) | <code>fn source_rect(self, source_rect: engine::BitmapGlyphRect) -&gt; Self</code> | Selects the source-pixel rectangle containing glyph ink. Build verifies it fits the selected page without overflow. |

<a id="api-engine-3a-3aBitmapGlyph-3a-3aadvance-5fpx"></a>

#### `engine::BitmapGlyph::advance_px`

```rust
fn advance_px(self, advance_px: f32) -> Self
```

Implementation bounds:

```rust
impl engine::BitmapGlyph
```

Sets horizontal advance in native font pixels. It controls spacing, not the sampled rectangle width, and must be finite.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/font/bitmap.rs#L159)

<a id="api-engine-3a-3aBitmapGlyph-3a-3ach"></a>

#### `engine::BitmapGlyph::ch`

```rust
fn ch(&self) -> char
```

Implementation bounds:

```rust
impl engine::BitmapGlyph
```

Returns the Unicode character mapped by this glyph definition.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/font/bitmap.rs#L164)

<a id="api-engine-3a-3aBitmapGlyph-3a-3anew"></a>

#### `engine::BitmapGlyph::new`

```rust
fn new(ch: char) -> Self
```

Implementation bounds:

```rust
impl engine::BitmapGlyph
```

Starts metadata for one Unicode character with zero offset and unset page/rectangle/advance. Add visible glyph data before font build validation.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/font/bitmap.rs#L134)

<a id="api-engine-3a-3aBitmapGlyph-3a-3aoffset-5fpx"></a>

#### `engine::BitmapGlyph::offset_px`

```rust
fn offset_px(self, offset_px: engine::Vec2) -> Self
```

Implementation bounds:

```rust
impl engine::BitmapGlyph
```

Sets the native-font pixel offset of glyph ink relative to its layout position. It can differ from the advance to the next character.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/font/bitmap.rs#L154)

<a id="api-engine-3a-3aBitmapGlyph-3a-3apage"></a>

#### `engine::BitmapGlyph::page`

```rust
fn page(self, page: engine::BitmapFontPageId) -> Self
```

Implementation bounds:

```rust
impl engine::BitmapGlyph
```

Selects the font-local bitmap page containing this glyph. Build rejects references to absent pages.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/font/bitmap.rs#L144)

<a id="api-engine-3a-3aBitmapGlyph-3a-3asource-5frect"></a>

#### `engine::BitmapGlyph::source_rect`

```rust
fn source_rect(self, source_rect: engine::BitmapGlyphRect) -> Self
```

Implementation bounds:

```rust
impl engine::BitmapGlyph
```

Selects the source-pixel rectangle containing glyph ink. Build verifies it fits the selected page without overflow.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/font/bitmap.rs#L149)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::BitmapGlyph
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::BitmapGlyph
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::BitmapGlyph
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::BitmapGlyph
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::BitmapGlyph
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::BitmapGlyph
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::BitmapGlyph
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.Into.html)

```rust
impl<T, U> core::convert::Into<U> for engine::BitmapGlyph where U: core::convert::From<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryFrom.html)

```rust
impl<T, U> core::convert::TryFrom<U> for engine::BitmapGlyph where U: core::convert::Into<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryInto.html)

```rust
impl<T, U> core::convert::TryInto<U> for engine::BitmapGlyph where U: core::convert::TryFrom<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/alloc/borrow/trait.ToOwned.html)

```rust
impl<T> alloc::borrow::ToOwned for engine::BitmapGlyph where T: core::clone::Clone
```

[Trait documentation](https://doc.rust-lang.org/stable/core/any/trait.Any.html)

```rust
impl<T> core::any::Any for engine::BitmapGlyph where T: 'static + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.Borrow.html)

```rust
impl<T> core::borrow::Borrow<T> for engine::BitmapGlyph where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.BorrowMut.html)

```rust
impl<T> core::borrow::BorrowMut<T> for engine::BitmapGlyph where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.From.html)

```rust
impl<T> core::convert::From<T> for engine::BitmapGlyph
```

</details>



## Continue

Related types: [BitmapFontData](/reference/bitmap-font-data/), [BitmapFontDataBuilder](/reference/bitmap-font-data-builder/), [BitmapFontPageData](/reference/bitmap-font-page-data/), [BitmapFontColorMode](/reference/bitmap-font-color-mode/).

[Advanced text](/advanced/advanced-text/) covers bitmap-font construction and current text limits. [Text and fonts](/concepts/text-fonts/) explains how the resulting Font is used.
