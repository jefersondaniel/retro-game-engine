+++
title = "IndexedImageData"
[extra]
generated_by = "docs-generator"
+++

`IndexedImageData` validates a tightly packed index byte for every pixel. Its bytes refer to positions in a palette; they are not luminance values or an automatically uploaded one-channel image.

Construction checks nonzero dimensions and buffer length. Palette-index bounds are checked later against the chosen palette during variant conversion, allowing one source to participate in several color schemes.

`IndexedImageView` is the same image in a buffer the game keeps. `Renderer::create_indexed_image_from_view`, `create_indexed_image_in_from_view` and `try_create_indexed_image_in_from_view` copy its indices before they return, so a loader that makes many indexed images in a row decodes each into one buffer instead of a new `Vec` per image. Either form takes `with_largest_index`: a decoder that knows the largest index it wrote gives it, and the renderer no longer reads every pixel to find it. Palettes are checked against that value. Too high, a palette that covers the image may be refused; too low, a palette too short for some pixels may be accepted, and those pixels draw as transparent black. The value is trusted in every build; to check it, compare it with the pixels in your own tests.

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

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/indexed.rs#L63)

Available in the checked configurations: libretro, native, wasm.

An indexed image's size and palette indices, one byte per pixel, row by
row, owned. To create many indexed images from one buffer the caller
keeps, use `IndexedImageView`.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::IndexedImageData::height](#api-engine-3a-3aIndexedImageData-3a-3aheight) | <code>fn height(&amp;self) -&gt; u32</code> | Returns the source height in pixels, before any variant or retained-item transform. |
| [engine::IndexedImageData::indices](#api-engine-3a-3aIndexedImageData-3a-3aindices) | <code>fn indices(&amp;self) -&gt; &amp;[u8]</code> | Borrows the row-major index bytes. Editing a copied buffer does not mutate an existing renderer-owned indexed source. |
| [engine::IndexedImageData::new](#api-engine-3a-3aIndexedImageData-3a-3anew) | <code>fn new(width: u32, height: u32, indices: alloc::vec::Vec&lt;u8&gt;) -&gt; engine::Result&lt;Self&gt;</code> | Checks nonzero dimensions and one byte per pixel. Each byte is a palette index; its palette bounds are validated during conversion. |
| [engine::IndexedImageData::shrunk_to_fit](#api-engine-3a-3aIndexedImageData-3a-3ashrunk-5fto-5ffit) | <code>fn shrunk_to_fit(&amp;self, max_side: u32) -&gt; engine::Result&lt;Self&gt;</code> | A copy no wider or taller than `max_side`, keeping the aspect ratio. |
| [engine::IndexedImageData::width](#api-engine-3a-3aIndexedImageData-3a-3awidth) | <code>fn width(&amp;self) -&gt; u32</code> | Returns the source width in pixels, before any variant or retained-item transform. |
| [engine::IndexedImageData::with_largest_index](#api-engine-3a-3aIndexedImageData-3a-3awith-5flargest-5findex) | <code>fn with_largest_index(self, largest_index: u8) -&gt; Self</code> | The same image, with the largest index any of its pixels holds given by a caller that knows it, so the renderer doesn't read every pixel to find it. What a wrong value does is in `IndexedImageView::with_largest_index`. |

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

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/indexed.rs#L95)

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

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/indexed.rs#L99)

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

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/indexed.rs#L72)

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
images by itself. A largest index given with `with_largest_index`
stays: the copy's pixels are some of the original's.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/indexed.rs#L110)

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

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/indexed.rs#L91)

<a id="api-engine-3a-3aIndexedImageData-3a-3awith-5flargest-5findex"></a>

#### `engine::IndexedImageData::with_largest_index`

```rust
fn with_largest_index(self, largest_index: u8) -> Self
```

Implementation bounds:

```rust
impl engine::IndexedImageData
```

The same image, with the largest index any of its pixels holds given
by a caller that knows it, so the renderer doesn't read every pixel to
find it. What a wrong value does is in
`IndexedImageView::with_largest_index`.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/indexed.rs#L86)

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



<a id="api-engine-3a-3aIndexedImageView"></a>

## API: `engine::IndexedImageView`

```rust
struct IndexedImageView<'a>
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/indexed.rs#L149)

Available in the checked configurations: libretro, native, wasm.

An indexed image's size and palette indices in a buffer the caller keeps,
for a caller that makes many indexed images in a row, such as one that
decodes its own image format. `IndexedImageData` owns its indices, so each
image needs a buffer of its own; with a view, the caller decodes every
image into one buffer it reuses. `Renderer::create_indexed_image_from_view`
and the atlas calls taking a view copy the indices, into a page of the
atlas or a texture of the image's own, before they return, so the buffer
is the caller's again as soon as the call ends. They create the same
image as their `IndexedImageData` forms.

The indices are one byte per pixel, row by row, `width * height` of them.

### Owner operations

| Operation | Signature | Description |
| --- | --- | --- |
| [`engine::Renderer::create_indexed_image_from_view`](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3acreate-5findexed-5fimage-5ffrom-5fview) | <code>fn create_indexed_image_from_view(&amp;mut self, image: engine::IndexedImageView&lt;'_&gt;) -&gt; engine::Result&lt;engine::IndexedImage&gt;</code> | `create_indexed_image` from indices the caller keeps: they are copied before this returns, so one buffer can be decoded into and lent again for each image of a long run (ADR 0091). The image is the same as the one `IndexedImageData` with those indices makes. |
| [`engine::Renderer::create_indexed_image_in_from_view`](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3acreate-5findexed-5fimage-5fin-5ffrom-5fview) | <code>fn create_indexed_image_in_from_view(&amp;mut self, atlas: engine::Atlas, image: engine::IndexedImageView&lt;'_&gt;) -&gt; engine::Result&lt;engine::IndexedImage&gt;</code> | `create_indexed_image_in` from indices the caller keeps: they are copied into a page, or into a texture of the image's own when it is too large for one, before this returns (ADR 0091). The image is the same as the one `IndexedImageData` with those indices makes. |
| [`engine::Renderer::try_create_indexed_image_in_from_view`](@/reference/renderer.md#api-engine-3a-3aRenderer-3a-3atry-5fcreate-5findexed-5fimage-5fin-5ffrom-5fview) | <code>fn try_create_indexed_image_in_from_view&lt;'a&gt;(&amp;mut self, atlas: engine::Atlas, image: engine::IndexedImageView&lt;'a&gt;, most_total_bytes: u64) -&gt; engine::Result&lt;engine::AtlasAdmission&lt;engine::IndexedImage, engine::IndexedImageView&lt;'a&gt;&gt;&gt;</code> | `try_create_indexed_image_in` from indices the caller keeps, as `create_indexed_image_in_from_view` takes them. On `Full` the view comes back, and nothing was copied. |

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::IndexedImageView::height](#api-engine-3a-3aIndexedImageView-3a-3aheight) | <code>fn height(&amp;self) -&gt; u32</code> | The image's height in pixels. |
| [engine::IndexedImageView::indices](#api-engine-3a-3aIndexedImageView-3a-3aindices) | <code>fn indices(&amp;self) -&gt; &amp;'a [u8]</code> | The lent indices, one byte per pixel, row by row. They stay the caller's: the renderer keeps a copy, so changing the buffer after a create call returns changes no image. |
| [engine::IndexedImageView::new](#api-engine-3a-3aIndexedImageView-3a-3anew) | <code>fn new(width: u32, height: u32, indices: &amp;'a [u8]) -&gt; engine::Result&lt;Self&gt;</code> | A view of `indices` as a `width` x `height` image, checked as `IndexedImageData::new` checks its buffer. |
| [engine::IndexedImageView::width](#api-engine-3a-3aIndexedImageView-3a-3awidth) | <code>fn width(&amp;self) -&gt; u32</code> | The image's width in pixels. |
| [engine::IndexedImageView::with_largest_index](#api-engine-3a-3aIndexedImageView-3a-3awith-5flargest-5findex) | <code>fn with_largest_index(self, largest_index: u8) -&gt; Self</code> | The same view, with the largest index any of its pixels holds given by a caller that knows it, such as a decoder that wrote every pixel. Without it the renderer reads every pixel to find it when the image is created. |

<a id="api-engine-3a-3aIndexedImageView-3a-3aheight"></a>

#### `engine::IndexedImageView::height`

```rust
fn height(&self) -> u32
```

Implementation bounds:

```rust
impl<'a> engine::IndexedImageView<'a>
```

The image's height in pixels.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/indexed.rs#L201)

<a id="api-engine-3a-3aIndexedImageView-3a-3aindices"></a>

#### `engine::IndexedImageView::indices`

```rust
fn indices(&self) -> &'a [u8]
```

Implementation bounds:

```rust
impl<'a> engine::IndexedImageView<'a>
```

The lent indices, one byte per pixel, row by row. They stay the
caller's: the renderer keeps a copy, so changing the buffer after a
create call returns changes no image.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/indexed.rs#L208)

<a id="api-engine-3a-3aIndexedImageView-3a-3anew"></a>

#### `engine::IndexedImageView::new`

```rust
fn new(width: u32, height: u32, indices: &'a [u8]) -> engine::Result<Self>
```

Implementation bounds:

```rust
impl<'a> engine::IndexedImageView<'a>
```

A view of `indices` as a `width` x `height` image, checked as
`IndexedImageData::new` checks its buffer.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/indexed.rs#L159)

<a id="api-engine-3a-3aIndexedImageView-3a-3awidth"></a>

#### `engine::IndexedImageView::width`

```rust
fn width(&self) -> u32
```

Implementation bounds:

```rust
impl<'a> engine::IndexedImageView<'a>
```

The image's width in pixels.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/indexed.rs#L196)

<a id="api-engine-3a-3aIndexedImageView-3a-3awith-5flargest-5findex"></a>

#### `engine::IndexedImageView::with_largest_index`

```rust
fn with_largest_index(self, largest_index: u8) -> Self
```

Implementation bounds:

```rust
impl<'a> engine::IndexedImageView<'a>
```

The same view, with the largest index any of its pixels holds given
by a caller that knows it, such as a decoder that wrote every pixel.
Without it the renderer reads every pixel to find it when the image is
created.

The largest index is what `Renderer::palette_variant` and
`update_palette_variant` check a palette against: it must have more
colors than the largest index, except that any palette goes with an
image whose largest index is 0 under `MaskPolicy::Index0Transparent`.
Nothing else reads it. So a wrong value does this:

- **Too high:** the check is stricter. A palette that has a color for
  every index the image holds may be refused; nothing else changes.
- **Too low:** a palette too short for some pixels may be accepted.
  Those pixels draw as transparent black, which every palette row
  holds past its palette's end. Nothing reads outside a palette row,
  and nothing panics.

The value is trusted in every build, so debug and release builds
draw a wrong value alike. A caller that wants it checked compares it
with its pixels in its own tests.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer/indexed.rs#L190)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl<'a> core::clone::Clone for engine::IndexedImageView<'a>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl<'a> core::cmp::Eq for engine::IndexedImageView<'a>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl<'a> core::cmp::PartialEq for engine::IndexedImageView<'a>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl<'a> core::fmt::Debug for engine::IndexedImageView<'a>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl<'a> core::marker::Copy for engine::IndexedImageView<'a>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl<'a> core::marker::Send for engine::IndexedImageView<'a>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl<'a> core::marker::Sync for engine::IndexedImageView<'a>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl<'a> core::marker::Unpin for engine::IndexedImageView<'a>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl<'a> core::panic::RefUnwindSafe for engine::IndexedImageView<'a>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl<'a> core::panic::UnwindSafe for engine::IndexedImageView<'a>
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

Related types: [Image](@/reference/image.md), [ImageData](@/reference/image-data.md), [IndexedImage](@/reference/indexed-image.md), [Palette](@/reference/palette.md).

[Images and palettes](@/concepts/images-palettes.md) explains image routes and indexed conversion. [Release a scene](@/tutorials/release-a-scene.md) demonstrates explicit resource cleanup.
