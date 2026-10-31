+++
title = "ShrinkFilter"
[extra]
generated_by = "docs-generator"
+++

`ShrinkFilter` chooses how `ImageData::shrunk_to_fit` turns several pixels
into one when a game shrinks an image. The engine never shrinks images by
itself; a game calls `shrunk_to_fit` when an image must fit a size, most
often `ctx.renderer.max_texture_size()` for a picture a mesh draws. Meshes
draw nothing from an image larger than that limit.

`Average` blends the pixels each new pixel covers, which suits painted and
photographic pictures. `Nearest` copies one original pixel, which keeps
pixel-art edges and exact colors. `IndexedImageData::shrunk_to_fit` always
works like `Nearest`, because palette indices cannot be averaged.

## Use it

The function waits for pixels loaded with `ctx.assets.load::<ImageData>`,
shrinks them only if this device needs it, and creates the image. Shrinking
a large picture takes a moment, so call it on a loading screen.

The checked example uses `use engine::prelude::*;`. Functions receiving
`FrameContext`, layers or handles run inside an initialized game callback; the
parameters identify setup supplied by the caller.

<!-- BEGIN COMPILED: reference-shrink-filter -->

```rust
/// Turn loaded pixels into an image a mesh can draw on this device.
/// Returns `None` while the file is still loading.
pub fn mesh_image(
    ctx: &mut FrameContext<'_>,
    pixels: Handle<ImageData>,
) -> anyhow::Result<Option<Image>> {
    let data = match ctx.assets.readiness(pixels)? {
        AssetReadiness::Loading => return Ok(None),
        AssetReadiness::Failed(error) => anyhow::bail!("background failed to load: {error}"),
        AssetReadiness::Ready(data) => data,
    };
    let max_side = ctx.renderer.max_texture_size();
    let fitted = data.shrunk_to_fit(max_side, ShrinkFilter::Average)?;
    Ok(Some(ctx.renderer.create_image(fitted)?))
}
```
<!-- END COMPILED: reference-shrink-filter -->

<a id="api-engine-3a-3aShrinkFilter"></a>

## API: `engine::ShrinkFilter`

```rust
enum ShrinkFilter
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/image.rs#L135)

Available in the checked configurations: libretro, native, wasm.

How `ImageData::shrunk_to_fit` turns several pixels into one.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::ShrinkFilter::Average](#api-engine-3a-3aShrinkFilter-3a-3aAverage) | <code>Average</code> | Each new pixel is the average of the pixels it covers. Smooth, and best for painted or photographic pictures. |
| [engine::ShrinkFilter::Nearest](#api-engine-3a-3aShrinkFilter-3a-3aNearest) | <code>Nearest</code> | Each new pixel copies the original pixel at its center. Keeps hard pixel-art edges and exact colors, but drops whole rows and columns. |

<a id="api-engine-3a-3aShrinkFilter-3a-3aAverage"></a>

#### `engine::ShrinkFilter::Average`

```rust
Average
```

Each new pixel is the average of the pixels it covers. Smooth, and
best for painted or photographic pictures.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/image.rs#L138)

<a id="api-engine-3a-3aShrinkFilter-3a-3aNearest"></a>

#### `engine::ShrinkFilter::Nearest`

```rust
Nearest
```

Each new pixel copies the original pixel at its center. Keeps hard
pixel-art edges and exact colors, but drops whole rows and columns.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/image.rs#L141)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::ShrinkFilter
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::ShrinkFilter
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::ShrinkFilter
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::ShrinkFilter
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::ShrinkFilter
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::ShrinkFilter
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::ShrinkFilter
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::ShrinkFilter
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::ShrinkFilter
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::ShrinkFilter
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

Related types: [ImageData](/reference/image-data/), [IndexedImageData](/reference/indexed-image-data/), [MeshSource](/reference/mesh-source/).

[Meshes](/concepts/meshes/#large-pictures-on-a-mesh) explains the texture size
limit and the ways around it.
