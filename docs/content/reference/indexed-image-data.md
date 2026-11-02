+++
title = "IndexedImageData"
[extra]
generated_by = "docs-generator"
+++

`IndexedImageData` validates a tightly packed index byte for every pixel. Its bytes refer to positions in a palette; they are not luminance values or an automatically uploaded one-channel image.

Construction checks nonzero dimensions and buffer length. Palette-index bounds are checked later against the chosen palette during variant conversion, allowing one source to participate in several color schemes.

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

<a id="api-engine-3a-3aIndexedImageData"></a>

## API: `engine::IndexedImageData`

```rust
struct IndexedImageData
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/indexed.rs#L55)

Available in the checked configurations: libretro, native, wasm.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::IndexedImageData::height](#api-engine-3a-3aIndexedImageData-3a-3aheight) | <code>fn height(&amp;self) -&gt; u32</code> | Returns the source height in pixels, before any variant or retained-item transform. |
| [engine::IndexedImageData::indices](#api-engine-3a-3aIndexedImageData-3a-3aindices) | <code>fn indices(&amp;self) -&gt; &amp;[u8]</code> | Borrows the row-major index bytes. Editing a copied buffer does not mutate an existing renderer-owned indexed source. |
| [engine::IndexedImageData::new](#api-engine-3a-3aIndexedImageData-3a-3anew) | <code>fn new(width: u32, height: u32, indices: alloc::vec::Vec&lt;u8&gt;) -&gt; engine::Result&lt;Self&gt;</code> | Checks nonzero dimensions and one byte per pixel. Each byte is a palette index; its palette bounds are validated during conversion. |
| [engine::IndexedImageData::shrunk_to_fit](#api-engine-3a-3aIndexedImageData-3a-3ashrunk-5fto-5ffit) | <code>fn shrunk_to_fit(&amp;self, max_side: u32) -&gt; engine::Result&lt;Self&gt;</code> | A copy no wider or taller than `max_side`, keeping the aspect ratio. |
| [engine::IndexedImageData::width](#api-engine-3a-3aIndexedImageData-3a-3awidth) | <code>fn width(&amp;self) -&gt; u32</code> | Returns the source width in pixels, before any variant or retained-item transform. |

<a id="api-engine-3a-3aIndexedImageData-3a-3aheight"></a>

#### `engine::IndexedImageData::height`

```rust
fn height(&self) -> u32
```

Implementation bounds:

```rust
impl engine::IndexedImageData
```

Returns the source height in pixels, before any variant or retained-item transform.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/indexed.rs#L84)

<a id="api-engine-3a-3aIndexedImageData-3a-3aindices"></a>

#### `engine::IndexedImageData::indices`

```rust
fn indices(&self) -> &[u8]
```

Implementation bounds:

```rust
impl engine::IndexedImageData
```

Borrows the row-major index bytes. Editing a copied buffer does not mutate an existing renderer-owned indexed source.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/indexed.rs#L88)

<a id="api-engine-3a-3aIndexedImageData-3a-3anew"></a>

#### `engine::IndexedImageData::new`

```rust
fn new(width: u32, height: u32, indices: alloc::vec::Vec<u8>) -> engine::Result<Self>
```

Implementation bounds:

```rust
impl engine::IndexedImageData
```

Checks nonzero dimensions and one byte per pixel. Each byte is a palette index; its palette bounds are validated during conversion.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/indexed.rs#L62)

<a id="api-engine-3a-3aIndexedImageData-3a-3ashrunk-5fto-5ffit"></a>

#### `engine::IndexedImageData::shrunk_to_fit`

```rust
fn shrunk_to_fit(&self, max_side: u32) -> engine::Result<Self>
```

Implementation bounds:

```rust
impl engine::IndexedImageData
```

A copy no wider or taller than `max_side`, keeping the aspect ratio.

Palette indices cannot be averaged, so each new pixel copies the
original pixel at its center (like `ShrinkFilter::Nearest`). An image
that already fits is returned unchanged. The engine never shrinks
images by itself.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/indexed.rs#L98)

<a id="api-engine-3a-3aIndexedImageData-3a-3awidth"></a>

#### `engine::IndexedImageData::width`

```rust
fn width(&self) -> u32
```

Implementation bounds:

```rust
impl engine::IndexedImageData
```

Returns the source width in pixels, before any variant or retained-item transform.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/indexed.rs#L80)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::IndexedImageData
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::IndexedImageData
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::IndexedImageData
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::IndexedImageData
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::IndexedImageData
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::IndexedImageData
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::IndexedImageData
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::IndexedImageData
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::IndexedImageData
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

Related types: [Image](/reference/image/), [ImageData](/reference/image-data/), [IndexedImage](/reference/indexed-image/), [Palette](/reference/palette/).

[Images and palettes](/concepts/images-palettes/) explains image routes and indexed conversion. [Release a scene](/tutorials/release-a-scene/) demonstrates explicit resource cleanup.
