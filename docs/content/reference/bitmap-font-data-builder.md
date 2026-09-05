+++
title = "BitmapFontDataBuilder"
[extra]
generated_by = "docs-generator"
+++

`BitmapFontDataBuilder` accumulates pages, glyphs and default spacing before one validation step. It separates parsing order from a finished font, so helper code can collect metadata and report inconsistencies before handing data to Renderer.

The duplicate-glyph policy is explicit and defaults to Reject. Each visible glyph needs valid page/rectangle information. A successful build is pure data readiness, not proof that a particular host's texture limits can install every page.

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

<a id="api-engine-3a-3aBitmapFontDataBuilder"></a>

## API: `engine::BitmapFontDataBuilder`

```rust
struct BitmapFontDataBuilder
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/font/bitmap.rs#L397)

Available in the checked configurations: android, libretro, native, wasm.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::BitmapFontDataBuilder::build](#api-engine-3a-3aBitmapFontDataBuilder-3a-3abuild) | <code>fn build(self) -&gt; engine::Result&lt;engine::BitmapFontData&gt;</code> | Validates native metrics, page identities, glyph bounds/references and spacing before returning immutable font data. Renderer installation still checks active texture caps. |
| [engine::BitmapFontDataBuilder::default_advance_px](#api-engine-3a-3aBitmapFontDataBuilder-3a-3adefault-5fadvance-5fpx) | <code>fn default_advance_px(self, advance: f32) -&gt; Self</code> | Specifies fallback horizontal advance in native font pixels for glyph spacing. The finished font validates finite spacing. |
| [engine::BitmapFontDataBuilder::duplicate_glyphs](#api-engine-3a-3aBitmapFontDataBuilder-3a-3aduplicate-5fglyphs) | <code>fn duplicate_glyphs(self, policy: engine::DuplicateGlyphPolicy) -&gt; Self</code> | Chooses Reject, KeepFirst or Replace for repeated character definitions. This policy does not affect loader registry collisions. |
| [engine::BitmapFontDataBuilder::glyph](#api-engine-3a-3aBitmapFontDataBuilder-3a-3aglyph) | <code>fn glyph(self, glyph: engine::BitmapGlyph) -&gt; Self</code> | Adds one character definition. The chosen duplicate policy resolves repeated characters during build. |
| [engine::BitmapFontDataBuilder::page](#api-engine-3a-3aBitmapFontDataBuilder-3a-3apage) | <code>fn page(self, page: engine::BitmapFontPageData) -&gt; Self</code> | Adds a bitmap page for later glyph reference resolution. Validation at build catches duplicate or missing page relationships. |
| [engine::BitmapFontDataBuilder::space_advance_px](#api-engine-3a-3aBitmapFontDataBuilder-3a-3aspace-5fadvance-5fpx) | <code>fn space_advance_px(self, advance: f32) -&gt; Self</code> | Sets explicit spacing for the space character independently of visible glyph rectangles. |

<a id="api-engine-3a-3aBitmapFontDataBuilder-3a-3abuild"></a>

#### `engine::BitmapFontDataBuilder::build`

```rust
fn build(self) -> engine::Result<engine::BitmapFontData>
```

Implementation bounds:

```rust
impl engine::BitmapFontDataBuilder
```

Validates native metrics, page identities, glyph bounds/references and spacing before returning immutable font data. Renderer installation still checks active texture caps.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/font/bitmap.rs#L432)

<a id="api-engine-3a-3aBitmapFontDataBuilder-3a-3adefault-5fadvance-5fpx"></a>

#### `engine::BitmapFontDataBuilder::default_advance_px`

```rust
fn default_advance_px(self, advance: f32) -> Self
```

Implementation bounds:

```rust
impl engine::BitmapFontDataBuilder
```

Specifies fallback horizontal advance in native font pixels for glyph spacing. The finished font validates finite spacing.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/font/bitmap.rs#L407)

<a id="api-engine-3a-3aBitmapFontDataBuilder-3a-3aduplicate-5fglyphs"></a>

#### `engine::BitmapFontDataBuilder::duplicate_glyphs`

```rust
fn duplicate_glyphs(self, policy: engine::DuplicateGlyphPolicy) -> Self
```

Implementation bounds:

```rust
impl engine::BitmapFontDataBuilder
```

Chooses Reject, KeepFirst or Replace for repeated character definitions. This policy does not affect loader registry collisions.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/font/bitmap.rs#L427)

<a id="api-engine-3a-3aBitmapFontDataBuilder-3a-3aglyph"></a>

#### `engine::BitmapFontDataBuilder::glyph`

```rust
fn glyph(self, glyph: engine::BitmapGlyph) -> Self
```

Implementation bounds:

```rust
impl engine::BitmapFontDataBuilder
```

Adds one character definition. The chosen duplicate policy resolves repeated characters during build.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/font/bitmap.rs#L422)

<a id="api-engine-3a-3aBitmapFontDataBuilder-3a-3apage"></a>

#### `engine::BitmapFontDataBuilder::page`

```rust
fn page(self, page: engine::BitmapFontPageData) -> Self
```

Implementation bounds:

```rust
impl engine::BitmapFontDataBuilder
```

Adds a bitmap page for later glyph reference resolution. Validation at build catches duplicate or missing page relationships.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/font/bitmap.rs#L417)

<a id="api-engine-3a-3aBitmapFontDataBuilder-3a-3aspace-5fadvance-5fpx"></a>

#### `engine::BitmapFontDataBuilder::space_advance_px`

```rust
fn space_advance_px(self, advance: f32) -> Self
```

Implementation bounds:

```rust
impl engine::BitmapFontDataBuilder
```

Sets explicit spacing for the space character independently of visible glyph rectangles.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/font/bitmap.rs#L412)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::BitmapFontDataBuilder
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::BitmapFontDataBuilder
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::BitmapFontDataBuilder
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::BitmapFontDataBuilder
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::BitmapFontDataBuilder
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::BitmapFontDataBuilder
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::BitmapFontDataBuilder
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.Into.html)

```rust
impl<T, U> core::convert::Into<U> for engine::BitmapFontDataBuilder where U: core::convert::From<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryFrom.html)

```rust
impl<T, U> core::convert::TryFrom<U> for engine::BitmapFontDataBuilder where U: core::convert::Into<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryInto.html)

```rust
impl<T, U> core::convert::TryInto<U> for engine::BitmapFontDataBuilder where U: core::convert::TryFrom<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/alloc/borrow/trait.ToOwned.html)

```rust
impl<T> alloc::borrow::ToOwned for engine::BitmapFontDataBuilder where T: core::clone::Clone
```

[Trait documentation](https://doc.rust-lang.org/stable/core/any/trait.Any.html)

```rust
impl<T> core::any::Any for engine::BitmapFontDataBuilder where T: 'static + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.Borrow.html)

```rust
impl<T> core::borrow::Borrow<T> for engine::BitmapFontDataBuilder where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.BorrowMut.html)

```rust
impl<T> core::borrow::BorrowMut<T> for engine::BitmapFontDataBuilder where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.From.html)

```rust
impl<T> core::convert::From<T> for engine::BitmapFontDataBuilder
```

</details>



## Continue

Related types: [BitmapFontData](/reference/bitmap-font-data/), [BitmapFontPageData](/reference/bitmap-font-page-data/), [BitmapGlyph](/reference/bitmap-glyph/), [BitmapFontColorMode](/reference/bitmap-font-color-mode/).

[Advanced text](/advanced/advanced-text/) covers bitmap-font construction and current text limits. [Text and fonts](/concepts/text-fonts/) explains how the resulting Font is used.
