+++
title = "AssetLoadFailed"
[extra]
generated_by = "docs-generator"
+++

`AssetLoadFailed` attaches request path, output type, selected route and loader identity to a decoding failure. It preserves the underlying source error, making a failed custom parser distinguishable from a missing registration.

Inspect it through the owning facade's error result after the load fails. Its request ID is diagnostic state for this runtime, not a persisted asset identifier; repair the source data or loader and explicitly unload before retrying a cached failure.

## Use it

This helper takes an error caught by the caller. With
`use engine::prelude::*;` and the course's `anyhow` dependency,
use `downcast_ref` to check its type without matching words in a
message. The helper [logs a warning](@/concepts/errors-logging.md#where-to-look).
The caller still decides whether to continue.

<!-- BEGIN COMPILED: reference-errors -->

```rust
pub fn report_resource_error(error: &anyhow::Error) {
    if let Some(stale) = error.downcast_ref::<engine::StaleHandle>() {
        engine::log::warn!(
            "resource {:?} #{} is no longer usable",
            stale.kind,
            stale.id
        );
    } else if let Some(path) = error.downcast_ref::<engine::InvalidAssetPath>() {
        engine::log::warn!("fix asset path {}: {}", path.path, path.reason);
    } else if let Some(missing) = error.downcast_ref::<AssetNotFound>() {
        engine::log::warn!("{} does not exist", missing.path);
    } else if let Some(load) = error.downcast_ref::<engine::AssetLoadFailed>() {
        engine::log::warn!("{} failed: {}", load.path, load.source);
    } else if let Some(missing) = error.downcast_ref::<engine::MissingLoader>() {
        engine::log::warn!("{} needs a loader for {}", missing.path, missing.output);
    } else if let Some(duplicate) = error.downcast_ref::<engine::DuplicateLoaderRegistration>() {
        engine::log::warn!(
            "duplicate .{} loader for {}",
            duplicate.extension,
            duplicate.output
        );
    } else if let Some(viewport) = error.downcast_ref::<InvalidLogicalViewport>() {
        engine::log::warn!("keep the previous viewport: {viewport}");
    } else {
        engine::log::warn!("{error:#}");
    }
}
```
<!-- END COMPILED: reference-errors -->

<a id="api-engine-3a-3aAssetLoadFailed"></a>

## API: `engine::AssetLoadFailed`

```rust
struct AssetLoadFailed
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading.rs#L71)

Available in the checked configurations: libretro, native, wasm.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::AssetLoadFailed::field::asset_type_name](#api-engine-3a-3aAssetLoadFailed-3a-3afield-3a-3aasset-5ftype-5fname) | <code>asset_type_name: &amp;'static str</code> | Diagnostic Rust name of the requested payload, useful when an extension is registered for more than one output type. |
| [engine::AssetLoadFailed::field::id](#api-engine-3a-3aAssetLoadFailed-3a-3afield-3a-3aid) | <code>id: u64</code> | Load request ID for correlating this error with host diagnostics in the current runtime. It is not a persistent asset identifier. |
| [engine::AssetLoadFailed::field::kind](#api-engine-3a-3aAssetLoadFailed-3a-3afield-3a-3akind) | <code>kind: engine::AssetKind</code> | The request's settlement category, distinguishing generic payloads from subsystem-installable resources. |
| [engine::AssetLoadFailed::field::loader_name](#api-engine-3a-3aAssetLoadFailed-3a-3afield-3a-3aloader-5fname) | <code>loader_name: core::option::Option&lt;&amp;'static str&gt;</code> | Optional implementation name of the selected loader. It adds parser context without replacing the underlying source failure. |
| [engine::AssetLoadFailed::field::path](#api-engine-3a-3aAssetLoadFailed-3a-3afield-3a-3apath) | <code>path: alloc::string::String</code> | The asset path associated with this failure. Use it to repair content or report context; it is not permission to bypass the portable asset root. |
| [engine::AssetLoadFailed::field::route](#api-engine-3a-3aAssetLoadFailed-3a-3afield-3a-3aroute) | <code>route: engine::LoaderRoute</code> | Selected loader routing class, including builtin, custom and binary cases. Browser MP3 optimization depends on selection identity rather than extension alone. |
| [engine::AssetLoadFailed::field::source](#api-engine-3a-3aAssetLoadFailed-3a-3afield-3a-3asource) | <code>source: anyhow::Error</code> | The original anyhow error from transport/decoding or installation context. Inspect its error chain when application-specific recovery is needed. |

<a id="api-engine-3a-3aAssetLoadFailed-3a-3afield-3a-3aasset-5ftype-5fname"></a>

#### `engine::AssetLoadFailed::field::asset_type_name`

```rust
asset_type_name: &'static str
```

Diagnostic Rust name of the requested payload, useful when an extension is registered for more than one output type.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading.rs#L75)

<a id="api-engine-3a-3aAssetLoadFailed-3a-3afield-3a-3aid"></a>

#### `engine::AssetLoadFailed::field::id`

```rust
id: u64
```

Load request ID for correlating this error with host diagnostics in the current runtime. It is not a persistent asset identifier.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading.rs#L72)

<a id="api-engine-3a-3aAssetLoadFailed-3a-3afield-3a-3akind"></a>

#### `engine::AssetLoadFailed::field::kind`

```rust
kind: engine::AssetKind
```

The request's settlement category, distinguishing generic payloads from subsystem-installable resources.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading.rs#L74)

<a id="api-engine-3a-3aAssetLoadFailed-3a-3afield-3a-3aloader-5fname"></a>

#### `engine::AssetLoadFailed::field::loader_name`

```rust
loader_name: core::option::Option<&'static str>
```

Optional implementation name of the selected loader. It adds parser context without replacing the underlying source failure.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading.rs#L77)

<a id="api-engine-3a-3aAssetLoadFailed-3a-3afield-3a-3apath"></a>

#### `engine::AssetLoadFailed::field::path`

```rust
path: alloc::string::String
```

The asset path associated with this failure. Use it to repair content or report context; it is not permission to bypass the portable asset root.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading.rs#L73)

<a id="api-engine-3a-3aAssetLoadFailed-3a-3afield-3a-3aroute"></a>

#### `engine::AssetLoadFailed::field::route`

```rust
route: engine::LoaderRoute
```

Selected loader routing class, including builtin, custom and binary cases. Browser MP3 optimization depends on selection identity rather than extension alone.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading.rs#L76)

<a id="api-engine-3a-3aAssetLoadFailed-3a-3afield-3a-3asource"></a>

#### `engine::AssetLoadFailed::field::source`

```rust
source: anyhow::Error
```

The original anyhow error from transport/decoding or installation context. Inspect its error chain when application-specific recovery is needed.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading.rs#L79)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/error/trait.Error.html)

```rust
impl core::error::Error for engine::AssetLoadFailed
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::AssetLoadFailed
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Display.html)

```rust
impl core::fmt::Display for engine::AssetLoadFailed
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::AssetLoadFailed
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::AssetLoadFailed
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::AssetLoadFailed
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::AssetLoadFailed
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::AssetLoadFailed
```

```rust
impl<'a, T> thiserror::aserror::AsDynError<'a> for T where T: core::error::Error + 'a
```

```rust
impl<E> anyhow::kind::TraitKind for E where E: core::convert::Into<anyhow::Error>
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

[Trait documentation](https://doc.rust-lang.org/stable/alloc/string/trait.ToString.html)

```rust
impl<T> alloc::string::ToString for T where T: core::fmt::Display + ?core::marker::Sized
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

```rust
impl<T> thiserror::provide::ThiserrorProvide for T where T: core::error::Error + ?core::marker::Sized
```

</details>



## Continue

Related types: [Assets](@/reference/assets.md), [AssetReadiness](@/reference/asset-readiness.md), [MissingLoader](@/reference/missing-loader.md), [InvalidAssetPath](@/reference/invalid-asset-path.md).

[Assets and loading](@/concepts/assets-loading.md) connects requests to readiness. [Custom asset pipelines](@/advanced/custom-asset-pipelines.md) covers application formats and dependencies.
