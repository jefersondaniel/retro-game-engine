+++
title = "StaleHandle"
[extra]
generated_by = "docs-generator"
+++

`StaleHandle` reports that a runtime handle or item ID cannot be used by the requested owner operation. The kind and diagnostic ID help distinguish an unloaded image, a wrong-kind item or an invalid runtime reference.

Copying an ID does not resurrect its central entry after cleanup. Recreate from game-owned metadata or load again when appropriate. Do not serialize the diagnostic number as a persistent resource identity.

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

<a id="api-engine-3a-3aStaleHandle"></a>

## API: `engine::StaleHandle`

```rust
struct StaleHandle
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer.rs#L143)

Available in the checked configurations: android, libretro, native, wasm.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::StaleHandle::field::id](#api-engine-3a-3aStaleHandle-3a-3afield-3a-3aid) | <code>id: u64</code> | Diagnostic numeric ID of the invalid handle/item. It cannot be used to recreate the resource or bypass owner checks. |
| [engine::StaleHandle::field::kind](#api-engine-3a-3aStaleHandle-3a-3afield-3a-3akind) | <code>kind: engine::HandleKind</code> | Resource category involved in the invalid operation, useful for a specific diagnostic instead of a generic missing-object message. |

<a id="api-engine-3a-3aStaleHandle-3a-3afield-3a-3aid"></a>

#### `engine::StaleHandle::field::id`

```rust
id: u64
```

Diagnostic numeric ID of the invalid handle/item. It cannot be used to recreate the resource or bypass owner checks.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer.rs#L145)

<a id="api-engine-3a-3aStaleHandle-3a-3afield-3a-3akind"></a>

#### `engine::StaleHandle::field::kind`

```rust
kind: engine::HandleKind
```

Resource category involved in the invalid operation, useful for a specific diagnostic instead of a generic missing-object message.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/renderer.rs#L144)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/error/trait.Error.html)

```rust
impl core::error::Error for engine::StaleHandle
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::StaleHandle
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Display.html)

```rust
impl core::fmt::Display for engine::StaleHandle
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::StaleHandle
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::StaleHandle
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::StaleHandle
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::StaleHandle
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::StaleHandle
```

```rust
impl<'a, T> thiserror::aserror::AsDynError<'a> for engine::StaleHandle where T: core::error::Error + 'a
```

```rust
impl<E> anyhow::kind::TraitKind for engine::StaleHandle where E: core::convert::Into<anyhow::Error>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.Into.html)

```rust
impl<T, U> core::convert::Into<U> for engine::StaleHandle where U: core::convert::From<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryFrom.html)

```rust
impl<T, U> core::convert::TryFrom<U> for engine::StaleHandle where U: core::convert::Into<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryInto.html)

```rust
impl<T, U> core::convert::TryInto<U> for engine::StaleHandle where U: core::convert::TryFrom<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/alloc/string/trait.ToString.html)

```rust
impl<T> alloc::string::ToString for engine::StaleHandle where T: core::fmt::Display + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/any/trait.Any.html)

```rust
impl<T> core::any::Any for engine::StaleHandle where T: 'static + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.Borrow.html)

```rust
impl<T> core::borrow::Borrow<T> for engine::StaleHandle where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.BorrowMut.html)

```rust
impl<T> core::borrow::BorrowMut<T> for engine::StaleHandle where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.From.html)

```rust
impl<T> core::convert::From<T> for engine::StaleHandle
```

```rust
impl<T> thiserror::provide::ThiserrorProvide for engine::StaleHandle where T: core::error::Error + ?core::marker::Sized
```

</details>



## Continue

Related types: [ResourceStatus](/reference/resource-status/), [HandleKind](/reference/handle-kind/), [RenderStats](/reference/render-stats/), [RenderPrimitiveStats](/reference/render-primitive-stats/).

[Mutations and diagnostics](/concepts/typed-mutations-diagnostics/) explains counters. [Resource lifetime](/concepts/resource-lifetime/) explains stale handles and cleanup.
