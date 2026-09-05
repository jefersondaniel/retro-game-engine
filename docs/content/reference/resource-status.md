+++
title = "ResourceStatus"
[extra]
generated_by = "docs-generator"
+++

`ResourceStatus` is the coarse readiness vocabulary for owner-managed resources. Loading, Installing, Ready and Failed distinguish I/O completion from subsystem usability; these stages are not interchangeable for draw or playback readiness.

Owner queries may return a StaleHandle error rather than the Stale enum value for invalid handles. Do not wait for Stale as a polling transition. Generic AssetReadiness is often more convenient when the next step needs the actual data or shared error.

## Use it

Read the owner's actual status or previous-frame statistics. Handle query errors separately from a resource's stored failure state.

The checked example uses `use engine::prelude::*;`. Functions receiving
`FrameContext`, layers or handles run inside an initialized game callback; the
parameters identify setup supplied by the caller.

<!-- BEGIN COMPILED: reference-atlas -->

```rust
pub struct AtlasFrame {
    pub atlas: Atlas,
    pub region: AtlasRegion,
}
pub fn atlas_frame(ctx: &mut FrameContext<'_>, sheet: Image) -> anyhow::Result<AtlasFrame> {
    let atlas = ctx.renderer.create_atlas(sheet)?;
    let region = ctx
        .renderer
        .atlas_region(&atlas, AtlasRegionRect::new(0, 0, 16, 16)?)?;
    match ctx.renderer.atlas_region_status(region)? {
        ResourceStatus::Failed => eprintln!("{:?}", ctx.renderer.atlas_region_error(region)?),
        _ => {} // Pending regions can already be assigned to retained sprites.
    }
    Ok(AtlasFrame { atlas, region })
}
```
<!-- END COMPILED: reference-atlas -->

<a id="api-engine-3a-3aResourceStatus"></a>

## API: `engine::ResourceStatus`

```rust
enum ResourceStatus
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer.rs#L133)

Available in the checked configurations: android, libretro, native, wasm.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::ResourceStatus::Failed](#api-engine-3a-3aResourceStatus-3a-3aFailed) | <code>Failed</code> | Loading, validation or installation failed; inspect the owner's error query for details before deciding to unload and retry. |
| [engine::ResourceStatus::Installing](#api-engine-3a-3aResourceStatus-3a-3aInstalling) | <code>Installing</code> | Bytes have decoded but the owning renderer/audio subsystem has not completed installation. Decoded data is not yet equivalent to a usable resource. |
| [engine::ResourceStatus::Loading](#api-engine-3a-3aResourceStatus-3a-3aLoading) | <code>Loading</code> | The resource has been reserved but its usable payload is not yet available. Pending retained construction may still be supported. |
| [engine::ResourceStatus::Ready](#api-engine-3a-3aResourceStatus-3a-3aReady) | <code>Ready</code> | The owner considers the resource usable. A generic parent's Ready state does not imply all child handles are ready. |
| [engine::ResourceStatus::Stale](#api-engine-3a-3aResourceStatus-3a-3aStale) | <code>Stale</code> | Vocabulary for invalidated resources. Actual owner queries commonly return StaleHandle as an error rather than returning this variant; handle that error path explicitly. |

<a id="api-engine-3a-3aResourceStatus-3a-3aFailed"></a>

#### `engine::ResourceStatus::Failed`

```rust
Failed
```

Loading, validation or installation failed; inspect the owner's error query for details before deciding to unload and retry.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer.rs#L137)

<a id="api-engine-3a-3aResourceStatus-3a-3aInstalling"></a>

#### `engine::ResourceStatus::Installing`

```rust
Installing
```

Bytes have decoded but the owning renderer/audio subsystem has not completed installation. Decoded data is not yet equivalent to a usable resource.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer.rs#L135)

<a id="api-engine-3a-3aResourceStatus-3a-3aLoading"></a>

#### `engine::ResourceStatus::Loading`

```rust
Loading
```

The resource has been reserved but its usable payload is not yet available. Pending retained construction may still be supported.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer.rs#L134)

<a id="api-engine-3a-3aResourceStatus-3a-3aReady"></a>

#### `engine::ResourceStatus::Ready`

```rust
Ready
```

The owner considers the resource usable. A generic parent's Ready state does not imply all child handles are ready.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer.rs#L136)

<a id="api-engine-3a-3aResourceStatus-3a-3aStale"></a>

#### `engine::ResourceStatus::Stale`

```rust
Stale
```

Vocabulary for invalidated resources. Actual owner queries commonly return StaleHandle as an error rather than returning this variant; handle that error path explicitly.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer.rs#L138)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::ResourceStatus
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::ResourceStatus
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::ResourceStatus
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::ResourceStatus
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::ResourceStatus
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::ResourceStatus
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::ResourceStatus
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::ResourceStatus
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::ResourceStatus
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::ResourceStatus
```

```rust
impl<Q, K> equivalent::Equivalent<K> for engine::ResourceStatus where Q: core::cmp::Eq + ?core::marker::Sized, K: core::borrow::Borrow<Q> + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.Into.html)

```rust
impl<T, U> core::convert::Into<U> for engine::ResourceStatus where U: core::convert::From<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryFrom.html)

```rust
impl<T, U> core::convert::TryFrom<U> for engine::ResourceStatus where U: core::convert::Into<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryInto.html)

```rust
impl<T, U> core::convert::TryInto<U> for engine::ResourceStatus where U: core::convert::TryFrom<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/alloc/borrow/trait.ToOwned.html)

```rust
impl<T> alloc::borrow::ToOwned for engine::ResourceStatus where T: core::clone::Clone
```

[Trait documentation](https://doc.rust-lang.org/stable/core/any/trait.Any.html)

```rust
impl<T> core::any::Any for engine::ResourceStatus where T: 'static + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.Borrow.html)

```rust
impl<T> core::borrow::Borrow<T> for engine::ResourceStatus where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.BorrowMut.html)

```rust
impl<T> core::borrow::BorrowMut<T> for engine::ResourceStatus where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.From.html)

```rust
impl<T> core::convert::From<T> for engine::ResourceStatus
```

</details>



## Continue

Related types: [StaleHandle](/reference/stale-handle/), [HandleKind](/reference/handle-kind/), [RenderStats](/reference/render-stats/), [RenderPrimitiveStats](/reference/render-primitive-stats/).

[Mutations and diagnostics](/concepts/typed-mutations-diagnostics/) explains counters. [Resource lifetime](/concepts/resource-lifetime/) explains stale handles and cleanup.
