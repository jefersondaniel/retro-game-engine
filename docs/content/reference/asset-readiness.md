+++
title = "AssetReadiness"
[extra]
generated_by = "docs-generator"
+++

`AssetReadiness<T>` bundles the three useful outcomes of polling a generic load: still loading, a ready read view, or a shared error. It avoids a separate status-then-read sequence and keeps the original failure available for inspection.

A stale or foreign handle is a failure of the readiness query itself, not another enum variant. A Ready parent asset may still contain pending child handles; games decide when those dependencies are sufficient to activate a scene.

## Use it

Match the enum once per update while waiting. Transition game state after materialization so Ready does not create resources repeatedly.

The checked example uses `use engine::prelude::*;`. Functions receiving
`FrameContext`, layers or handles run inside an initialized game callback; the
parameters identify setup supplied by the caller.

<!-- BEGIN COMPILED: reference-assets -->

```rust
pub fn inspect_pixels(ctx: &mut FrameContext<'_>, pixels: Handle<ImageData>) -> anyhow::Result<()> {
    match ctx.assets.readiness(pixels)? {
        AssetReadiness::Loading => {}
        AssetReadiness::Ready(data) => {
            println!("{:?}", data.dimensions());
        }
        AssetReadiness::Failed(error) => {
            eprintln!("{error}");
        }
    }
    Ok(())
}
pub fn request_pixels(ctx: &mut FrameContext<'_>) -> Handle<ImageData> {
    // Pure decoded data; load_image returns a different, renderer-installed handle.
    ctx.assets.load::<ImageData>("game/flag.png")
}
```
<!-- END COMPILED: reference-assets -->

<a id="api-engine-3a-3aAssetReadiness"></a>

## API: `engine::AssetReadiness`

```rust
enum AssetReadiness<'a, T: engine::Asset>
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/generic_assets.rs#L91)

Available in the checked configurations: android, libretro, native, wasm.

Readiness state for a custom asset handle.

`Ready` carries a shared reference-counted read handle. It does not hold the
generic asset-store lock, so nested `Assets` queries are safe while it lives.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::AssetReadiness::Failed](#api-engine-3a-3aAssetReadiness-3a-3aFailed) | <code>Failed(alloc::sync::Arc&lt;anyhow::Error&gt;)</code> | The load failed. |
| [engine::AssetReadiness::Failed::field::0](#api-engine-3a-3aAssetReadiness-3a-3aFailed-3a-3afield-3a-3a0) | <code>0: alloc::sync::Arc&lt;anyhow::Error&gt;</code> | The shared original anyhow failure. Repeated polls preserve the same error allocation and concrete downcast information. |
| [engine::AssetReadiness::Loading](#api-engine-3a-3aAssetReadiness-3a-3aLoading) | <code>Loading</code> | The load has not completed or has not been installed into the generic asset store yet. |
| [engine::AssetReadiness::Ready](#api-engine-3a-3aAssetReadiness-3a-3aReady) | <code>Ready(engine::AssetRead&lt;'a, T&gt;)</code> | The custom asset is ready to read. |
| [engine::AssetReadiness::Ready::field::0](#api-engine-3a-3aAssetReadiness-3a-3aReady-3a-3afield-3a-3a0) | <code>0: engine::AssetRead&lt;'a, T&gt;</code> | A retained read view of the loaded payload. It dereferences to T without keeping the generic store mutex locked. |

<a id="api-engine-3a-3aAssetReadiness-3a-3aFailed"></a>

#### `engine::AssetReadiness::Failed`

```rust
Failed(alloc::sync::Arc<anyhow::Error>)
```

The load failed.

The shared error preserves the original loader failure identity, so
repeated polls can clone the `Arc` cheaply and downcast the same
`anyhow::Error` value.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/generic_assets.rs#L105)

<a id="api-engine-3a-3aAssetReadiness-3a-3aFailed-3a-3afield-3a-3a0"></a>

#### `engine::AssetReadiness::Failed::field::0`

```rust
0: alloc::sync::Arc<anyhow::Error>
```

The shared original anyhow failure. Repeated polls preserve the same error allocation and concrete downcast information.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/generic_assets.rs#L105)

<a id="api-engine-3a-3aAssetReadiness-3a-3aLoading"></a>

#### `engine::AssetReadiness::Loading`

```rust
Loading
```

The load has not completed or has not been installed into the generic
asset store yet.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/generic_assets.rs#L94)

<a id="api-engine-3a-3aAssetReadiness-3a-3aReady"></a>

#### `engine::AssetReadiness::Ready`

```rust
Ready(engine::AssetRead<'a, T>)
```

The custom asset is ready to read.

The contained read handle keeps the asset value alive without holding the
generic asset-store lock.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/generic_assets.rs#L99)

<a id="api-engine-3a-3aAssetReadiness-3a-3aReady-3a-3afield-3a-3a0"></a>

#### `engine::AssetReadiness::Ready::field::0`

```rust
0: engine::AssetRead<'a, T>
```

A retained read view of the loaded payload. It dereferences to T without keeping the generic store mutex locked.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/generic_assets.rs#L99)

### Engine trait implementations

| Member | Signature | Description |
| --- | --- | --- |
| [engine::AssetReadiness::impl::core::fmt::Debug::fmt](#api-engine-3a-3aAssetReadiness-3a-3aimpl-3a-3acore-3a-3afmt-3a-3aDebug-3a-3afmt) | <code>fn fmt(&amp;self, f: &amp;mut core::fmt::Formatter&lt;'_&gt;) -&gt; core::fmt::Result</code> | Formats this value for diagnostics. Debug output may expose runtime IDs or metadata, but is not a stable serialization format or a way to reconstruct resource ownership. |

<a id="api-engine-3a-3aAssetReadiness-3a-3aimpl-3a-3acore-3a-3afmt-3a-3aDebug-3a-3afmt"></a>

#### `engine::AssetReadiness::impl::core::fmt::Debug::fmt`

```rust
fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result
```

Implementation bounds:

```rust
impl<T: engine::Asset> core::fmt::Debug for engine::AssetReadiness<'_, T>
```

Formats this value for diagnostics. Debug output may expose runtime IDs or metadata, but is not a stable serialization format or a way to reconstruct resource ownership.

[Trait documentation: `core::fmt::Debug`](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/generic_assets.rs#L109)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl<'a, T> core::marker::Send for engine::AssetReadiness<'a, T> where engine::AssetRead<'a, T>: core::marker::Send
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl<'a, T> core::marker::Sync for engine::AssetReadiness<'a, T> where engine::AssetRead<'a, T>: core::marker::Sync
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl<'a, T> core::marker::Unpin for engine::AssetReadiness<'a, T> where engine::AssetRead<'a, T>: core::marker::Unpin
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl<'a, T> core::panic::RefUnwindSafe for engine::AssetReadiness<'a, T> where engine::AssetRead<'a, T>: core::panic::RefUnwindSafe
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl<'a, T> core::panic::UnwindSafe for engine::AssetReadiness<'a, T> where engine::AssetRead<'a, T>: core::panic::UnwindSafe
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.Into.html)

```rust
impl<T, U> core::convert::Into<U> for engine::AssetReadiness<'a, T> where U: core::convert::From<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryFrom.html)

```rust
impl<T, U> core::convert::TryFrom<U> for engine::AssetReadiness<'a, T> where U: core::convert::Into<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryInto.html)

```rust
impl<T, U> core::convert::TryInto<U> for engine::AssetReadiness<'a, T> where U: core::convert::TryFrom<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl<T: engine::Asset> core::fmt::Debug for engine::AssetReadiness<'_, T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/any/trait.Any.html)

```rust
impl<T> core::any::Any for engine::AssetReadiness<'a, T> where T: 'static + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.Borrow.html)

```rust
impl<T> core::borrow::Borrow<T> for engine::AssetReadiness<'a, T> where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.BorrowMut.html)

```rust
impl<T> core::borrow::BorrowMut<T> for engine::AssetReadiness<'a, T> where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.From.html)

```rust
impl<T> core::convert::From<T> for engine::AssetReadiness<'a, T>
```

</details>



## Continue

Related types: [Assets](/reference/assets/), [Handle](/reference/handle/), [Loader](/reference/loader/), [LoadDeps](/reference/load-deps/).

[Assets and loading](/concepts/assets-loading/) connects requests to readiness. [Custom asset pipelines](/advanced/custom-asset-pipelines/) covers application formats and dependencies.
