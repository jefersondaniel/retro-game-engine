+++
title = "ImageData"
[extra]
generated_by = "docs-generator"
+++

`ImageData` holds portable RGBA8 pixels before or independently of renderer installation. It is useful for procedural images, custom loaders and inspecting decoded content without requesting a GPU resource.

The checked constructor requires nonzero dimensions and exactly width × height × 4 bytes. Any size installs: sprites draw an image larger than the GPU's maximum texture size as tiles, while meshes draw nothing from it. `shrunk_to_fit` makes a smaller copy when a mesh needs one ([ShrinkFilter](@/reference/shrink-filter.md) shows how). Generic Assets loading returns this pure data; create_image converts it into an owner-managed drawable resource.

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

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/image.rs#L113)

Available in the checked configurations: libretro, native, wasm.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::ImageData::Rgba8](#api-engine-3a-3aImageData-3a-3aRgba8) | <code>Rgba8 { width: u32, height: u32, pixels: alloc::sync::Arc&lt;[u8]&gt;, alpha: engine::AlphaMode, filter: engine::TextureFilter, source: core::option::Option&lt;engine::PixelSource&gt; }</code> | RGBA pixels with source dimensions, an alpha mode and a shared immutable byte allocation. Prefer rgba8 to validate shape before constructing resource data. |
| [engine::ImageData::Rgba8::field::alpha](#api-engine-3a-3aImageData-3a-3aRgba8-3a-3afield-3a-3aalpha) | <code>alpha: engine::AlphaMode</code> | Whether `pixels` are straight or premultiplied. |
| [engine::ImageData::Rgba8::field::filter](#api-engine-3a-3aImageData-3a-3aRgba8-3a-3afield-3a-3afilter) | <code>filter: engine::TextureFilter</code> | How sprites and meshes of the image sample it. |
| [engine::ImageData::Rgba8::field::height](#api-engine-3a-3aImageData-3a-3aRgba8-3a-3afield-3a-3aheight) | <code>height: u32</code> | Source-pixel height; a zero dimension is rejected by validated construction or installation. |
| [engine::ImageData::Rgba8::field::pixels](#api-engine-3a-3aImageData-3a-3aRgba8-3a-3afield-3a-3apixels) | <code>pixels: alloc::sync::Arc&lt;[u8]&gt;</code> | Shared immutable RGBA8 bytes, four per pixel in row-major order. The alpha mode says whether the colors are straight or premultiplied. The data remains CPU-owned rather than a GPU texture handle. |
| [engine::ImageData::Rgba8::field::source](#api-engine-3a-3aImageData-3a-3aRgba8-3a-3afield-3a-3asource) | <code>source: core::option::Option&lt;engine::PixelSource&gt;</code> | How to make `pixels` again, for an image that needn't keep them. |
| [engine::ImageData::Rgba8::field::width](#api-engine-3a-3aImageData-3a-3aRgba8-3a-3afield-3a-3awidth) | <code>width: u32</code> | Source-pixel width; use the checked rgba8 constructor so width, height and byte count remain consistent. |
| [engine::ImageData::alpha_mode](#api-engine-3a-3aImageData-3a-3aalpha-5fmode) | <code>fn alpha_mode(&amp;self) -&gt; engine::AlphaMode</code> | Whether the pixels' colors are straight or already multiplied by their alpha. Every sprite and mesh of the image reads them so. |
| [engine::ImageData::dimensions](#api-engine-3a-3aImageData-3a-3adimensions) | <code>fn dimensions(&amp;self) -&gt; (u32, u32)</code> | Returns CPU width and height in source pixels. This is independent of a sprite's scale or projected output size. |
| [engine::ImageData::filter](#api-engine-3a-3aImageData-3a-3afilter) | <code>fn filter(&amp;self) -&gt; engine::TextureFilter</code> | How sprites and meshes of the image sample it between texels: `TextureFilter::Nearest` unless `with_filter` chose otherwise. |
| [engine::ImageData::made_again_by](#api-engine-3a-3aImageData-3a-3amade-5fagain-5fby) | <code>fn made_again_by(self, make: impl core::ops::Fn() -&gt; core::option::Option&lt;alloc::vec::Vec&lt;u8&gt;&gt; + core::marker::Send + core::marker::Sync + 'static) -&gt; Self</code> | The same image, whose pixels `make` can make again: the same bytes, by decoding a file once more for example, or `None` when it can't. The image is then transparent, which under `BlendMode::None` clears what is behind it, until the engine needs its pixels again. |
| [engine::ImageData::pixels](#api-engine-3a-3aImageData-3a-3apixels) | <code>fn pixels(&amp;self) -&gt; &amp;[u8]</code> | Borrows tightly packed RGBA8 bytes from the retained CPU payload without allocating a new image. |
| [engine::ImageData::premultiplied_rgba8](#api-engine-3a-3aImageData-3a-3apremultiplied-5frgba8) | <code>fn premultiplied_rgba8(width: u32, height: u32, pixels: alloc::vec::Vec&lt;u8&gt;) -&gt; engine::Result&lt;Self&gt;</code> | RGBA8 pixels whose colors are already multiplied by their alpha (`AlphaMode::Premultiplied`), sampled nearest. The engine doesn't convert them: the game multiplies, rounding as it needs. |
| [engine::ImageData::rgba8](#api-engine-3a-3aImageData-3a-3argba8) | <code>fn rgba8(width: u32, height: u32, pixels: alloc::vec::Vec&lt;u8&gt;) -&gt; engine::Result&lt;Self&gt;</code> | Straight-alpha RGBA8 pixels, sampled nearest: what a decoded PNG is. |
| [engine::ImageData::shrunk_to_fit](#api-engine-3a-3aImageData-3a-3ashrunk-5fto-5ffit) | <code>fn shrunk_to_fit(&amp;self, max_side: u32, filter: engine::ShrinkFilter) -&gt; engine::Result&lt;Self&gt;</code> | A copy no wider or taller than `max_side`, keeping the aspect ratio. |
| [engine::ImageData::with_filter](#api-engine-3a-3aImageData-3a-3awith-5ffilter) | <code>fn with_filter(self, filter: engine::TextureFilter) -&gt; Self</code> | The same pixels, sampled with `filter` wherever the image is drawn. `TextureFilter::Linear` smooths a scaled or fractionally placed sprite; images in one atlas may use different filters. |

<a id="api-engine-3a-3aImageData-3a-3aRgba8"></a>

#### `engine::ImageData::Rgba8`

```rust
Rgba8 { width: u32, height: u32, pixels: alloc::sync::Arc<[u8]>, alpha: engine::AlphaMode, filter: engine::TextureFilter, source: core::option::Option<engine::PixelSource> }
```

RGBA pixels with source dimensions, an alpha mode and a shared immutable byte allocation. Prefer rgba8 to validate shape before constructing resource data.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/image.rs#L114)

<a id="api-engine-3a-3aImageData-3a-3aRgba8-3a-3afield-3a-3aalpha"></a>

#### `engine::ImageData::Rgba8::field::alpha`

```rust
alpha: engine::AlphaMode
```

Whether `pixels` are straight or premultiplied.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/image.rs#L119)

<a id="api-engine-3a-3aImageData-3a-3aRgba8-3a-3afield-3a-3afilter"></a>

#### `engine::ImageData::Rgba8::field::filter`

```rust
filter: engine::TextureFilter
```

How sprites and meshes of the image sample it.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/image.rs#L121)

<a id="api-engine-3a-3aImageData-3a-3aRgba8-3a-3afield-3a-3aheight"></a>

#### `engine::ImageData::Rgba8::field::height`

```rust
height: u32
```

Source-pixel height; a zero dimension is rejected by validated construction or installation.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/image.rs#L116)

<a id="api-engine-3a-3aImageData-3a-3aRgba8-3a-3afield-3a-3apixels"></a>

#### `engine::ImageData::Rgba8::field::pixels`

```rust
pixels: alloc::sync::Arc<[u8]>
```

Shared immutable RGBA8 bytes, four per pixel in row-major order. The alpha mode says whether the colors are straight or premultiplied. The data remains CPU-owned rather than a GPU texture handle.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/image.rs#L117)

<a id="api-engine-3a-3aImageData-3a-3aRgba8-3a-3afield-3a-3asource"></a>

#### `engine::ImageData::Rgba8::field::source`

```rust
source: core::option::Option<engine::PixelSource>
```

How to make `pixels` again, for an image that needn't keep them.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/image.rs#L123)

<a id="api-engine-3a-3aImageData-3a-3aRgba8-3a-3afield-3a-3awidth"></a>

#### `engine::ImageData::Rgba8::field::width`

```rust
width: u32
```

Source-pixel width; use the checked rgba8 constructor so width, height and byte count remain consistent.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/image.rs#L115)

<a id="api-engine-3a-3aImageData-3a-3aalpha-5fmode"></a>

#### `engine::ImageData::alpha_mode`

```rust
fn alpha_mode(&self) -> engine::AlphaMode
```

Implementation bounds:

```rust
impl engine::ImageData
```

Whether the pixels' colors are straight or already multiplied by
their alpha. Every sprite and mesh of the image reads them so.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/image.rs#L210)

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

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/image.rs#L229)

<a id="api-engine-3a-3aImageData-3a-3afilter"></a>

#### `engine::ImageData::filter`

```rust
fn filter(&self) -> engine::TextureFilter
```

Implementation bounds:

```rust
impl engine::ImageData
```

How sprites and meshes of the image sample it between texels:
`TextureFilter::Nearest` unless `with_filter` chose otherwise.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/image.rs#L218)

<a id="api-engine-3a-3aImageData-3a-3amade-5fagain-5fby"></a>

#### `engine::ImageData::made_again_by`

```rust
fn made_again_by(self, make: impl core::ops::Fn() -> core::option::Option<alloc::vec::Vec<u8>> + core::marker::Send + core::marker::Sync + 'static) -> Self
```

Implementation bounds:

```rust
impl engine::ImageData
```

The same image, whose pixels `make` can make again: the same bytes, by
decoding a file once more for example, or `None` when it can't. The
image is then transparent, which under `BlendMode::None` clears what is
behind it, until the engine needs its pixels again.

The engine holds an image's pixels in memory because the GPU's copy
can go: to stay in the texture budget, or with a lost graphics
context. An image with a texture of its own that has `make` holds them
only until the engine first uses them, to upload them as a rule. Every
time it needs them after that it calls `make`, during that frame, so
`make` should be quick enough for one. The image then takes half the
memory. A host that draws on the CPU keeps the pixels, as does an image
packed in an `Atlas` page.

Two kinds of image draw from copies the engine makes and holds in
memory, in the image's place: one larger than the GPU's largest texture
draws from tiles, and a linearly filtered one that a mesh repeats draws
from a copy for the axes it repeats along. Making a copy uses the pixels
too, whether or not the mesh is on screen, so an image used both plainly
and repeated calls `make` even when the GPU lost nothing.

A PlayStation Vita greys pictures on the CPU, and raises their alpha for
a tint whose alpha is above 1. Drawing the image so there is a use
too, and keeps the pixels until a second after the last such frame.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/image.rs#L199)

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

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/image.rs#L235)

<a id="api-engine-3a-3aImageData-3a-3apremultiplied-5frgba8"></a>

#### `engine::ImageData::premultiplied_rgba8`

```rust
fn premultiplied_rgba8(width: u32, height: u32, pixels: alloc::vec::Vec<u8>) -> engine::Result<Self>
```

Implementation bounds:

```rust
impl engine::ImageData
```

RGBA8 pixels whose colors are already multiplied by their alpha
(`AlphaMode::Premultiplied`), sampled nearest. The engine doesn't
convert them: the game multiplies, rounding as it needs.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/image.rs#L136)

<a id="api-engine-3a-3aImageData-3a-3argba8"></a>

#### `engine::ImageData::rgba8`

```rust
fn rgba8(width: u32, height: u32, pixels: alloc::vec::Vec<u8>) -> engine::Result<Self>
```

Implementation bounds:

```rust
impl engine::ImageData
```

Straight-alpha RGBA8 pixels, sampled nearest: what a decoded PNG is.

Validates nonzero dimensions and exactly four bytes per pixel, then retains the owned RGBA buffer. Any size installs: sprites draw images larger than the GPU texture limit as tiles, but meshes draw nothing from them.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/image.rs#L129)

<a id="api-engine-3a-3aImageData-3a-3ashrunk-5fto-5ffit"></a>

#### `engine::ImageData::shrunk_to_fit`

```rust
fn shrunk_to_fit(&self, max_side: u32, filter: engine::ShrinkFilter) -> engine::Result<Self>
```

Implementation bounds:

```rust
impl engine::ImageData
```

A copy no wider or taller than `max_side`, keeping the aspect ratio.

An image that already fits is returned as is, without copying pixels.
The engine never shrinks images by itself; call this when an image
must fit a size, such as `ctx.renderer.max_texture_size()` for an
image a mesh draws, then pass the result to `create_image`. Shrinking
a large image takes a moment; do it on a loading screen. A copy that
was shrunk loses its [`made_again_by`](@/reference/image-data.md#api-engine-3a-3aImageData-3a-3amade-5fagain-5fby), which makes
pixels of the old size: call that after shrinking.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/image.rs#L282)

<a id="api-engine-3a-3aImageData-3a-3awith-5ffilter"></a>

#### `engine::ImageData::with_filter`

```rust
fn with_filter(self, filter: engine::TextureFilter) -> Self
```

Implementation bounds:

```rust
impl engine::ImageData
```

The same pixels, sampled with `filter` wherever the image is drawn.
`TextureFilter::Linear` smooths a scaled or fractionally placed
sprite; images in one atlas may use different filters.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/image.rs#L155)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl !core::panic::RefUnwindSafe for engine::ImageData
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl !core::panic::UnwindSafe for engine::ImageData
```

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

[Trait documentation](@/reference/asset.md#api-engine-3a-3aAsset)

```rust
impl engine::Asset for engine::ImageData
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

Related types: [Image](@/reference/image.md), [IndexedImage](@/reference/indexed-image.md), [Palette](@/reference/palette.md), [PaletteVariant](@/reference/palette-variant.md).

[Images and palettes](@/concepts/images-palettes.md) explains image routes and indexed conversion. [Release a scene](@/tutorials/release-a-scene.md) demonstrates explicit resource cleanup.
