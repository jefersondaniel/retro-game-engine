+++
title = "DuplicateLoaderRegistration"
[extra]
generated_by = "docs-generator"
+++

`DuplicateLoaderRegistration` rejects two loaders claiming the same normalized extension and output type. Registration is checked atomically, so a loader listing several extensions does not partially install when one conflicts.

Remove the duplicate or choose a distinct format/output type rather than relying on registration order. Built-in image, audio and TTF registrations also occupy their keys; an application registration does not silently override them.

## Use it

This helper shows contextual error inspection. Use the same downcast pattern with the error type on this page when your recovery depends on it.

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

<a id="api-engine-3a-3aDuplicateLoaderRegistration"></a>

## API: `engine::DuplicateLoaderRegistration`

```rust
struct DuplicateLoaderRegistration
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/registry.rs#L209)

Available in the checked configurations: android, libretro, native, wasm.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::DuplicateLoaderRegistration::field::extension](#api-engine-3a-3aDuplicateLoaderRegistration-3a-3afield-3a-3aextension) | <code>extension: alloc::string::String</code> | Normalized extension participating in the failed lookup or duplicate key. The requested output type is part of the same dispatch key. |
| [engine::DuplicateLoaderRegistration::field::output](#api-engine-3a-3aDuplicateLoaderRegistration-3a-3afield-3a-3aoutput) | <code>output: &amp;'static str</code> | Diagnostic Rust name of the requested output type. A matching extension for another output type does not satisfy this request. |

<a id="api-engine-3a-3aDuplicateLoaderRegistration-3a-3afield-3a-3aextension"></a>

#### `engine::DuplicateLoaderRegistration::field::extension`

```rust
extension: alloc::string::String
```

Normalized extension participating in the failed lookup or duplicate key. The requested output type is part of the same dispatch key.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/registry.rs#L210)

<a id="api-engine-3a-3aDuplicateLoaderRegistration-3a-3afield-3a-3aoutput"></a>

#### `engine::DuplicateLoaderRegistration::field::output`

```rust
output: &'static str
```

Diagnostic Rust name of the requested output type. A matching extension for another output type does not satisfy this request.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/registry.rs#L211)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/error/trait.Error.html)

```rust
impl core::error::Error for engine::DuplicateLoaderRegistration
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::DuplicateLoaderRegistration
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Display.html)

```rust
impl core::fmt::Display for engine::DuplicateLoaderRegistration
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::DuplicateLoaderRegistration
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::DuplicateLoaderRegistration
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::DuplicateLoaderRegistration
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::DuplicateLoaderRegistration
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::DuplicateLoaderRegistration
```

```rust
impl<'a, T> thiserror::aserror::AsDynError<'a> for engine::DuplicateLoaderRegistration where T: core::error::Error + 'a
```

```rust
impl<E> anyhow::kind::TraitKind for engine::DuplicateLoaderRegistration where E: core::convert::Into<anyhow::Error>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.Into.html)

```rust
impl<T, U> core::convert::Into<U> for engine::DuplicateLoaderRegistration where U: core::convert::From<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryFrom.html)

```rust
impl<T, U> core::convert::TryFrom<U> for engine::DuplicateLoaderRegistration where U: core::convert::Into<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryInto.html)

```rust
impl<T, U> core::convert::TryInto<U> for engine::DuplicateLoaderRegistration where U: core::convert::TryFrom<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/alloc/string/trait.ToString.html)

```rust
impl<T> alloc::string::ToString for engine::DuplicateLoaderRegistration where T: core::fmt::Display + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/any/trait.Any.html)

```rust
impl<T> core::any::Any for engine::DuplicateLoaderRegistration where T: 'static + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.Borrow.html)

```rust
impl<T> core::borrow::Borrow<T> for engine::DuplicateLoaderRegistration where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.BorrowMut.html)

```rust
impl<T> core::borrow::BorrowMut<T> for engine::DuplicateLoaderRegistration where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.From.html)

```rust
impl<T> core::convert::From<T> for engine::DuplicateLoaderRegistration
```

```rust
impl<T> thiserror::provide::ThiserrorProvide for engine::DuplicateLoaderRegistration where T: core::error::Error + ?core::marker::Sized
```

</details>



## Continue

Related types: [Loader](/reference/loader/), [BoxedLoader](/reference/boxed-loader/), [MissingLoader](/reference/missing-loader/).

[Assets and loading](/concepts/assets-loading/) connects requests to readiness. [Custom asset pipelines](/advanced/custom-asset-pipelines/) covers application formats and dependencies.
