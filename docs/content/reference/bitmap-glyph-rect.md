+++
title = "BitmapGlyphRect"
[extra]
generated_by = "docs-generator"
+++

`BitmapGlyphRect` identifies the source-pixel rectangle containing one bitmap glyph. It is metadata in a font page, not a destination rectangle or an atlas handle.

The checked constructor requires nonzero dimensions. Font construction validates overflow and containment in the referenced page; a rectangle value alone cannot establish that page relationship.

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

<a id="api-engine-3a-3aBitmapGlyphRect"></a>

## API: `engine::BitmapGlyphRect`

```rust
struct BitmapGlyphRect
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/font/bitmap.rs#L30)

Available in the checked configurations: android, libretro, native, wasm.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::BitmapGlyphRect::field::height](#api-engine-3a-3aBitmapGlyphRect-3a-3afield-3a-3aheight) | <code>height: u32</code> | Positive vertical extent in bitmap-page pixels; containment is checked against the owning resource where applicable. |
| [engine::BitmapGlyphRect::field::width](#api-engine-3a-3aBitmapGlyphRect-3a-3afield-3a-3awidth) | <code>width: u32</code> | Positive horizontal extent in bitmap-page pixels; zero-sized checked rectangles are rejected. |
| [engine::BitmapGlyphRect::field::x](#api-engine-3a-3aBitmapGlyphRect-3a-3afield-3a-3ax) | <code>x: u32</code> | Left coordinate in bitmap-page pixels. It is not an already projected physical scissor coordinate. |
| [engine::BitmapGlyphRect::field::y](#api-engine-3a-3aBitmapGlyphRect-3a-3afield-3a-3ay) | <code>y: u32</code> | Top coordinate in bitmap-page pixels, increasing downward. |
| [engine::BitmapGlyphRect::xywh](#api-engine-3a-3aBitmapGlyphRect-3a-3axywh) | <code>fn xywh(x: u32, y: u32, width: u32, height: u32) -&gt; engine::Result&lt;Self&gt;</code> | Builds a source-pixel glyph rectangle with nonzero size. Font build later checks overflow and containment against the referenced page. |

<a id="api-engine-3a-3aBitmapGlyphRect-3a-3afield-3a-3aheight"></a>

#### `engine::BitmapGlyphRect::field::height`

```rust
height: u32
```

Positive vertical extent in bitmap-page pixels; containment is checked against the owning resource where applicable.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/font/bitmap.rs#L34)

<a id="api-engine-3a-3aBitmapGlyphRect-3a-3afield-3a-3awidth"></a>

#### `engine::BitmapGlyphRect::field::width`

```rust
width: u32
```

Positive horizontal extent in bitmap-page pixels; zero-sized checked rectangles are rejected.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/font/bitmap.rs#L33)

<a id="api-engine-3a-3aBitmapGlyphRect-3a-3afield-3a-3ax"></a>

#### `engine::BitmapGlyphRect::field::x`

```rust
x: u32
```

Left coordinate in bitmap-page pixels. It is not an already projected physical scissor coordinate.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/font/bitmap.rs#L31)

<a id="api-engine-3a-3aBitmapGlyphRect-3a-3afield-3a-3ay"></a>

#### `engine::BitmapGlyphRect::field::y`

```rust
y: u32
```

Top coordinate in bitmap-page pixels, increasing downward.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/font/bitmap.rs#L32)

<a id="api-engine-3a-3aBitmapGlyphRect-3a-3axywh"></a>

#### `engine::BitmapGlyphRect::xywh`

```rust
fn xywh(x: u32, y: u32, width: u32, height: u32) -> engine::Result<Self>
```

Implementation bounds:

```rust
impl engine::BitmapGlyphRect
```

Builds a source-pixel glyph rectangle with nonzero size. Font build later checks overflow and containment against the referenced page.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/font/bitmap.rs#L38)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::BitmapGlyphRect
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::BitmapGlyphRect
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::BitmapGlyphRect
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::BitmapGlyphRect
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::BitmapGlyphRect
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::BitmapGlyphRect
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::BitmapGlyphRect
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::BitmapGlyphRect
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::BitmapGlyphRect
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::BitmapGlyphRect
```

```rust
impl<Q, K> equivalent::Equivalent<K> for engine::BitmapGlyphRect where Q: core::cmp::Eq + ?core::marker::Sized, K: core::borrow::Borrow<Q> + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.Into.html)

```rust
impl<T, U> core::convert::Into<U> for engine::BitmapGlyphRect where U: core::convert::From<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryFrom.html)

```rust
impl<T, U> core::convert::TryFrom<U> for engine::BitmapGlyphRect where U: core::convert::Into<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryInto.html)

```rust
impl<T, U> core::convert::TryInto<U> for engine::BitmapGlyphRect where U: core::convert::TryFrom<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/alloc/borrow/trait.ToOwned.html)

```rust
impl<T> alloc::borrow::ToOwned for engine::BitmapGlyphRect where T: core::clone::Clone
```

[Trait documentation](https://doc.rust-lang.org/stable/core/any/trait.Any.html)

```rust
impl<T> core::any::Any for engine::BitmapGlyphRect where T: 'static + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.Borrow.html)

```rust
impl<T> core::borrow::Borrow<T> for engine::BitmapGlyphRect where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.BorrowMut.html)

```rust
impl<T> core::borrow::BorrowMut<T> for engine::BitmapGlyphRect where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.From.html)

```rust
impl<T> core::convert::From<T> for engine::BitmapGlyphRect
```

</details>



## Continue

Related types: [BitmapFontData](/reference/bitmap-font-data/), [BitmapFontDataBuilder](/reference/bitmap-font-data-builder/), [BitmapFontPageData](/reference/bitmap-font-page-data/), [BitmapGlyph](/reference/bitmap-glyph/).

[Advanced text](/advanced/advanced-text/) covers bitmap-font construction and current text limits. [Text and fonts](/concepts/text-fonts/) explains how the resulting Font is used.
