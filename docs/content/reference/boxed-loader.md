+++
title = "BoxedLoader"
[extra]
generated_by = "docs-generator"
+++

`BoxedLoader` erases a concrete Loader's implementation while retaining its output type, supported extensions and diagnostic identity. It allows Game::loaders to return heterogeneous loaders in one list without discarding typed dispatch.

Construct it from a loader value; startup rejects duplicate extension/output registrations rather than silently replacing an existing format. Its metadata queries describe selection and error reporting, not a second game-facing decoding API.

## Use it

The boxed loader list is the bridge from your concrete loader implementation to runtime registration.

The checked example uses `use engine::prelude::*;`. Functions receiving
`FrameContext`, layers or handles run inside an initialized game callback; the
parameters identify setup supplied by the caller.

<!-- BEGIN COMPILED: reference-loader -->

```rust
pub struct Caption(pub String);
impl Asset for Caption {}
pub struct CaptionLoader;
impl Loader for CaptionLoader {
    type Output = Caption;
    fn extensions(&self) -> &'static [&'static str] {
        &["caption"]
    }
    fn load(&self, mut stream: StreamPayload, _deps: &LoadDeps) -> anyhow::Result<Caption> {
        use std::io::Read;
        let mut text = String::new();
        stream.read_to_string(&mut text)?;
        Ok(Caption(text))
    }
}
pub fn game_loaders() -> Vec<BoxedLoader> {
    // Return this from Game::loaders, before Game::new submits loads.
    vec![BoxedLoader::new(CaptionLoader)]
}
```
<!-- END COMPILED: reference-loader -->

<a id="api-engine-3a-3aBoxedLoader"></a>

## API: `engine::BoxedLoader`

```rust
struct BoxedLoader
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/registry.rs#L41)

Available in the checked configurations: android, libretro, native, wasm.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::BoxedLoader::extensions](#api-engine-3a-3aBoxedLoader-3a-3aextensions) | <code>fn extensions(&amp;self) -&gt; &amp;'static [&amp;'static str]</code> | Returns the loader's declared supported extensions. Registration normalizes these names for lookup and duplicate checks. |
| [engine::BoxedLoader::loader_name](#api-engine-3a-3aBoxedLoader-3a-3aloader-5fname) | <code>fn loader_name(&amp;self) -&gt; &amp;'static str</code> | Returns the diagnostic implementation type name carried into load failures. This identifies the selected parser without exposing its concrete instance. |
| [engine::BoxedLoader::new](#api-engine-3a-3aBoxedLoader-3a-3anew) | <code>fn new&lt;L: engine::Loader&gt;(loader: L) -&gt; Self</code> | Stores a concrete loader behind type erasure while capturing output type, format extensions and diagnostic implementation name. No asset is read during boxing. |
| [engine::BoxedLoader::output_name](#api-engine-3a-3aBoxedLoader-3a-3aoutput-5fname) | <code>fn output_name(&amp;self) -&gt; &amp;'static str</code> | Returns a diagnostic Rust name for the output type. Use it to explain selection failures, not as an on-disk format tag. |
| [engine::BoxedLoader::output_type](#api-engine-3a-3aBoxedLoader-3a-3aoutput-5ftype) | <code>fn output_type(&amp;self) -&gt; core::any::TypeId</code> | Returns the runtime TypeId of the loader output. This participates in dispatch and is not a serialized type identifier. |

<a id="api-engine-3a-3aBoxedLoader-3a-3aextensions"></a>

#### `engine::BoxedLoader::extensions`

```rust
fn extensions(&self) -> &'static [&'static str]
```

Implementation bounds:

```rust
impl engine::BoxedLoader
```

Returns the loader's declared supported extensions. Registration normalizes these names for lookup and duplicate checks.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/registry.rs#L85)

<a id="api-engine-3a-3aBoxedLoader-3a-3aloader-5fname"></a>

#### `engine::BoxedLoader::loader_name`

```rust
fn loader_name(&self) -> &'static str
```

Implementation bounds:

```rust
impl engine::BoxedLoader
```

Returns the diagnostic implementation type name carried into load failures. This identifies the selected parser without exposing its concrete instance.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/registry.rs#L97)

<a id="api-engine-3a-3aBoxedLoader-3a-3anew"></a>

#### `engine::BoxedLoader::new`

```rust
fn new<L: engine::Loader>(loader: L) -> Self
```

Implementation bounds:

```rust
impl engine::BoxedLoader
```

Stores a concrete loader behind type erasure while capturing output type, format extensions and diagnostic implementation name. No asset is read during boxing.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/registry.rs#L52)

<a id="api-engine-3a-3aBoxedLoader-3a-3aoutput-5fname"></a>

#### `engine::BoxedLoader::output_name`

```rust
fn output_name(&self) -> &'static str
```

Implementation bounds:

```rust
impl engine::BoxedLoader
```

Returns a diagnostic Rust name for the output type. Use it to explain selection failures, not as an on-disk format tag.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/registry.rs#L93)

<a id="api-engine-3a-3aBoxedLoader-3a-3aoutput-5ftype"></a>

#### `engine::BoxedLoader::output_type`

```rust
fn output_type(&self) -> core::any::TypeId
```

Implementation bounds:

```rust
impl engine::BoxedLoader
```

Returns the runtime TypeId of the loader output. This participates in dispatch and is not a serialized type identifier.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/registry.rs#L89)

### Engine trait implementations

| Member | Signature | Description |
| --- | --- | --- |
| [engine::BoxedLoader::impl::core::fmt::Debug::fmt](#api-engine-3a-3aBoxedLoader-3a-3aimpl-3a-3acore-3a-3afmt-3a-3aDebug-3a-3afmt) | <code>fn fmt(&amp;self, f: &amp;mut core::fmt::Formatter&lt;'_&gt;) -&gt; core::fmt::Result</code> | Formats this value for diagnostics. Debug output may expose runtime IDs or metadata, but is not a stable serialization format or a way to reconstruct resource ownership. |

<a id="api-engine-3a-3aBoxedLoader-3a-3aimpl-3a-3acore-3a-3afmt-3a-3aDebug-3a-3afmt"></a>

#### `engine::BoxedLoader::impl::core::fmt::Debug::fmt`

```rust
fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result
```

Implementation bounds:

```rust
impl core::fmt::Debug for engine::BoxedLoader
```

Formats this value for diagnostics. Debug output may expose runtime IDs or metadata, but is not a stable serialization format or a way to reconstruct resource ownership.

[Trait documentation: `core::fmt::Debug`](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/registry.rs#L116)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl !core::panic::RefUnwindSafe for engine::BoxedLoader
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl !core::panic::UnwindSafe for engine::BoxedLoader
```

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::BoxedLoader
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::BoxedLoader
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::BoxedLoader
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::BoxedLoader
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::BoxedLoader
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.Into.html)

```rust
impl<T, U> core::convert::Into<U> for engine::BoxedLoader where U: core::convert::From<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryFrom.html)

```rust
impl<T, U> core::convert::TryFrom<U> for engine::BoxedLoader where U: core::convert::Into<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryInto.html)

```rust
impl<T, U> core::convert::TryInto<U> for engine::BoxedLoader where U: core::convert::TryFrom<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/alloc/borrow/trait.ToOwned.html)

```rust
impl<T> alloc::borrow::ToOwned for engine::BoxedLoader where T: core::clone::Clone
```

[Trait documentation](https://doc.rust-lang.org/stable/core/any/trait.Any.html)

```rust
impl<T> core::any::Any for engine::BoxedLoader where T: 'static + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.Borrow.html)

```rust
impl<T> core::borrow::Borrow<T> for engine::BoxedLoader where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.BorrowMut.html)

```rust
impl<T> core::borrow::BorrowMut<T> for engine::BoxedLoader where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.From.html)

```rust
impl<T> core::convert::From<T> for engine::BoxedLoader
```

</details>



## Continue

Related types: [Assets](/reference/assets/), [Handle](/reference/handle/), [AssetReadiness](/reference/asset-readiness/), [Loader](/reference/loader/).

[Assets and loading](/concepts/assets-loading/) connects requests to readiness. [Custom asset pipelines](/advanced/custom-asset-pipelines/) covers application formats and dependencies.
