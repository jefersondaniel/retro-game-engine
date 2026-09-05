+++
title = "Image"
[extra]
generated_by = "docs-generator"
+++

`Image` names a renderer-installed image resource. The handle can be used immediately after Assets::load_image, letting the retained sprite remain invisible while the host fetches and installs its pixels.

Copying Image copies only an owner-tagged key. Query dimensions/readiness/errors and unload through Renderer. Unloading invalidates aliases and dependent presentation objects; generic Handle<ImageData> is a separate pure-data route, not an interchangeable handle.

## Use it

The example shows this data or handle in its owner workflow. Retain source handles if your scene must later release or recolor them.

The checked example uses `use engine::prelude::*;`. Functions receiving
`FrameContext`, layers or handles run inside an initialized game callback; the
parameters identify setup supplied by the caller.

<!-- BEGIN COMPILED: reference-sprite -->

```rust
pub struct FlagResources {
    pub image: Image,
    pub layer: LayerId,
    pub item: ItemId,
}
pub fn create_flag(ctx: &mut FrameContext<'_>) -> anyhow::Result<FlagResources> {
    let image = ctx.assets.load_image("game/flag.png");
    let layer = ctx.renderer.create_layer(LayerConfig { priority: 0 })?;
    let item = ctx.renderer.create_sprite(
        SpriteSource::Image(image),
        SpriteInit::new(layer)
            .position(vec2(32.0, 48.0))
            .origin(vec2(8.0, 8.0)),
    )?;
    ctx.renderer
        .update_sprite(item, SpriteMutation::new().flip_h(true).z(2))?;
    Ok(FlagResources { image, layer, item })
}
```
<!-- END COMPILED: reference-sprite -->

<a id="api-engine-3a-3aImage"></a>

## API: `engine::Image`

```rust
struct Image
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/image.rs#L15)

Available in the checked configurations: android, libretro, native, wasm.

### Owner operations

| Operation | Signature | Description |
| --- | --- | --- |
| [`engine::Renderer::image_status`](/reference/renderer/#api-engine-3a-3aRenderer-3a-3aimage-5fstatus) | <code>fn image_status(&amp;self, image: engine::Image) -&gt; engine::Result&lt;engine::ResourceStatus&gt;</code> | Reports loading, installation, readiness or stored failure for an image owned by this renderer. Stale or foreign handles fail the query. |
| [`engine::Renderer::image_error`](/reference/renderer/#api-engine-3a-3aRenderer-3a-3aimage-5ferror) | <code>fn image_error(&amp;self, image: engine::Image) -&gt; engine::Result&lt;core::option::Option&lt;alloc::string::String&gt;&gt;</code> | Returns a stored image failure message if present. Use with status for diagnostics rather than polling before ordinary pending-sprite construction. |
| [`engine::Renderer::image_dimensions`](/reference/renderer/#api-engine-3a-3aRenderer-3a-3aimage-5fdimensions) | <code>fn image_dimensions(&amp;self, image: engine::Image) -&gt; engine::Result&lt;core::option::Option&lt;(u32, u32)&gt;&gt;</code> | Returns dimensions when CPU image data is available, including installation. Loading or failed resources have no dimensions; stale handles return an error. |
| [`engine::Renderer::unload_image`](/reference/renderer/#api-engine-3a-3aRenderer-3a-3aunload-5fimage) | <code>fn unload_image(&amp;mut self, image: engine::Image) -&gt; engine::Result&lt;()&gt;</code> | Removes the owned image and cascades cleanup through dependent atlas resources and retained items. Copies of the handle do not retain the image. |

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::Image::debug_id](#api-engine-3a-3aImage-3a-3adebug-5fid) | <code>fn debug_id(self) -&gt; u64</code> | Returns a diagnostic identifier for the current generational handle. It is not globally unique across owners and must not be persisted as an asset key. |
| [engine::Image::id](#api-engine-3a-3aImage-3a-3aid) | <code>fn id(&amp;self) -&gt; u64</code> | Deprecated diagnostic alias; use debug_id instead. Neither spelling is a stable or persistable resource identity. |

<a id="api-engine-3a-3aImage-3a-3adebug-5fid"></a>

#### `engine::Image::debug_id`

```rust
fn debug_id(self) -> u64
```

Implementation bounds:

```rust
impl engine::Image
```

Returns a diagnostic identifier for the current generational handle. It is not globally unique across owners and must not be persisted as an asset key.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/image.rs#L25)

<a id="api-engine-3a-3aImage-3a-3aid"></a>

#### `engine::Image::id`

```rust
fn id(&self) -> u64
```

Implementation bounds:

```rust
impl engine::Image
```

Deprecated diagnostic alias; use debug_id instead. Neither spelling is a stable or persistable resource identity.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/image.rs#L21)

### Engine trait implementations

| Member | Signature | Description |
| --- | --- | --- |
| [engine::Image::impl::core::fmt::Debug::fmt](#api-engine-3a-3aImage-3a-3aimpl-3a-3acore-3a-3afmt-3a-3aDebug-3a-3afmt) | <code>fn fmt(&amp;self, f: &amp;mut core::fmt::Formatter&lt;'_&gt;) -&gt; core::fmt::Result</code> | Formats this value for diagnostics. Debug output may expose runtime IDs or metadata, but is not a stable serialization format or a way to reconstruct resource ownership. |

<a id="api-engine-3a-3aImage-3a-3aimpl-3a-3acore-3a-3afmt-3a-3aDebug-3a-3afmt"></a>

#### `engine::Image::impl::core::fmt::Debug::fmt`

```rust
fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result
```

Implementation bounds:

```rust
impl core::fmt::Debug for engine::Image
```

Formats this value for diagnostics. Debug output may expose runtime IDs or metadata, but is not a stable serialization format or a way to reconstruct resource ownership.

[Trait documentation: `core::fmt::Debug`](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/image.rs#L35)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::Image
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::Image
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::Image
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::Image
```

[Trait documentation](https://doc.rust-lang.org/stable/core/hash/trait.Hash.html)

```rust
impl core::hash::Hash for engine::Image
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::Image
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::Image
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::Image
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::Image
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::Image
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::Image
```

```rust
impl<Q, K> equivalent::Equivalent<K> for engine::Image where Q: core::cmp::Eq + ?core::marker::Sized, K: core::borrow::Borrow<Q> + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.Into.html)

```rust
impl<T, U> core::convert::Into<U> for engine::Image where U: core::convert::From<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryFrom.html)

```rust
impl<T, U> core::convert::TryFrom<U> for engine::Image where U: core::convert::Into<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryInto.html)

```rust
impl<T, U> core::convert::TryInto<U> for engine::Image where U: core::convert::TryFrom<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/alloc/borrow/trait.ToOwned.html)

```rust
impl<T> alloc::borrow::ToOwned for engine::Image where T: core::clone::Clone
```

[Trait documentation](https://doc.rust-lang.org/stable/core/any/trait.Any.html)

```rust
impl<T> core::any::Any for engine::Image where T: 'static + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.Borrow.html)

```rust
impl<T> core::borrow::Borrow<T> for engine::Image where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.BorrowMut.html)

```rust
impl<T> core::borrow::BorrowMut<T> for engine::Image where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.From.html)

```rust
impl<T> core::convert::From<T> for engine::Image
```

</details>



## Continue

Related types: [ImageData](/reference/image-data/), [IndexedImage](/reference/indexed-image/), [Palette](/reference/palette/), [PaletteVariant](/reference/palette-variant/).

[Images and palettes](/concepts/images-palettes/) explains image routes and indexed conversion. [Release a scene](/tutorials/release-a-scene/) demonstrates explicit resource cleanup.
