+++
title = "ItemId"
[extra]
generated_by = "docs-generator"
+++

`ItemId` is the shared identifier for a retained sprite, mesh or text item. The identifier does not carry a Rust Sprite object; the owning Renderer stores the actual item and accepts the appropriate typed mutation.

Calling update_sprite on an ID belonging to another item kind is an error. destroy_item is the common cleanup operation. Store IDs alongside your gameplay entities, but serialize game state rather than these owner-scoped runtime numbers.

## Use it

Import engine::prelude::* and call the helper with resources from the current runtime. Keep the handles your scene owns for explicit cleanup.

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

<a id="api-engine-3a-3aItemId"></a>

## API: `engine::ItemId`

```rust
struct ItemId
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer.rs#L101)

Available in the checked configurations: android, libretro, native, wasm.

### Owner operations

| Operation | Signature | Description |
| --- | --- | --- |
| [`engine::Renderer::update_sprite`](/reference/renderer/#api-engine-3a-3aRenderer-3a-3aupdate-5fsprite) | <code>fn update_sprite(&amp;mut self, item: engine::ItemId, mutation: engine::SpriteMutation) -&gt; engine::Result&lt;()&gt;</code> | Patches only the fields selected by SpriteMutation. Wrong-kind/stale IDs fail; unchanged source, transform and draw properties remain retained. |
| [`engine::Renderer::update_mesh`](/reference/renderer/#api-engine-3a-3aRenderer-3a-3aupdate-5fmesh) | <code>fn update_mesh(&amp;mut self, item: engine::ItemId, mutation: engine::MeshMutation) -&gt; engine::Result&lt;()&gt;</code> | Validates the resulting source/geometry/wrap combination and patches only selected fields. Invalid updates preserve the existing retained mesh. |
| [`engine::Renderer::update_text`](/reference/renderer/#api-engine-3a-3aRenderer-3a-3aupdate-5ftext) | <code>fn update_text(&amp;mut self, item: engine::ItemId, mutation: engine::TextMutation) -&gt; engine::Result&lt;()&gt;</code> | Patches the selected text fields. Content/font/size/options changes invalidate layout as needed without replacing the ItemId. |
| [`engine::Renderer::destroy_item`](/reference/renderer/#api-engine-3a-3aRenderer-3a-3adestroy-5fitem) | <code>fn destroy_item(&amp;mut self, item: engine::ItemId) -&gt; engine::Result&lt;()&gt;</code> | Removes a retained sprite, mesh or text item. It is idempotent cleanup; later typed updates on that ID are stale. |

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::ItemId::raw](#api-engine-3a-3aItemId-3a-3araw) | <code>fn raw(self) -&gt; u64</code> | Returns the runtime-local numeric ID for diagnostics. Ownership and item kind still matter; do not reconstruct resources or saved game state from this number. |

<a id="api-engine-3a-3aItemId-3a-3araw"></a>

#### `engine::ItemId::raw`

```rust
fn raw(self) -> u64
```

Implementation bounds:

```rust
impl engine::ItemId
```

Returns the runtime-local numeric ID for diagnostics. Ownership and item kind still matter; do not reconstruct resources or saved game state from this number.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer.rs#L104)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::ItemId
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::ItemId
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::ItemId
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::ItemId
```

[Trait documentation](https://doc.rust-lang.org/stable/core/hash/trait.Hash.html)

```rust
impl core::hash::Hash for engine::ItemId
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::ItemId
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::ItemId
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::ItemId
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::ItemId
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::ItemId
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::ItemId
```

```rust
impl<Q, K> equivalent::Equivalent<K> for engine::ItemId where Q: core::cmp::Eq + ?core::marker::Sized, K: core::borrow::Borrow<Q> + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.Into.html)

```rust
impl<T, U> core::convert::Into<U> for engine::ItemId where U: core::convert::From<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryFrom.html)

```rust
impl<T, U> core::convert::TryFrom<U> for engine::ItemId where U: core::convert::Into<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryInto.html)

```rust
impl<T, U> core::convert::TryInto<U> for engine::ItemId where U: core::convert::TryFrom<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/alloc/borrow/trait.ToOwned.html)

```rust
impl<T> alloc::borrow::ToOwned for engine::ItemId where T: core::clone::Clone
```

[Trait documentation](https://doc.rust-lang.org/stable/core/any/trait.Any.html)

```rust
impl<T> core::any::Any for engine::ItemId where T: 'static + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.Borrow.html)

```rust
impl<T> core::borrow::Borrow<T> for engine::ItemId where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.BorrowMut.html)

```rust
impl<T> core::borrow::BorrowMut<T> for engine::ItemId where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.From.html)

```rust
impl<T> core::convert::From<T> for engine::ItemId
```

</details>



## Continue

Related types: [SpriteMutation](/reference/sprite-mutation/), [MeshMutation](/reference/mesh-mutation/), [TextMutation](/reference/text-mutation/), [LayerId](/reference/layer-id/).

[Move a sprite](/tutorials/move-a-sprite/) builds retained items step by step. [Layers and transforms](/concepts/layers-transforms/) explains ordering and cameras.
