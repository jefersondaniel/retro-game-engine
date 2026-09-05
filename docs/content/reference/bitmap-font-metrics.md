+++
title = "BitmapFontMetrics"
[extra]
generated_by = "docs-generator"
+++

`BitmapFontMetrics` defines the bitmap font's native glyph height and line gap. Text rendering scales these metrics relative to the requested font size, preserving the original artwork's layout proportions.

The native height must be nonzero and the line gap finite. Specify them in source-font pixels, not already projected physical output pixels; viewport scaling happens later.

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

<a id="api-engine-3a-3aBitmapFontMetrics"></a>

## API: `engine::BitmapFontMetrics`

```rust
struct BitmapFontMetrics
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/font/bitmap.rs#L52)

Available in the checked configurations: android, libretro, native, wasm.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::BitmapFontMetrics::line_gap](#api-engine-3a-3aBitmapFontMetrics-3a-3aline-5fgap) | <code>fn line_gap(self) -&gt; f32</code> | Returns the native-pixel line gap used alongside glyph height for layout. |
| [engine::BitmapFontMetrics::line_gap_px](#api-engine-3a-3aBitmapFontMetrics-3a-3aline-5fgap-5fpx) | <code>fn line_gap_px(self, line_gap_px: f32) -&gt; Self</code> | Sets the gap between lines in native font pixels. Finite values are validated when building the font. |
| [engine::BitmapFontMetrics::native_glyph_height_px](#api-engine-3a-3aBitmapFontMetrics-3a-3anative-5fglyph-5fheight-5fpx) | <code>fn native_glyph_height_px(native_glyph_height_px: u32) -&gt; Self</code> | Starts native metrics with the source glyph height and default line gap. Finished font construction rejects zero height. |
| [engine::BitmapFontMetrics::native_height_px](#api-engine-3a-3aBitmapFontMetrics-3a-3anative-5fheight-5fpx) | <code>fn native_height_px(self) -&gt; u32</code> | Returns the stored native glyph height before text-size or viewport scaling. |

<a id="api-engine-3a-3aBitmapFontMetrics-3a-3aline-5fgap"></a>

#### `engine::BitmapFontMetrics::line_gap`

```rust
fn line_gap(self) -> f32
```

Implementation bounds:

```rust
impl engine::BitmapFontMetrics
```

Returns the native-pixel line gap used alongside glyph height for layout.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/font/bitmap.rs#L74)

<a id="api-engine-3a-3aBitmapFontMetrics-3a-3aline-5fgap-5fpx"></a>

#### `engine::BitmapFontMetrics::line_gap_px`

```rust
fn line_gap_px(self, line_gap_px: f32) -> Self
```

Implementation bounds:

```rust
impl engine::BitmapFontMetrics
```

Sets the gap between lines in native font pixels. Finite values are validated when building the font.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/font/bitmap.rs#L65)

<a id="api-engine-3a-3aBitmapFontMetrics-3a-3anative-5fglyph-5fheight-5fpx"></a>

#### `engine::BitmapFontMetrics::native_glyph_height_px`

```rust
fn native_glyph_height_px(native_glyph_height_px: u32) -> Self
```

Implementation bounds:

```rust
impl engine::BitmapFontMetrics
```

Starts native metrics with the source glyph height and default line gap. Finished font construction rejects zero height.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/font/bitmap.rs#L58)

<a id="api-engine-3a-3aBitmapFontMetrics-3a-3anative-5fheight-5fpx"></a>

#### `engine::BitmapFontMetrics::native_height_px`

```rust
fn native_height_px(self) -> u32
```

Implementation bounds:

```rust
impl engine::BitmapFontMetrics
```

Returns the stored native glyph height before text-size or viewport scaling.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/font/bitmap.rs#L70)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::BitmapFontMetrics
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::BitmapFontMetrics
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::BitmapFontMetrics
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::BitmapFontMetrics
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::BitmapFontMetrics
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::BitmapFontMetrics
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::BitmapFontMetrics
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::BitmapFontMetrics
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::BitmapFontMetrics
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.Into.html)

```rust
impl<T, U> core::convert::Into<U> for engine::BitmapFontMetrics where U: core::convert::From<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryFrom.html)

```rust
impl<T, U> core::convert::TryFrom<U> for engine::BitmapFontMetrics where U: core::convert::Into<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryInto.html)

```rust
impl<T, U> core::convert::TryInto<U> for engine::BitmapFontMetrics where U: core::convert::TryFrom<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/alloc/borrow/trait.ToOwned.html)

```rust
impl<T> alloc::borrow::ToOwned for engine::BitmapFontMetrics where T: core::clone::Clone
```

[Trait documentation](https://doc.rust-lang.org/stable/core/any/trait.Any.html)

```rust
impl<T> core::any::Any for engine::BitmapFontMetrics where T: 'static + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.Borrow.html)

```rust
impl<T> core::borrow::Borrow<T> for engine::BitmapFontMetrics where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.BorrowMut.html)

```rust
impl<T> core::borrow::BorrowMut<T> for engine::BitmapFontMetrics where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.From.html)

```rust
impl<T> core::convert::From<T> for engine::BitmapFontMetrics
```

</details>



## Continue

Related types: [BitmapFontData](/reference/bitmap-font-data/), [BitmapFontDataBuilder](/reference/bitmap-font-data-builder/), [BitmapFontPageData](/reference/bitmap-font-page-data/), [BitmapGlyph](/reference/bitmap-glyph/).

[Advanced text](/advanced/advanced-text/) covers bitmap-font construction and current text limits. [Text and fonts](/concepts/text-fonts/) explains how the resulting Font is used.
