+++
title = "BitmapFontPageId"
[extra]
generated_by = "docs-generator"
+++

`BitmapFontPageId` is the named key connecting glyph metadata to a bitmap-font page. Using a distinct type keeps page numbers from being mistaken for image handles, Unicode characters or glyph offsets.

The numeric value is meaningful inside the font data being built. A glyph referencing a missing page fails validation; constructing an ID does not create a page or allocate a renderer resource.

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

<a id="api-engine-3a-3aBitmapFontPageId"></a>

## API: `engine::BitmapFontPageId`

```rust
struct BitmapFontPageId
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/font/bitmap.rs#L17)

Available in the checked configurations: android, libretro, native, wasm.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::BitmapFontPageId::new](#api-engine-3a-3aBitmapFontPageId-3a-3anew) | <code>const fn new(id: u32) -&gt; Self</code> | Names a page with an application-chosen font-local number. This does not allocate or validate the existence of the page. |
| [engine::BitmapFontPageId::raw](#api-engine-3a-3aBitmapFontPageId-3a-3araw) | <code>const fn raw(self) -&gt; u32</code> | Returns the page's metadata number, useful when translating a game-owned font format. |

<a id="api-engine-3a-3aBitmapFontPageId-3a-3anew"></a>

#### `engine::BitmapFontPageId::new`

```rust
const fn new(id: u32) -> Self
```

Implementation bounds:

```rust
impl engine::BitmapFontPageId
```

Names a page with an application-chosen font-local number. This does not allocate or validate the existence of the page.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/font/bitmap.rs#L20)

<a id="api-engine-3a-3aBitmapFontPageId-3a-3araw"></a>

#### `engine::BitmapFontPageId::raw`

```rust
const fn raw(self) -> u32
```

Implementation bounds:

```rust
impl engine::BitmapFontPageId
```

Returns the page's metadata number, useful when translating a game-owned font format.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/font/bitmap.rs#L24)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::BitmapFontPageId
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::BitmapFontPageId
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::BitmapFontPageId
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::BitmapFontPageId
```

[Trait documentation](https://doc.rust-lang.org/stable/core/hash/trait.Hash.html)

```rust
impl core::hash::Hash for engine::BitmapFontPageId
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::BitmapFontPageId
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::BitmapFontPageId
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::BitmapFontPageId
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::BitmapFontPageId
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::BitmapFontPageId
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::BitmapFontPageId
```

```rust
impl<Q, K> equivalent::Equivalent<K> for engine::BitmapFontPageId where Q: core::cmp::Eq + ?core::marker::Sized, K: core::borrow::Borrow<Q> + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.Into.html)

```rust
impl<T, U> core::convert::Into<U> for engine::BitmapFontPageId where U: core::convert::From<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryFrom.html)

```rust
impl<T, U> core::convert::TryFrom<U> for engine::BitmapFontPageId where U: core::convert::Into<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryInto.html)

```rust
impl<T, U> core::convert::TryInto<U> for engine::BitmapFontPageId where U: core::convert::TryFrom<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/alloc/borrow/trait.ToOwned.html)

```rust
impl<T> alloc::borrow::ToOwned for engine::BitmapFontPageId where T: core::clone::Clone
```

[Trait documentation](https://doc.rust-lang.org/stable/core/any/trait.Any.html)

```rust
impl<T> core::any::Any for engine::BitmapFontPageId where T: 'static + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.Borrow.html)

```rust
impl<T> core::borrow::Borrow<T> for engine::BitmapFontPageId where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.BorrowMut.html)

```rust
impl<T> core::borrow::BorrowMut<T> for engine::BitmapFontPageId where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.From.html)

```rust
impl<T> core::convert::From<T> for engine::BitmapFontPageId
```

</details>



## Continue

Related types: [BitmapFontData](/reference/bitmap-font-data/), [BitmapFontDataBuilder](/reference/bitmap-font-data-builder/), [BitmapFontPageData](/reference/bitmap-font-page-data/), [BitmapGlyph](/reference/bitmap-glyph/).

[Advanced text](/advanced/advanced-text/) covers bitmap-font construction and current text limits. [Text and fonts](/concepts/text-fonts/) explains how the resulting Font is used.
