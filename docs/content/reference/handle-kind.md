+++
title = "HandleKind"
[extra]
generated_by = "docs-generator"
+++

`HandleKind` identifies the resource category involved in a stale-handle error. It makes diagnostics specific even though several retained item kinds share ItemId and many resource wrappers expose similar query patterns.

Use it for reporting and debugging rather than dispatching arbitrary operations from a raw integer. The type-safe public handles and owning facade remain the route to access live resources.

## Use it

Read the owner's actual status or previous-frame statistics. Handle query errors separately from a resource's stored failure state.

The checked example uses `use engine::prelude::*;`. Functions receiving
`FrameContext`, layers or handles run inside an initialized game callback; the
parameters identify setup supplied by the caller.

<!-- BEGIN COMPILED: reference-errors -->

```rust
pub fn report_resource_error(error: &anyhow::Error) {
    if let Some(stale) = error.downcast_ref::<engine::StaleHandle>() {
        eprintln!(
            "resource {:?} #{} is no longer usable",
            stale.kind, stale.id
        );
    } else if let Some(path) = error.downcast_ref::<engine::InvalidAssetPath>() {
        eprintln!("fix asset path {}: {}", path.path, path.reason);
    } else if let Some(missing) = error.downcast_ref::<AssetNotFound>() {
        eprintln!("{} does not exist", missing.path);
    } else if let Some(load) = error.downcast_ref::<engine::AssetLoadFailed>() {
        eprintln!("{} failed: {}", load.path, load.source);
    } else if let Some(missing) = error.downcast_ref::<engine::MissingLoader>() {
        eprintln!("{} needs a loader for {}", missing.path, missing.output);
    } else if let Some(duplicate) = error.downcast_ref::<engine::DuplicateLoaderRegistration>() {
        eprintln!(
            "duplicate .{} loader for {}",
            duplicate.extension, duplicate.output
        );
    } else if let Some(viewport) = error.downcast_ref::<InvalidLogicalViewport>() {
        eprintln!("keep the previous viewport: {viewport}");
    } else {
        eprintln!("{error}");
    }
}
```
<!-- END COMPILED: reference-errors -->

<a id="api-engine-3a-3aHandleKind"></a>

## API: `engine::HandleKind`

```rust
enum HandleKind
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer.rs#L166)

Available in the checked configurations: libretro, native, wasm.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::HandleKind::Atlas](#api-engine-3a-3aHandleKind-3a-3aAtlas) | <code>Atlas</code> | Identifies a destroyed or foreign image atlas in a stale-handle diagnostic. Use the typed owner operation rather than interpreting the numeric ID as another resource kind. |
| [engine::HandleKind::AudioGroup](#api-engine-3a-3aHandleKind-3a-3aAudioGroup) | <code>AudioGroup</code> | Identifies an invalid audio playback group in a stale-handle diagnostic. Use the typed owner operation rather than interpreting the numeric ID as another resource kind. |
| [engine::HandleKind::BinaryAsset](#api-engine-3a-3aHandleKind-3a-3aBinaryAsset) | <code>BinaryAsset</code> | Identifies an invalid one-shot binary asset entry in a stale-handle diagnostic. Use the typed owner operation rather than interpreting the numeric ID as another resource kind. |
| [engine::HandleKind::Font](#api-engine-3a-3aHandleKind-3a-3aFont) | <code>Font</code> | Identifies an invalid renderer font in a stale-handle diagnostic. Use the typed owner operation rather than interpreting the numeric ID as another resource kind. |
| [engine::HandleKind::GenericAsset](#api-engine-3a-3aHandleKind-3a-3aGenericAsset) | <code>GenericAsset</code> | Identifies an invalid typed generic asset entry in a stale-handle diagnostic. Use the typed owner operation rather than interpreting the numeric ID as another resource kind. |
| [engine::HandleKind::Image](#api-engine-3a-3aHandleKind-3a-3aImage) | <code>Image</code> | Identifies an invalid renderer image in a stale-handle diagnostic. Use the typed owner operation rather than interpreting the numeric ID as another resource kind. |
| [engine::HandleKind::IndexedImage](#api-engine-3a-3aHandleKind-3a-3aIndexedImage) | <code>IndexedImage</code> | Identifies an invalid CPU indexed-image source in a stale-handle diagnostic. Use the typed owner operation rather than interpreting the numeric ID as another resource kind. |
| [engine::HandleKind::Item](#api-engine-3a-3aHandleKind-3a-3aItem) | <code>Item</code> | Identifies an invalid retained sprite, mesh or text item in a stale-handle diagnostic. Use the typed owner operation rather than interpreting the numeric ID as another resource kind. |
| [engine::HandleKind::Layer](#api-engine-3a-3aHandleKind-3a-3aLayer) | <code>Layer</code> | Identifies an invalid retained layer in a stale-handle diagnostic. Use the typed owner operation rather than interpreting the numeric ID as another resource kind. |
| [engine::HandleKind::PaletteVariant](#api-engine-3a-3aHandleKind-3a-3aPaletteVariant) | <code>PaletteVariant</code> | Identifies an invalid palette variant in a stale-handle diagnostic. Use the typed owner operation rather than interpreting the numeric ID as another resource kind. |
| [engine::HandleKind::Sound](#api-engine-3a-3aHandleKind-3a-3aSound) | <code>Sound</code> | Identifies an invalid audio sound resource in a stale-handle diagnostic. Use the typed owner operation rather than interpreting the numeric ID as another resource kind. |
| [engine::HandleKind::SpriteRegion](#api-engine-3a-3aHandleKind-3a-3aSpriteRegion) | <code>SpriteRegion</code> | Identifies an invalid sprite region in a stale-handle diagnostic. Use the typed owner operation rather than interpreting the numeric ID as another resource kind. |
| [engine::HandleKind::SpriteSheet](#api-engine-3a-3aHandleKind-3a-3aSpriteSheet) | <code>SpriteSheet</code> | Identifies an invalid sprite sheet in a stale-handle diagnostic. Use the typed owner operation rather than interpreting the numeric ID as another resource kind. |

<a id="api-engine-3a-3aHandleKind-3a-3aAtlas"></a>

#### `engine::HandleKind::Atlas`

```rust
Atlas
```

Identifies a destroyed or foreign image atlas in a stale-handle diagnostic. Use the typed owner operation rather than interpreting the numeric ID as another resource kind.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer.rs#L174)

<a id="api-engine-3a-3aHandleKind-3a-3aAudioGroup"></a>

#### `engine::HandleKind::AudioGroup`

```rust
AudioGroup
```

Identifies an invalid audio playback group in a stale-handle diagnostic. Use the typed owner operation rather than interpreting the numeric ID as another resource kind.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer.rs#L179)

<a id="api-engine-3a-3aHandleKind-3a-3aBinaryAsset"></a>

#### `engine::HandleKind::BinaryAsset`

```rust
BinaryAsset
```

Identifies an invalid one-shot binary asset entry in a stale-handle diagnostic. Use the typed owner operation rather than interpreting the numeric ID as another resource kind.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer.rs#L171)

<a id="api-engine-3a-3aHandleKind-3a-3aFont"></a>

#### `engine::HandleKind::Font`

```rust
Font
```

Identifies an invalid renderer font in a stale-handle diagnostic. Use the typed owner operation rather than interpreting the numeric ID as another resource kind.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer.rs#L169)

<a id="api-engine-3a-3aHandleKind-3a-3aGenericAsset"></a>

#### `engine::HandleKind::GenericAsset`

```rust
GenericAsset
```

Identifies an invalid typed generic asset entry in a stale-handle diagnostic. Use the typed owner operation rather than interpreting the numeric ID as another resource kind.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer.rs#L170)

<a id="api-engine-3a-3aHandleKind-3a-3aImage"></a>

#### `engine::HandleKind::Image`

```rust
Image
```

Identifies an invalid renderer image in a stale-handle diagnostic. Use the typed owner operation rather than interpreting the numeric ID as another resource kind.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer.rs#L167)

<a id="api-engine-3a-3aHandleKind-3a-3aIndexedImage"></a>

#### `engine::HandleKind::IndexedImage`

```rust
IndexedImage
```

Identifies an invalid CPU indexed-image source in a stale-handle diagnostic. Use the typed owner operation rather than interpreting the numeric ID as another resource kind.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer.rs#L175)

<a id="api-engine-3a-3aHandleKind-3a-3aItem"></a>

#### `engine::HandleKind::Item`

```rust
Item
```

Identifies an invalid retained sprite, mesh or text item in a stale-handle diagnostic. Use the typed owner operation rather than interpreting the numeric ID as another resource kind.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer.rs#L178)

<a id="api-engine-3a-3aHandleKind-3a-3aLayer"></a>

#### `engine::HandleKind::Layer`

```rust
Layer
```

Identifies an invalid retained layer in a stale-handle diagnostic. Use the typed owner operation rather than interpreting the numeric ID as another resource kind.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer.rs#L177)

<a id="api-engine-3a-3aHandleKind-3a-3aPaletteVariant"></a>

#### `engine::HandleKind::PaletteVariant`

```rust
PaletteVariant
```

Identifies an invalid palette variant in a stale-handle diagnostic. Use the typed owner operation rather than interpreting the numeric ID as another resource kind.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer.rs#L176)

<a id="api-engine-3a-3aHandleKind-3a-3aSound"></a>

#### `engine::HandleKind::Sound`

```rust
Sound
```

Identifies an invalid audio sound resource in a stale-handle diagnostic. Use the typed owner operation rather than interpreting the numeric ID as another resource kind.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer.rs#L168)

<a id="api-engine-3a-3aHandleKind-3a-3aSpriteRegion"></a>

#### `engine::HandleKind::SpriteRegion`

```rust
SpriteRegion
```

Identifies an invalid sprite region in a stale-handle diagnostic. Use the typed owner operation rather than interpreting the numeric ID as another resource kind.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer.rs#L173)

<a id="api-engine-3a-3aHandleKind-3a-3aSpriteSheet"></a>

#### `engine::HandleKind::SpriteSheet`

```rust
SpriteSheet
```

Identifies an invalid sprite sheet in a stale-handle diagnostic. Use the typed owner operation rather than interpreting the numeric ID as another resource kind.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer.rs#L172)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::HandleKind
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::HandleKind
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::HandleKind
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::HandleKind
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::HandleKind
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::HandleKind
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::HandleKind
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::HandleKind
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::HandleKind
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::HandleKind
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

Related types: [ResourceStatus](/reference/resource-status/), [StaleHandle](/reference/stale-handle/), [RenderStats](/reference/render-stats/), [RenderPrimitiveStats](/reference/render-primitive-stats/).

[Mutations and diagnostics](/concepts/typed-mutations-diagnostics/) explains counters. [Resource lifetime](/concepts/resource-lifetime/) explains stale handles and cleanup.
