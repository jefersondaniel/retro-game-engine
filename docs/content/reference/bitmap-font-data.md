+++
title = "BitmapFontData"
[extra]
generated_by = "docs-generator"
+++

`BitmapFontData` combines validated bitmap pages and glyph metrics into pure font data. It supports game- or helper-owned bitmap formats without requiring the framework to know their file syntax.

Construct it through the builder, then call Renderer::create_bitmap_font to obtain a Font. Building validates page references, glyph rectangles and advances; the renderer separately checks active texture-size limits before installation.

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

<a id="api-engine-3a-3aBitmapFontData"></a>

## API: `engine::BitmapFontData`

```rust
struct BitmapFontData
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/font/bitmap.rs#L335)

Available in the checked configurations: android, libretro, native, wasm.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::BitmapFontData::builder](#api-engine-3a-3aBitmapFontData-3a-3abuilder) | <code>fn builder(metrics: engine::BitmapFontMetrics) -&gt; engine::BitmapFontDataBuilder</code> | Starts a font builder with native metrics and Reject duplicate policy. Supply pages and glyphs, then call build for cross-reference validation. |
| [engine::BitmapFontData::metrics](#api-engine-3a-3aBitmapFontData-3a-3ametrics) | <code>fn metrics(&amp;self) -&gt; engine::BitmapFontMetrics</code> | Returns the font's native height and line-gap data, before requested text-size scaling. |
| [engine::BitmapFontData::native_glyph_height_px](#api-engine-3a-3aBitmapFontData-3a-3anative-5fglyph-5fheight-5fpx) | <code>fn native_glyph_height_px(&amp;self) -&gt; u32</code> | Returns the source-font glyph height used to scale bitmap text. This is not the current TextInit font size. |

<a id="api-engine-3a-3aBitmapFontData-3a-3abuilder"></a>

#### `engine::BitmapFontData::builder`

```rust
fn builder(metrics: engine::BitmapFontMetrics) -> engine::BitmapFontDataBuilder
```

Implementation bounds:

```rust
impl engine::BitmapFontData
```

Starts a font builder with native metrics and Reject duplicate policy. Supply pages and glyphs, then call build for cross-reference validation.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/font/bitmap.rs#L346)

<a id="api-engine-3a-3aBitmapFontData-3a-3ametrics"></a>

#### `engine::BitmapFontData::metrics`

```rust
fn metrics(&self) -> engine::BitmapFontMetrics
```

Implementation bounds:

```rust
impl engine::BitmapFontData
```

Returns the font's native height and line-gap data, before requested text-size scaling.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/font/bitmap.rs#L357)

<a id="api-engine-3a-3aBitmapFontData-3a-3anative-5fglyph-5fheight-5fpx"></a>

#### `engine::BitmapFontData::native_glyph_height_px`

```rust
fn native_glyph_height_px(&self) -> u32
```

Implementation bounds:

```rust
impl engine::BitmapFontData
```

Returns the source-font glyph height used to scale bitmap text. This is not the current TextInit font size.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/font/bitmap.rs#L361)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::BitmapFontData
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::BitmapFontData
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::BitmapFontData
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::BitmapFontData
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::BitmapFontData
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::BitmapFontData
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::BitmapFontData
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.Into.html)

```rust
impl<T, U> core::convert::Into<U> for engine::BitmapFontData where U: core::convert::From<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryFrom.html)

```rust
impl<T, U> core::convert::TryFrom<U> for engine::BitmapFontData where U: core::convert::Into<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryInto.html)

```rust
impl<T, U> core::convert::TryInto<U> for engine::BitmapFontData where U: core::convert::TryFrom<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/alloc/borrow/trait.ToOwned.html)

```rust
impl<T> alloc::borrow::ToOwned for engine::BitmapFontData where T: core::clone::Clone
```

[Trait documentation](https://doc.rust-lang.org/stable/core/any/trait.Any.html)

```rust
impl<T> core::any::Any for engine::BitmapFontData where T: 'static + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.Borrow.html)

```rust
impl<T> core::borrow::Borrow<T> for engine::BitmapFontData where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.BorrowMut.html)

```rust
impl<T> core::borrow::BorrowMut<T> for engine::BitmapFontData where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.From.html)

```rust
impl<T> core::convert::From<T> for engine::BitmapFontData
```

</details>



## Continue

Related types: [BitmapFontDataBuilder](/reference/bitmap-font-data-builder/), [BitmapFontPageData](/reference/bitmap-font-page-data/), [BitmapGlyph](/reference/bitmap-glyph/), [BitmapFontColorMode](/reference/bitmap-font-color-mode/).

[Advanced text](/advanced/advanced-text/) covers bitmap-font construction and current text limits. [Text and fonts](/concepts/text-fonts/) explains how the resulting Font is used.
