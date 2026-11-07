+++
title = "LayerId"
[extra]
generated_by = "docs-generator"
+++

`LayerId` identifies a retained grouping for ordering, transforms and clipping. Put world objects in a camera-transformed layer and HUD objects in a separate layer to keep presentation policy visible in game code.

The layer is owned by Renderer; copying its ID does not extend lifetime. Destroying a layer removes its retained items, while separately loaded image/font resources have their own ownership scope. Raw IDs are diagnostic, not stable scene serialization keys.

## Use it

Import engine::prelude::* and call the helper with resources from the current runtime. Keep the handles your scene owns for explicit cleanup.

The checked example uses `use engine::prelude::*;`. Functions receiving
`FrameContext`, layers or handles run inside an initialized game callback; the
parameters identify setup supplied by the caller.

<!-- BEGIN COMPILED: reference-release -->

```rust
pub fn release_scene(
    ctx: &mut FrameContext<'_>,
    layer: LayerId,
    image: Image,
) -> anyhow::Result<()> {
    ctx.renderer.destroy_layer(layer)?;
    ctx.renderer.unload_image(image)?;
    // Other copies of these handles do not keep their resources alive.
    Ok(())
}
```
<!-- END COMPILED: reference-release -->

<a id="api-engine-3a-3aLayerId"></a>

## API: `engine::LayerId`

```rust
struct LayerId
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer.rs#L104)

Available in the checked configurations: libretro, native, wasm.

### Owner operations

| Operation | Signature | Description |
| --- | --- | --- |
| [`engine::Renderer::set_layer_transform`](/reference/renderer/#api-engine-3a-3aRenderer-3a-3aset-5flayer-5ftransform) | <code>fn set_layer_transform(&amp;mut self, layer: engine::LayerId, transform: engine::Transform2D) -&gt; engine::Result&lt;()&gt;</code> | Replaces the layer transform applied after each item's local transform. Use a camera translation here rather than moving every world item. |
| [`engine::Renderer::set_layer_color`](/reference/renderer/#api-engine-3a-3aRenderer-3a-3aset-5flayer-5fcolor) | <code>fn set_layer_color(&amp;mut self, layer: engine::LayerId, color: engine::LayerColor) -&gt; engine::Result&lt;()&gt;</code> | Apply a color effect to everything on a layer: fade it to black or white, tint it, or fade it out. Like `set_layer_transform`, this changes a value the graphics chip reads as it draws, so it never rebuilds the layer (ADR 0051). |
| [`engine::Renderer::set_layer_clip`](/reference/renderer/#api-engine-3a-3aRenderer-3a-3aset-5flayer-5fclip) | <code>fn set_layer_clip(&amp;mut self, layer: engine::LayerId, clip: engine::LayerClip) -&gt; engine::Result&lt;()&gt;</code> | Assigns a layer- or screen-space clip to the layer. It combines with each item's clip when final scissor bounds are resolved. |
| [`engine::Renderer::clear_layer_clip`](/reference/renderer/#api-engine-3a-3aRenderer-3a-3aclear-5flayer-5fclip) | <code>fn clear_layer_clip(&amp;mut self, layer: engine::LayerId) -&gt; engine::Result&lt;()&gt;</code> | Removes the layer's clip without changing its transform or the clips of individual items. |
| [`engine::Renderer::destroy_layer`](/reference/renderer/#api-engine-3a-3aRenderer-3a-3adestroy-5flayer) | <code>fn destroy_layer(&amp;mut self, layer: engine::LayerId) -&gt; engine::Result&lt;()&gt;</code> | Removes the layer and all retained items in it. Separately loaded image/font/audio resources still require their own owner cleanup. |

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::LayerId::raw](#api-engine-3a-3aLayerId-3a-3araw) | <code>fn raw(self) -&gt; u64</code> | Returns the runtime-local numeric ID for diagnostics. Ownership and item kind still matter; do not reconstruct resources or saved game state from this number. |

<a id="api-engine-3a-3aLayerId-3a-3araw"></a>

#### `engine::LayerId::raw`

```rust
fn raw(self) -> u64
```

Implementation bounds:

```rust
impl engine::LayerId
```

Returns the runtime-local numeric ID for diagnostics. Ownership and item kind still matter; do not reconstruct resources or saved game state from this number.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer.rs#L107)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::LayerId
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::LayerId
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::LayerId
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::LayerId
```

[Trait documentation](https://doc.rust-lang.org/stable/core/hash/trait.Hash.html)

```rust
impl core::hash::Hash for engine::LayerId
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::LayerId
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::LayerId
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::LayerId
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::LayerId
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::LayerId
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::LayerId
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

Related types: [LayerConfig](/reference/layer-config/), [ItemId](/reference/item-id/), [Transform2D](/reference/transform2-d/), [LayerClip](/reference/layer-clip/).

[Move a sprite](/tutorials/move-a-sprite/) builds retained items step by step. [Layers and transforms](/concepts/layers-transforms/) explains ordering and cameras.
