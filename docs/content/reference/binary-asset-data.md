+++
title = "BinaryAssetData"
[extra]
generated_by = "docs-generator"
+++

`BinaryAssetData` is the stored raw-byte payload behind binary loading. Construct it with an owned Vec when implementing a typed loader that produces binary data; otherwise the default binary fallback preserves the bytes fetched by the host.

Bytes are consumed through the owner's BinaryAsset operation rather than borrowed as a permanently shared slice. A registered loader for a binary output extension takes precedence over the raw fallback. Extensionless paths are also valid binary requests.

## Use it

The convenience handle and generic BinaryAssetData route refer to the same one-shot entry. This consumer uses the convenience facade.

The checked example uses `use engine::prelude::*;`. Functions receiving
`FrameContext`, layers or handles run inside an initialized game callback; the
parameters identify setup supplied by the caller.

<!-- BEGIN COMPILED: reference-binary -->

```rust
pub fn read_binary(ctx: &mut FrameContext<'_>, binary: BinaryAsset) -> anyhow::Result<Vec<u8>> {
    // The loaded bytes themselves, not a copy.
    let bytes = ctx.assets.take_binary(binary)?;
    ctx.assets.unload_binary(binary)?;
    Ok(bytes)
}
pub fn was_already_taken(error: &anyhow::Error) -> bool {
    error.is::<engine::BinaryAssetTaken>()
}
```
<!-- END COMPILED: reference-binary -->

<a id="api-engine-3a-3aBinaryAssetData"></a>

## API: `engine::BinaryAssetData`

```rust
struct BinaryAssetData
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/generic_assets.rs#L151)

Available in the checked configurations: libretro, native, wasm.

What a binary load holds until it is taken.

Which `take_*` hands it over, for each way it was loaded (ADR 0098):

| Loaded with | `take_binary` | `take_binary_range` | `take_binary_mapped` |
|---|---|---|---|
| `load_binary` | the bytes, moved | the whole file, moved | the bytes, moved, on the heap |
| `load_binary_range` | the range | what was fetched | the range, as `take_binary` |
| `load_binary_mapped` | `BinaryAssetMapped` | `BinaryAssetMapped` | the mapping |

A mapped load refuses the first two, on every host and whether or not
it could map, rather than copy a large file to the heap; the refusal
leaves it in place for `take_binary_mapped`.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::BinaryAssetData::new](#api-engine-3a-3aBinaryAssetData-3a-3anew) | <code>fn new(bytes: alloc::vec::Vec&lt;u8&gt;) -&gt; Self</code> | Takes ownership of a byte vector for later one-shot consumption through Assets::take_binary. This constructs data only; it does not reserve a loading handle. |

<a id="api-engine-3a-3aBinaryAssetData-3a-3anew"></a>

#### `engine::BinaryAssetData::new`

```rust
fn new(bytes: alloc::vec::Vec<u8>) -> Self
```

Implementation bounds:

```rust
impl engine::BinaryAssetData
```

Takes ownership of a byte vector for later one-shot consumption through Assets::take_binary. This constructs data only; it does not reserve a loading handle.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/generic_assets.rs#L177)

### Engine trait implementations

| Member | Signature | Description |
| --- | --- | --- |
| [engine::BinaryAssetData::impl::core::fmt::Debug::fmt](#api-engine-3a-3aBinaryAssetData-3a-3aimpl-3a-3acore-3a-3afmt-3a-3aDebug-3a-3afmt) | <code>fn fmt(&amp;self, f: &amp;mut core::fmt::Formatter&lt;'_&gt;) -&gt; core::fmt::Result</code> | Implementation of [core::fmt::Debug](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html). |

<a id="api-engine-3a-3aBinaryAssetData-3a-3aimpl-3a-3acore-3a-3afmt-3a-3aDebug-3a-3afmt"></a>

#### `engine::BinaryAssetData::impl::core::fmt::Debug::fmt`

```rust
fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result
```

Implementation bounds:

```rust
impl core::fmt::Debug for engine::BinaryAssetData
```



[Trait documentation: `core::fmt::Debug`](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/generic_assets.rs#L171)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::BinaryAssetData
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::BinaryAssetData
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::BinaryAssetData
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::BinaryAssetData
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::BinaryAssetData
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::BinaryAssetData
```

[Trait documentation](@/reference/asset.md#api-engine-3a-3aAsset)

```rust
impl engine::Asset for engine::BinaryAssetData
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

Related types: [BinaryAsset](@/reference/binary-asset.md), [BinaryAssetTaken](@/reference/binary-asset-taken.md), [Loader](@/reference/loader.md).

[Assets and loading](@/concepts/assets-loading.md) connects requests to readiness. [Custom asset pipelines](@/advanced/custom-asset-pipelines.md) covers application formats and dependencies.
