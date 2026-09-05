+++
title = "ImageData"
[extra]
generated_by = "docs-generator"
+++

`ImageData` holds portable RGBA8 pixels before or independently of renderer installation. It is useful for procedural images, custom loaders and inspecting decoded content without requesting a GPU resource.

The checked constructor requires nonzero dimensions and exactly width × height × 4 bytes. The renderer additionally validates current backend texture limits when installing it. Generic Assets loading returns this pure data; create_image converts it into an owner-managed drawable resource.

## Use it

The example shows this data or handle in its owner workflow. Retain source handles if your scene must later release or recolor them.

The checked example uses `use engine::prelude::*;`. Functions receiving
`FrameContext`, layers or handles run inside an initialized game callback; the
parameters identify setup supplied by the caller.

<!-- BEGIN COMPILED: reference-image-data -->

```rust
pub fn solid_pixel(ctx: &mut FrameContext<'_>) -> anyhow::Result<Image> {
    let data = ImageData::rgba8(1, 1, vec![255, 128, 0, 255])?;
    assert_eq!(data.dimensions(), (1, 1));
    ctx.renderer.create_image(data)
}
```
<!-- END COMPILED: reference-image-data -->

<a id="api-engine-3a-3aImageData"></a>

## API: `engine::ImageData`

```rust
enum ImageData
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/image.rs#L62)

Available in the checked configurations: android, libretro, native, wasm.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::ImageData::Rgba8](#api-engine-3a-3aImageData-3a-3aRgba8) | <code>Rgba8 { width: u32, height: u32, pixels: alloc::sync::Arc&lt;[u8]&gt; }</code> | Straight RGBA pixels with source dimensions and a shared immutable byte allocation. Prefer rgba8 to validate shape before constructing resource data. |
| [engine::ImageData::Rgba8::field::height](#api-engine-3a-3aImageData-3a-3aRgba8-3a-3afield-3a-3aheight) | <code>height: u32</code> | Source-pixel height; a zero dimension is rejected by validated construction or installation. |
| [engine::ImageData::Rgba8::field::pixels](#api-engine-3a-3aImageData-3a-3aRgba8-3a-3afield-3a-3apixels) | <code>pixels: alloc::sync::Arc&lt;[u8]&gt;</code> | Shared immutable straight RGBA8 bytes, four per pixel in row-major order. The data remains CPU-owned rather than a GPU texture handle. |
| [engine::ImageData::Rgba8::field::width](#api-engine-3a-3aImageData-3a-3aRgba8-3a-3afield-3a-3awidth) | <code>width: u32</code> | Source-pixel width; use the checked rgba8 constructor so width, height and byte count remain consistent. |
| [engine::ImageData::dimensions](#api-engine-3a-3aImageData-3a-3adimensions) | <code>fn dimensions(&amp;self) -&gt; (u32, u32)</code> | Returns CPU width and height in source pixels. This is independent of a sprite's scale or projected output size. |
| [engine::ImageData::pixels](#api-engine-3a-3aImageData-3a-3apixels) | <code>fn pixels(&amp;self) -&gt; &amp;[u8]</code> | Borrows tightly packed RGBA8 bytes from the retained CPU payload without allocating a new image. |
| [engine::ImageData::rgba8](#api-engine-3a-3aImageData-3a-3argba8) | <code>fn rgba8(width: u32, height: u32, pixels: alloc::vec::Vec&lt;u8&gt;) -&gt; engine::Result&lt;Self&gt;</code> | Validates nonzero dimensions and exactly four bytes per pixel, then retains the owned RGBA buffer. Renderer installation additionally validates device texture limits. |

<a id="api-engine-3a-3aImageData-3a-3aRgba8"></a>

#### `engine::ImageData::Rgba8`

```rust
Rgba8 { width: u32, height: u32, pixels: alloc::sync::Arc<[u8]> }
```

Straight RGBA pixels with source dimensions and a shared immutable byte allocation. Prefer rgba8 to validate shape before constructing resource data.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/image.rs#L63)

<a id="api-engine-3a-3aImageData-3a-3aRgba8-3a-3afield-3a-3aheight"></a>

#### `engine::ImageData::Rgba8::field::height`

```rust
height: u32
```

Source-pixel height; a zero dimension is rejected by validated construction or installation.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/image.rs#L65)

<a id="api-engine-3a-3aImageData-3a-3aRgba8-3a-3afield-3a-3apixels"></a>

#### `engine::ImageData::Rgba8::field::pixels`

```rust
pixels: alloc::sync::Arc<[u8]>
```

Shared immutable straight RGBA8 bytes, four per pixel in row-major order. The data remains CPU-owned rather than a GPU texture handle.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/image.rs#L66)

<a id="api-engine-3a-3aImageData-3a-3aRgba8-3a-3afield-3a-3awidth"></a>

#### `engine::ImageData::Rgba8::field::width`

```rust
width: u32
```

Source-pixel width; use the checked rgba8 constructor so width, height and byte count remain consistent.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/image.rs#L64)

<a id="api-engine-3a-3aImageData-3a-3adimensions"></a>

#### `engine::ImageData::dimensions`

```rust
fn dimensions(&self) -> (u32, u32)
```

Implementation bounds:

```rust
impl engine::ImageData
```

Returns CPU width and height in source pixels. This is independent of a sprite's scale or projected output size.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/image.rs#L85)

<a id="api-engine-3a-3aImageData-3a-3apixels"></a>

#### `engine::ImageData::pixels`

```rust
fn pixels(&self) -> &[u8]
```

Implementation bounds:

```rust
impl engine::ImageData
```

Borrows tightly packed RGBA8 bytes from the retained CPU payload without allocating a new image.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/image.rs#L91)

<a id="api-engine-3a-3aImageData-3a-3argba8"></a>

#### `engine::ImageData::rgba8`

```rust
fn rgba8(width: u32, height: u32, pixels: alloc::vec::Vec<u8>) -> engine::Result<Self>
```

Implementation bounds:

```rust
impl engine::ImageData
```

Validates nonzero dimensions and exactly four bytes per pixel, then retains the owned RGBA buffer. Renderer installation additionally validates device texture limits.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/image.rs#L71)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::ImageData
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::ImageData
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::ImageData
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::ImageData
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::ImageData
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::ImageData
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::ImageData
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::ImageData
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::ImageData
```

[Trait documentation](/reference/asset/#api-engine-3a-3aAsset)

```rust
impl engine::Asset for engine::ImageData
```

```rust
impl<Q, K> equivalent::Equivalent<K> for engine::ImageData where Q: core::cmp::Eq + ?core::marker::Sized, K: core::borrow::Borrow<Q> + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.Into.html)

```rust
impl<T, U> core::convert::Into<U> for engine::ImageData where U: core::convert::From<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryFrom.html)

```rust
impl<T, U> core::convert::TryFrom<U> for engine::ImageData where U: core::convert::Into<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryInto.html)

```rust
impl<T, U> core::convert::TryInto<U> for engine::ImageData where U: core::convert::TryFrom<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/alloc/borrow/trait.ToOwned.html)

```rust
impl<T> alloc::borrow::ToOwned for engine::ImageData where T: core::clone::Clone
```

[Trait documentation](https://doc.rust-lang.org/stable/core/any/trait.Any.html)

```rust
impl<T> core::any::Any for engine::ImageData where T: 'static + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.Borrow.html)

```rust
impl<T> core::borrow::Borrow<T> for engine::ImageData where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.BorrowMut.html)

```rust
impl<T> core::borrow::BorrowMut<T> for engine::ImageData where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.From.html)

```rust
impl<T> core::convert::From<T> for engine::ImageData
```

</details>



## Continue

Related types: [Image](/reference/image/), [IndexedImage](/reference/indexed-image/), [Palette](/reference/palette/), [PaletteVariant](/reference/palette-variant/).

[Images and palettes](/concepts/images-palettes/) explains image routes and indexed conversion. [Release a scene](/tutorials/release-a-scene/) demonstrates explicit resource cleanup.
