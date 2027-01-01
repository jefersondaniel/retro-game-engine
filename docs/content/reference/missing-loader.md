+++
title = "MissingLoader"
[extra]
generated_by = "docs-generator"
+++

`MissingLoader` means no loader matched a requested extension and output type. It is distinct from bytes failing to decode: no parser was selected. Generic roots and dependencies cache the failed entry until explicit unload.

Register application loaders in Game::loaders. Built-in media formats are registered by default and binary has a terminal fallback. Requesting the same extension as a different output type may legitimately require another loader.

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

<a id="api-engine-3a-3aMissingLoader"></a>

## API: `engine::MissingLoader`

```rust
struct MissingLoader
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/registry.rs#L216)

Available in the checked configurations: libretro, native, wasm.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::MissingLoader::field::extension](#api-engine-3a-3aMissingLoader-3a-3afield-3a-3aextension) | <code>extension: alloc::string::String</code> | Normalized extension participating in the failed lookup or duplicate key. The requested output type is part of the same dispatch key. |
| [engine::MissingLoader::field::output](#api-engine-3a-3aMissingLoader-3a-3afield-3a-3aoutput) | <code>output: &amp;'static str</code> | Diagnostic Rust name of the requested output type. A matching extension for another output type does not satisfy this request. |
| [engine::MissingLoader::field::path](#api-engine-3a-3aMissingLoader-3a-3afield-3a-3apath) | <code>path: alloc::string::String</code> | The asset path associated with this failure. Use it to repair content or report context; it is not permission to bypass the portable asset root. |

<a id="api-engine-3a-3aMissingLoader-3a-3afield-3a-3aextension"></a>

#### `engine::MissingLoader::field::extension`

```rust
extension: alloc::string::String
```

Normalized extension participating in the failed lookup or duplicate key. The requested output type is part of the same dispatch key.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/registry.rs#L218)

<a id="api-engine-3a-3aMissingLoader-3a-3afield-3a-3aoutput"></a>

#### `engine::MissingLoader::field::output`

```rust
output: &'static str
```

Diagnostic Rust name of the requested output type. A matching extension for another output type does not satisfy this request.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/registry.rs#L219)

<a id="api-engine-3a-3aMissingLoader-3a-3afield-3a-3apath"></a>

#### `engine::MissingLoader::field::path`

```rust
path: alloc::string::String
```

The asset path associated with this failure. Use it to repair content or report context; it is not permission to bypass the portable asset root.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/registry.rs#L217)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/error/trait.Error.html)

```rust
impl core::error::Error for engine::MissingLoader
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::MissingLoader
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Display.html)

```rust
impl core::fmt::Display for engine::MissingLoader
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::MissingLoader
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::MissingLoader
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::MissingLoader
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::MissingLoader
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::MissingLoader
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

Related types: [Loader](@/reference/loader.md), [BoxedLoader](@/reference/boxed-loader.md), [DuplicateLoaderRegistration](@/reference/duplicate-loader-registration.md), [AssetLoadFailed](@/reference/asset-load-failed.md).

[Assets and loading](@/concepts/assets-loading.md) connects requests to readiness. [Custom asset pipelines](@/advanced/custom-asset-pipelines.md) covers application formats and dependencies.
