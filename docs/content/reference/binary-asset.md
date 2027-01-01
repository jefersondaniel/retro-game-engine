+++
title = "BinaryAsset"
[extra]
generated_by = "docs-generator"
+++

`BinaryAsset` is the raw-byte convenience handle for one-shot consumption. Its underlying entry is the same one used by `Handle<BinaryAssetData>` for the same normalized path, unlike the separate generic and dedicated image routes.

Call `take_binary` only when ready; it returns a `Vec<u8>`. A whole-file buffer moves out directly. Extracting part of a larger response can require a copy. Every copied alias observes that the payload has been taken. Unload the entry when its bookkeeping is no longer needed; the returned bytes are yours independently. A load of a missing file fails with [AssetNotFound](@/reference/asset-not-found.md). After `load_binary_range`, `take_binary_range` is the other way to take the bytes: it returns a [BinaryRange](@/reference/binary-range.md) with everything that was fetched. After `load_binary_mapped`, `take_binary_mapped` takes the file as [FileBytes](@/reference/file-bytes.md), mapped where the platform can map it, and `take_binary` and `take_binary_range` refuse with [BinaryAssetMapped](@/reference/binary-asset-mapped.md). Taking any way counts as the one take.

## Use it

Supply a ready handle from `ctx.assets.load_binary`. The example consumes the bytes and explicitly unloads the central entry.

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

<a id="api-engine-3a-3aBinaryAsset"></a>

## API: `engine::BinaryAsset`

```rust
struct BinaryAsset
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/generic_assets.rs#L306)

Available in the checked configurations: libretro, native, wasm.

### Owner operations

| Operation | Signature | Description |
| --- | --- | --- |
| [`engine::Assets::load_binary`](@/reference/assets.md#api-engine-3a-3aAssets-3a-3aload-5fbinary) | <code>fn load_binary(&amp;mut self, path: &amp;str) -&gt; engine::BinaryAsset</code> | Reserves a one-shot byte payload. This wrapper shares the generic BinaryAssetData entry, and a matching registered binary loader takes precedence over raw fallback. |
| [`engine::Assets::load_binary_mapped`](@/reference/assets.md#api-engine-3a-3aAssets-3a-3aload-5fbinary-5fmapped) | <code>fn load_binary_mapped(&amp;mut self, path: &amp;str) -&gt; engine::BinaryAsset</code> | Load the whole file at `path` as raw bytes the system can page out (ADR 0098): a read-only memory mapping where the host can map it, so a large file a game keeps for a whole scene is not held in its heap. Take it with [`take_binary_mapped`](@/reference/assets.md#api-engine-3a-3aAssets-3a-3atake-5fbinary-5fmapped). |
| [`engine::Assets::binary_status`](@/reference/assets.md#api-engine-3a-3aAssets-3a-3abinary-5fstatus) | <code>fn binary_status(&amp;self, binary: engine::BinaryAsset) -&gt; engine::Result&lt;engine::ResourceStatus&gt;</code> | Queries the generic entry behind a binary handle. Taking the bytes is a separate one-shot state inside the ready payload, not a second load operation. |
| [`engine::Assets::take_binary`](@/reference/assets.md#api-engine-3a-3aAssets-3a-3atake-5fbinary) | <code>fn take_binary(&amp;self, binary: engine::BinaryAsset) -&gt; engine::Result&lt;alloc::vec::Vec&lt;u8&gt;&gt;</code> | The loaded bytes. A whole-file buffer moves out directly. Taking a range can require a copy. A second take fails with `BinaryAssetTaken`, and an asset loaded with `load_binary_mapped` fails with `BinaryAssetMapped`. Wrap them in `std::io::Cursor::new(bytes)` to read them as a stream. |
| [`engine::Assets::take_binary_range`](@/reference/assets.md#api-engine-3a-3aAssets-3a-3atake-5fbinary-5frange) | <code>fn take_binary_range(&amp;self, binary: engine::BinaryAsset) -&gt; engine::Result&lt;engine::BinaryRange&gt;</code> | The fetched bytes and their position in the file. Like `take_binary`, this consumes the asset's bytes. A range ends at the end of the file if it is shorter than requested. The result can be the whole file when the source could not read just part of it. Keep them to serve later ranges without fetching the file again (ADR 0048). |
| [`engine::Assets::take_binary_mapped`](@/reference/assets.md#api-engine-3a-3aAssets-3a-3atake-5fbinary-5fmapped) | <code>fn take_binary_mapped(&amp;self, binary: engine::BinaryAsset) -&gt; engine::Result&lt;engine::FileBytes&gt;</code> | The bytes of a `load_binary_mapped`, mapped where the host could map the file, moved out like `take_binary`. It takes any binary asset: another load's bytes come on the heap, without a copy beyond what `take_binary` makes. Clones share the bytes; the mapping is released with the last one. |
| [`engine::Assets::unload_binary`](@/reference/assets.md#api-engine-3a-3aAssets-3a-3aunload-5fbinary) | <code>fn unload_binary(&amp;mut self, binary: engine::BinaryAsset) -&gt; engine::Result&lt;()&gt;</code> | Release a binary asset, including pending, failed, or already taken data. Copied handles become stale; unloading stale or foreign handles is a no-op. |

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::BinaryAsset::debug_id](#api-engine-3a-3aBinaryAsset-3a-3adebug-5fid) | <code>fn debug_id(self) -&gt; u64</code> | Returns a diagnostic identifier for the current generational handle. It is not globally unique across owners and must not be persisted as an asset key. |

<a id="api-engine-3a-3aBinaryAsset-3a-3adebug-5fid"></a>

#### `engine::BinaryAsset::debug_id`

```rust
fn debug_id(self) -> u64
```

Implementation bounds:

```rust
impl engine::BinaryAsset
```

Returns a diagnostic identifier for the current generational handle. It is not globally unique across owners and must not be persisted as an asset key.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/generic_assets.rs#L313)

### Engine trait implementations

| Member | Signature | Description |
| --- | --- | --- |
| [engine::BinaryAsset::impl::core::fmt::Debug::fmt](#api-engine-3a-3aBinaryAsset-3a-3aimpl-3a-3acore-3a-3afmt-3a-3aDebug-3a-3afmt) | <code>fn fmt(&amp;self, f: &amp;mut core::fmt::Formatter&lt;'_&gt;) -&gt; core::fmt::Result</code> | Formats this value for diagnostics. Debug output may expose runtime IDs or metadata, but is not a stable serialization format or a way to reconstruct resource ownership. |

<a id="api-engine-3a-3aBinaryAsset-3a-3aimpl-3a-3acore-3a-3afmt-3a-3aDebug-3a-3afmt"></a>

#### `engine::BinaryAsset::impl::core::fmt::Debug::fmt`

```rust
fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result
```

Implementation bounds:

```rust
impl core::fmt::Debug for engine::BinaryAsset
```

Formats this value for diagnostics. Debug output may expose runtime IDs or metadata, but is not a stable serialization format or a way to reconstruct resource ownership.

[Trait documentation: `core::fmt::Debug`](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/generic_assets.rs#L323)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::BinaryAsset
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::BinaryAsset
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::BinaryAsset
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::BinaryAsset
```

[Trait documentation](https://doc.rust-lang.org/stable/core/hash/trait.Hash.html)

```rust
impl core::hash::Hash for engine::BinaryAsset
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::BinaryAsset
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::BinaryAsset
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::BinaryAsset
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::BinaryAsset
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::BinaryAsset
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::BinaryAsset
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

Related types: [Assets](@/reference/assets.md), [BinaryAssetData](@/reference/binary-asset-data.md), [BinaryAssetTaken](@/reference/binary-asset-taken.md), [BinaryRange](@/reference/binary-range.md), [AssetNotFound](@/reference/asset-not-found.md).

[Assets and loading](@/concepts/assets-loading.md) connects requests to readiness. [Custom asset pipelines](@/advanced/custom-asset-pipelines.md) covers application formats and dependencies.
