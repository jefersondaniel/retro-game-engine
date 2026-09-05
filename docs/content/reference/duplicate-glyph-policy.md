+++
title = "DuplicateGlyphPolicy"
[extra]
generated_by = "docs-generator"
+++

`DuplicateGlyphPolicy` decides what a bitmap-font builder does when metadata defines the same character more than once. Reject makes conflicting content visible; KeepFirst and Replace support deliberate merge precedence in game-owned helpers.

Choose the policy before build rather than relying on an undocumented map insertion order. It affects glyph definitions inside one font, not loader registration or shared renderer resource ownership.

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

<a id="api-engine-3a-3aDuplicateGlyphPolicy"></a>

## API: `engine::DuplicateGlyphPolicy`

```rust
enum DuplicateGlyphPolicy
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/font/bitmap.rs#L118)

Available in the checked configurations: android, libretro, native, wasm.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::DuplicateGlyphPolicy::KeepFirst](#api-engine-3a-3aDuplicateGlyphPolicy-3a-3aKeepFirst) | <code>KeepFirst</code> | Retains the earlier definition when later metadata repeats a character, giving the first source precedence. |
| [engine::DuplicateGlyphPolicy::Reject](#api-engine-3a-3aDuplicateGlyphPolicy-3a-3aReject) | <code>Reject</code> | Returns an error when a character is defined more than once. This is the builder default and makes conflicting metadata visible. |
| [engine::DuplicateGlyphPolicy::Replace](#api-engine-3a-3aDuplicateGlyphPolicy-3a-3aReplace) | <code>Replace</code> | Uses the later definition when metadata repeats a character, enabling explicit override precedence. |

<a id="api-engine-3a-3aDuplicateGlyphPolicy-3a-3aKeepFirst"></a>

#### `engine::DuplicateGlyphPolicy::KeepFirst`

```rust
KeepFirst
```

Retains the earlier definition when later metadata repeats a character, giving the first source precedence.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/font/bitmap.rs#L120)

<a id="api-engine-3a-3aDuplicateGlyphPolicy-3a-3aReject"></a>

#### `engine::DuplicateGlyphPolicy::Reject`

```rust
Reject
```

Returns an error when a character is defined more than once. This is the builder default and makes conflicting metadata visible.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/font/bitmap.rs#L119)

<a id="api-engine-3a-3aDuplicateGlyphPolicy-3a-3aReplace"></a>

#### `engine::DuplicateGlyphPolicy::Replace`

```rust
Replace
```

Uses the later definition when metadata repeats a character, enabling explicit override precedence.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/font/bitmap.rs#L121)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::DuplicateGlyphPolicy
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::DuplicateGlyphPolicy
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::DuplicateGlyphPolicy
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::DuplicateGlyphPolicy
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::DuplicateGlyphPolicy
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::DuplicateGlyphPolicy
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::DuplicateGlyphPolicy
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::DuplicateGlyphPolicy
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::DuplicateGlyphPolicy
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::DuplicateGlyphPolicy
```

```rust
impl<Q, K> equivalent::Equivalent<K> for engine::DuplicateGlyphPolicy where Q: core::cmp::Eq + ?core::marker::Sized, K: core::borrow::Borrow<Q> + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.Into.html)

```rust
impl<T, U> core::convert::Into<U> for engine::DuplicateGlyphPolicy where U: core::convert::From<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryFrom.html)

```rust
impl<T, U> core::convert::TryFrom<U> for engine::DuplicateGlyphPolicy where U: core::convert::Into<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryInto.html)

```rust
impl<T, U> core::convert::TryInto<U> for engine::DuplicateGlyphPolicy where U: core::convert::TryFrom<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/alloc/borrow/trait.ToOwned.html)

```rust
impl<T> alloc::borrow::ToOwned for engine::DuplicateGlyphPolicy where T: core::clone::Clone
```

[Trait documentation](https://doc.rust-lang.org/stable/core/any/trait.Any.html)

```rust
impl<T> core::any::Any for engine::DuplicateGlyphPolicy where T: 'static + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.Borrow.html)

```rust
impl<T> core::borrow::Borrow<T> for engine::DuplicateGlyphPolicy where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.BorrowMut.html)

```rust
impl<T> core::borrow::BorrowMut<T> for engine::DuplicateGlyphPolicy where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.From.html)

```rust
impl<T> core::convert::From<T> for engine::DuplicateGlyphPolicy
```

</details>



## Continue

Related types: [BitmapFontData](/reference/bitmap-font-data/), [BitmapFontDataBuilder](/reference/bitmap-font-data-builder/), [BitmapFontPageData](/reference/bitmap-font-page-data/), [BitmapGlyph](/reference/bitmap-glyph/).

[Advanced text](/advanced/advanced-text/) covers bitmap-font construction and current text limits. [Text and fonts](/concepts/text-fonts/) explains how the resulting Font is used.
