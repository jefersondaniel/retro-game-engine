+++
title = "BitmapFontPageData"
[extra]
generated_by = "docs-generator"
+++

`BitmapFontPageData` holds one immutable RGBA bitmap-font page identified by BitmapFontPageId. Pages can be supplied directly as RGBA pixels or converted from indexed bytes and a palette.

Indexed conversion applies the declared masking/color policy and validates palette lookups. Buffer lengths must match nonzero page dimensions. Page IDs are font-local metadata keys; they are not renderer texture identifiers.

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

<a id="api-engine-3a-3aBitmapFontPageData"></a>

## API: `engine::BitmapFontPageData`

```rust
struct BitmapFontPageData
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/font/bitmap.rs#L245)

Available in the checked configurations: libretro, native, wasm.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::BitmapFontPageData::alpha_mode](#api-engine-3a-3aBitmapFontPageData-3a-3aalpha-5fmode) | <code>fn alpha_mode(&amp;self) -&gt; engine::AlphaMode</code> | Whether the page's RGBA pixels are straight or premultiplied. |
| [engine::BitmapFontPageData::dimensions](#api-engine-3a-3aBitmapFontPageData-3a-3adimensions) | <code>fn dimensions(&amp;self) -&gt; engine::UVec2</code> | Returns source-page pixel dimensions used for glyph rectangle containment checks. |
| [engine::BitmapFontPageData::id](#api-engine-3a-3aBitmapFontPageData-3a-3aid) | <code>fn id(&amp;self) -&gt; engine::BitmapFontPageId</code> | Returns the font-local page key. It is distinct from a renderer texture identity. |
| [engine::BitmapFontPageData::indexed](#api-engine-3a-3aBitmapFontPageData-3a-3aindexed) | <code>fn indexed(id: engine::BitmapFontPageId, dimensions: engine::UVec2, indices: alloc::vec::Vec&lt;u8&gt;, palette: engine::Palette, color_mode: engine::BitmapFontColorMode) -&gt; engine::Result&lt;Self&gt;</code> | Converts index bytes with the supplied palette and masking/modulation policy into retained RGBA data. Validates dimensions, buffer size and every unmasked palette reference. |
| [engine::BitmapFontPageData::indices](#api-engine-3a-3aBitmapFontPageData-3a-3aindices) | <code>fn indices(&amp;self) -&gt; core::option::Option&lt;&amp;[u8]&gt;</code> | The page's palette indices, one byte per pixel, when it is drawn by palette lookup (`BitmapFontColorMode::palette_lookup`). |
| [engine::BitmapFontPageData::premultiplied_rgba](#api-engine-3a-3aBitmapFontPageData-3a-3apremultiplied-5frgba) | <code>fn premultiplied_rgba(id: engine::BitmapFontPageId, dimensions: engine::UVec2, rgba: alloc::vec::Vec&lt;u8&gt;) -&gt; engine::Result&lt;Self&gt;</code> | A page of RGBA8 pixels whose colors are already multiplied by their alpha (`AlphaMode::Premultiplied`). Sampled linearly, a glyph's transparent texels then add nothing to the colors beside them. |
| [engine::BitmapFontPageData::rgba](#api-engine-3a-3aBitmapFontPageData-3a-3argba) | <code>fn rgba(id: engine::BitmapFontPageId, dimensions: engine::UVec2, rgba: alloc::vec::Vec&lt;u8&gt;) -&gt; engine::Result&lt;Self&gt;</code> | A page of straight-alpha RGBA8 pixels. |
| [engine::BitmapFontPageData::rgba_pixels](#api-engine-3a-3aBitmapFontPageData-3a-3argba-5fpixels) | <code>fn rgba_pixels(&amp;self) -&gt; &amp;[u8]</code> | The page's RGBA pixels. Empty for a page drawn by palette lookup, whose pixels are `indices`. |

<a id="api-engine-3a-3aBitmapFontPageData-3a-3aalpha-5fmode"></a>

#### `engine::BitmapFontPageData::alpha_mode`

```rust
fn alpha_mode(&self) -> engine::AlphaMode
```

Implementation bounds:

```rust
impl engine::BitmapFontPageData
```

Whether the page's RGBA pixels are straight or premultiplied.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/font/bitmap.rs#L400)

<a id="api-engine-3a-3aBitmapFontPageData-3a-3adimensions"></a>

#### `engine::BitmapFontPageData::dimensions`

```rust
fn dimensions(&self) -> engine::UVec2
```

Implementation bounds:

```rust
impl engine::BitmapFontPageData
```

Returns source-page pixel dimensions used for glyph rectangle containment checks.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/font/bitmap.rs#L389)

<a id="api-engine-3a-3aBitmapFontPageData-3a-3aid"></a>

#### `engine::BitmapFontPageData::id`

```rust
fn id(&self) -> engine::BitmapFontPageId
```

Implementation bounds:

```rust
impl engine::BitmapFontPageData
```

Returns the font-local page key. It is distinct from a renderer texture identity.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/font/bitmap.rs#L385)

<a id="api-engine-3a-3aBitmapFontPageData-3a-3aindexed"></a>

#### `engine::BitmapFontPageData::indexed`

```rust
fn indexed(id: engine::BitmapFontPageId, dimensions: engine::UVec2, indices: alloc::vec::Vec<u8>, palette: engine::Palette, color_mode: engine::BitmapFontColorMode) -> engine::Result<Self>
```

Implementation bounds:

```rust
impl engine::BitmapFontPageData
```

Converts index bytes with the supplied palette and masking/modulation policy into retained RGBA data. Validates dimensions, buffer size and every unmasked palette reference.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/font/bitmap.rs#L265)

<a id="api-engine-3a-3aBitmapFontPageData-3a-3aindices"></a>

#### `engine::BitmapFontPageData::indices`

```rust
fn indices(&self) -> core::option::Option<&[u8]>
```

Implementation bounds:

```rust
impl engine::BitmapFontPageData
```

The page's palette indices, one byte per pixel, when it is drawn by
palette lookup (`BitmapFontColorMode::palette_lookup`).

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/font/bitmap.rs#L406)

<a id="api-engine-3a-3aBitmapFontPageData-3a-3apremultiplied-5frgba"></a>

#### `engine::BitmapFontPageData::premultiplied_rgba`

```rust
fn premultiplied_rgba(id: engine::BitmapFontPageId, dimensions: engine::UVec2, rgba: alloc::vec::Vec<u8>) -> engine::Result<Self>
```

Implementation bounds:

```rust
impl engine::BitmapFontPageData
```

A page of RGBA8 pixels whose colors are already multiplied by their
alpha (`AlphaMode::Premultiplied`). Sampled linearly, a glyph's
transparent texels then add nothing to the colors beside them.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/font/bitmap.rs#L339)

<a id="api-engine-3a-3aBitmapFontPageData-3a-3argba"></a>

#### `engine::BitmapFontPageData::rgba`

```rust
fn rgba(id: engine::BitmapFontPageId, dimensions: engine::UVec2, rgba: alloc::vec::Vec<u8>) -> engine::Result<Self>
```

Implementation bounds:

```rust
impl engine::BitmapFontPageData
```

A page of straight-alpha RGBA8 pixels.

Builds a page from exactly four RGBA bytes per pixel with nonzero dimensions. The page ID connects glyphs to this data inside a font.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/font/bitmap.rs#L332)

<a id="api-engine-3a-3aBitmapFontPageData-3a-3argba-5fpixels"></a>

#### `engine::BitmapFontPageData::rgba_pixels`

```rust
fn rgba_pixels(&self) -> &[u8]
```

Implementation bounds:

```rust
impl engine::BitmapFontPageData
```

The page's RGBA pixels. Empty for a page drawn by palette lookup,
whose pixels are `indices`.

Borrows the immutable converted RGBA bytes without re-running indexed conversion.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/font/bitmap.rs#L395)

### Engine trait implementations

| Member | Signature | Description |
| --- | --- | --- |
| [engine::BitmapFontPageData::impl::core::fmt::Debug::fmt](#api-engine-3a-3aBitmapFontPageData-3a-3aimpl-3a-3acore-3a-3afmt-3a-3aDebug-3a-3afmt) | <code>fn fmt(&amp;self, f: &amp;mut core::fmt::Formatter&lt;'_&gt;) -&gt; core::fmt::Result</code> | Formats this value for diagnostics. Debug output may expose runtime IDs or metadata, but is not a stable serialization format or a way to reconstruct resource ownership. |

<a id="api-engine-3a-3aBitmapFontPageData-3a-3aimpl-3a-3acore-3a-3afmt-3a-3aDebug-3a-3afmt"></a>

#### `engine::BitmapFontPageData::impl::core::fmt::Debug::fmt`

```rust
fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result
```

Implementation bounds:

```rust
impl core::fmt::Debug for engine::BitmapFontPageData
```

Formats this value for diagnostics. Debug output may expose runtime IDs or metadata, but is not a stable serialization format or a way to reconstruct resource ownership.

[Trait documentation: `core::fmt::Debug`](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/font/bitmap.rs#L424)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::BitmapFontPageData
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::BitmapFontPageData
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::BitmapFontPageData
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::BitmapFontPageData
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::BitmapFontPageData
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::BitmapFontPageData
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::BitmapFontPageData
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::BitmapFontPageData
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::BitmapFontPageData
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

Related types: [BitmapFontData](/reference/bitmap-font-data/), [BitmapFontDataBuilder](/reference/bitmap-font-data-builder/), [BitmapGlyph](/reference/bitmap-glyph/), [BitmapFontColorMode](/reference/bitmap-font-color-mode/).

[Advanced text](/advanced/advanced-text/) covers bitmap-font construction and current text limits. [Text and fonts](/concepts/text-fonts/) explains how the resulting Font is used.
