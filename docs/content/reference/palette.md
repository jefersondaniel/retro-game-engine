+++
title = "Palette"
[extra]
generated_by = "docs-generator"
+++

`Palette` is an ordered collection of one to 256 finite colors used to interpret indexed pixels. Each source byte selects a color by position; changing the order changes the meaning of existing indexed content.

The palette is pure data. The renderer stores it, with the mask applied, as a palette row shared by every variant with the same colors and policy, so many variants of one palette keep one copy of it. Creating a variant validates every unmasked index, so a short palette cannot silently read beyond its colors.

Cloning a palette is cheap: clones share their colors. Build each palette once and clone it for every variant, rather than calling `from_colors` again. Palettes with the same colors count as the same palette however they were built, so a rebuilt one still shares a row; it just costs the time to build.

`Renderer::palette_memory` tells what the rows take: the renderer's palette pages, 256 rows each, and how many rows some variant uses now. A row comes free for another palette when its last variant goes, but pages stay once made, so the pages hold the most rows ever used at once.

## Use it

The example shows this data or handle in its owner workflow. Retain source handles if your scene must later release or recolor them.

The checked example uses `use engine::prelude::*;`. Functions receiving
`FrameContext`, layers or handles run inside an initialized game callback; the
parameters identify setup supplied by the caller.

<!-- BEGIN COMPILED: reference-palette -->

```rust
pub struct PaletteResources {
    pub source: IndexedImage,
    pub variant: PaletteVariant,
}
pub fn palette_image(ctx: &mut FrameContext<'_>) -> anyhow::Result<PaletteResources> {
    let source = ctx
        .renderer
        .create_indexed_image(IndexedImageData::new(2, 1, vec![0, 1])?)?;
    let palette = Palette::from_colors(vec![Color::BLACK, Color::WHITE])?;
    let variant = ctx
        .renderer
        .palette_variant(source, palette, MaskPolicy::Index0Transparent)?;
    Ok(PaletteResources { source, variant })
}
```
<!-- END COMPILED: reference-palette -->

<a id="api-engine-3a-3aPalette"></a>

## API: `engine::Palette`

```rust
struct Palette
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/indexed.rs#L122)

Available in the checked configurations: libretro, native, wasm.

An ordered list of 1 to 256 finite colors for drawing indexed images.

Cloning is cheap and shares the colors, so build a palette once and clone
it for each `palette_variant` call. Palettes with the same colors are equal
however they were built, and share one palette row.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::Palette::colors](#api-engine-3a-3aPalette-3a-3acolors) | <code>fn colors(&amp;self) -&gt; &amp;[engine::Color]</code> | Borrows the ordered color entries without modifying an existing variant. Rebuild or explicitly update a variant to change shared rendering. |
| [engine::Palette::from_colors](#api-engine-3a-3aPalette-3a-3afrom-5fcolors) | <code>fn from_colors(colors: impl core::convert::Into&lt;alloc::vec::Vec&lt;engine::Color&gt;&gt;) -&gt; engine::Result&lt;Self&gt;</code> | Builds an ordered palette of one to 256 finite colors. Position determines the meaning of each indexed byte; invalid palette lengths or nonfinite channels return an error. |
| [engine::Palette::is_empty](#api-engine-3a-3aPalette-3a-3ais-5fempty) | <code>fn is_empty(&amp;self) -&gt; bool</code> | Reports whether the palette has no entries. Validated public construction rejects empty palettes, so a successfully constructed palette is nonempty. |
| [engine::Palette::len](#api-engine-3a-3aPalette-3a-3alen) | <code>fn len(&amp;self) -&gt; usize</code> | Returns the number of defined color entries, which bounds every unmasked palette lookup. |

<a id="api-engine-3a-3aPalette-3a-3acolors"></a>

#### `engine::Palette::colors`

```rust
fn colors(&self) -> &[engine::Color]
```

Implementation bounds:

```rust
impl engine::Palette
```

Borrows the ordered color entries without modifying an existing variant. Rebuild or explicitly update a variant to change shared rendering.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/indexed.rs#L158)

<a id="api-engine-3a-3aPalette-3a-3afrom-5fcolors"></a>

#### `engine::Palette::from_colors`

```rust
fn from_colors(colors: impl core::convert::Into<alloc::vec::Vec<engine::Color>>) -> engine::Result<Self>
```

Implementation bounds:

```rust
impl engine::Palette
```

Builds an ordered palette of one to 256 finite colors. Position determines the meaning of each indexed byte; invalid palette lengths or nonfinite channels return an error.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/indexed.rs#L132)

<a id="api-engine-3a-3aPalette-3a-3ais-5fempty"></a>

#### `engine::Palette::is_empty`

```rust
fn is_empty(&self) -> bool
```

Implementation bounds:

```rust
impl engine::Palette
```

Reports whether the palette has no entries. Validated public construction rejects empty palettes, so a successfully constructed palette is nonempty.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/indexed.rs#L154)

<a id="api-engine-3a-3aPalette-3a-3alen"></a>

#### `engine::Palette::len`

```rust
fn len(&self) -> usize
```

Implementation bounds:

```rust
impl engine::Palette
```

Returns the number of defined color entries, which bounds every unmasked palette lookup.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/indexed.rs#L150)

### Engine trait implementations

| Member | Signature | Description |
| --- | --- | --- |
| [engine::Palette::impl::core::cmp::PartialEq::eq](#api-engine-3a-3aPalette-3a-3aimpl-3a-3acore-3a-3acmp-3a-3aPartialEq-3a-3aeq) | <code>fn eq(&amp;self, other: &amp;Self) -&gt; bool</code> | Implementation of [core::cmp::PartialEq](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html). |
| [engine::Palette::impl::core::fmt::Debug::fmt](#api-engine-3a-3aPalette-3a-3aimpl-3a-3acore-3a-3afmt-3a-3aDebug-3a-3afmt) | <code>fn fmt(&amp;self, f: &amp;mut core::fmt::Formatter&lt;'_&gt;) -&gt; core::fmt::Result</code> | Formats this value for diagnostics. Debug output may expose runtime IDs or metadata, but is not a stable serialization format or a way to reconstruct resource ownership. |
| [engine::Palette::impl::core::hash::Hash::hash](#api-engine-3a-3aPalette-3a-3aimpl-3a-3acore-3a-3ahash-3a-3aHash-3a-3ahash) | <code>fn hash&lt;H: core::hash::Hasher&gt;(&amp;self, state: &amp;mut H)</code> | Hashes the palette’s ordered channel-bit identity used by variant cache keys. Color order matters because indexed pixels select entries by position. |

<a id="api-engine-3a-3aPalette-3a-3aimpl-3a-3acore-3a-3acmp-3a-3aPartialEq-3a-3aeq"></a>

#### `engine::Palette::impl::core::cmp::PartialEq::eq`

```rust
fn eq(&self, other: &Self) -> bool
```

Implementation bounds:

```rust
impl core::cmp::PartialEq for engine::Palette
```



[Trait documentation: `core::cmp::PartialEq`](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/indexed.rs#L200)

<a id="api-engine-3a-3aPalette-3a-3aimpl-3a-3acore-3a-3afmt-3a-3aDebug-3a-3afmt"></a>

#### `engine::Palette::impl::core::fmt::Debug::fmt`

```rust
fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result
```

Implementation bounds:

```rust
impl core::fmt::Debug for engine::Palette
```

Formats this value for diagnostics. Debug output may expose runtime IDs or metadata, but is not a stable serialization format or a way to reconstruct resource ownership.

[Trait documentation: `core::fmt::Debug`](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/indexed.rs#L189)

<a id="api-engine-3a-3aPalette-3a-3aimpl-3a-3acore-3a-3ahash-3a-3aHash-3a-3ahash"></a>

#### `engine::Palette::impl::core::hash::Hash::hash`

```rust
fn hash<H: core::hash::Hasher>(&self, state: &mut H)
```

Implementation bounds:

```rust
impl core::hash::Hash for engine::Palette
```

Hashes the palette’s ordered channel-bit identity used by variant cache keys. Color order matters because indexed pixels select entries by position.

[Trait documentation: `core::hash::Hash`](https://doc.rust-lang.org/stable/core/hash/trait.Hash.html)

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/indexed.rs#L218)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::Palette
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::Palette
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::Palette
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::Palette
```

[Trait documentation](https://doc.rust-lang.org/stable/core/hash/trait.Hash.html)

```rust
impl core::hash::Hash for engine::Palette
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::Palette
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::Palette
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::Palette
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::Palette
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::Palette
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



<a id="api-engine-3a-3aPaletteMemory"></a>

## API: `engine::PaletteMemory`

```rust
struct PaletteMemory
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/palette_rows.rs#L47)

Available in the checked configurations: libretro, native, wasm.

What the renderer's palette pages take: every palette variant's palette is
a row of one, shared by every variant with the same palette and mask.
Pages stay once made, so `page_bytes` is the most rows ever used at once,
rounded up to whole pages (ADR 0070).

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::PaletteMemory::field::page_bytes](#api-engine-3a-3aPaletteMemory-3a-3afield-3a-3apage-5fbytes) | <code>page_bytes: u64</code> | Bytes of the palette pages. |
| [engine::PaletteMemory::field::rows_in_use](#api-engine-3a-3aPaletteMemory-3a-3afield-3a-3arows-5fin-5fuse) | <code>rows_in_use: u32</code> | Rows some palette variant uses now. |

<a id="api-engine-3a-3aPaletteMemory-3a-3afield-3a-3apage-5fbytes"></a>

#### `engine::PaletteMemory::field::page_bytes`

```rust
page_bytes: u64
```

Bytes of the palette pages.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/palette_rows.rs#L49)

<a id="api-engine-3a-3aPaletteMemory-3a-3afield-3a-3arows-5fin-5fuse"></a>

#### `engine::PaletteMemory::field::rows_in_use`

```rust
rows_in_use: u32
```

Rows some palette variant uses now.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/palette_rows.rs#L51)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::PaletteMemory
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::PaletteMemory
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::PaletteMemory
```

[Trait documentation](https://doc.rust-lang.org/stable/core/default/trait.Default.html)

```rust
impl core::default::Default for engine::PaletteMemory
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::PaletteMemory
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::PaletteMemory
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::PaletteMemory
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::PaletteMemory
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::PaletteMemory
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::PaletteMemory
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::PaletteMemory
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

Related types: [Image](/reference/image/), [ImageData](/reference/image-data/), [IndexedImage](/reference/indexed-image/), [PaletteVariant](/reference/palette-variant/).

[Images and palettes](/concepts/images-palettes/) explains image routes and indexed conversion. [Release a scene](/tutorials/release-a-scene/) demonstrates explicit resource cleanup.
