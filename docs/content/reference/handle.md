+++
title = "Handle"
[extra]
generated_by = "docs-generator"
+++

`Handle<T>` is a copyable key for one generic asset entry, not a smart pointer owning T. Its type parameter prevents reading the entry as an unrelated payload; its owner identity also prevents using another runtime's asset facade to access it.

Copying or dropping a handle does not change resource lifetime. The owning Assets facade exposes readiness, reads and explicit unload. Unloading invalidates all copied aliases, while a read already obtained from the store has its own retained view of the payload.

## Use it

The function parameter is the retained handle from an earlier request. It remains valid across frames until the owner unloads it.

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

<a id="api-engine-3a-3aHandle"></a>

## API: `engine::Handle`

```rust
struct Handle<T: engine::Asset>
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/generic_assets.rs#L20)

Available in the checked configurations: android, libretro, native, wasm.

### Owner operations

| Operation | Signature | Description |
| --- | --- | --- |
| [`engine::Assets::load`](/reference/assets/#api-engine-3a-3aAssets-3a-3aload) | <code>fn load&lt;T: engine::Asset&gt;(&amp;mut self, path: &amp;str) -&gt; engine::Handle&lt;T&gt;</code> | Reserves a generic pure-data handle using normalized path and output type. Repeated requests share its entry, including cached failures; unload before an intentional retry. |
| [`engine::Assets::readiness`](/reference/assets/#api-engine-3a-3aAssets-3a-3areadiness) | <code>fn readiness&lt;T: engine::Asset&gt;(&amp;self, handle: engine::Handle&lt;T&gt;) -&gt; engine::Result&lt;engine::AssetReadiness&lt;'_, T&gt;&gt;</code> | Return the current state of a custom asset handle with one store lookup. |
| [`engine::Assets::get`](/reference/assets/#api-engine-3a-3aAssets-3a-3aget) | <code>fn get&lt;T: engine::Asset&gt;(&amp;self, handle: engine::Handle&lt;T&gt;) -&gt; engine::Result&lt;core::option::Option&lt;engine::AssetRead&lt;'_, T&gt;&gt;&gt;</code> | Returns an optional ready read view without holding the store mutex. None means no ready value; use readiness or error when a stored failure must be distinguished. |
| [`engine::Assets::unload`](/reference/assets/#api-engine-3a-3aAssets-3a-3aunload) | <code>fn unload&lt;T: engine::Asset&gt;(&amp;mut self, handle: engine::Handle&lt;T&gt;) -&gt; engine::Result&lt;()&gt;</code> | Releases this owner's generic entry and invalidates its copied handles. Repeated or foreign cleanup is idempotent; a later load of the path reserves a fresh entry. |

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::Handle::debug_id](#api-engine-3a-3aHandle-3a-3adebug-5fid) | <code>fn debug_id(self) -&gt; u64</code> | Returns a diagnostic identifier for the current generational handle. It is not globally unique across owners and must not be persisted as an asset key. |

<a id="api-engine-3a-3aHandle-3a-3adebug-5fid"></a>

#### `engine::Handle::debug_id`

```rust
fn debug_id(self) -> u64
```

Implementation bounds:

```rust
impl<T: engine::Asset> engine::Handle<T>
```

Returns a diagnostic identifier for the current generational handle. It is not globally unique across owners and must not be persisted as an asset key.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/generic_assets.rs#L37)

### Engine trait implementations

| Member | Signature | Description |
| --- | --- | --- |
| [engine::Handle::impl::core::clone::Clone::clone](#api-engine-3a-3aHandle-3a-3aimpl-3a-3acore-3a-3aclone-3a-3aClone-3a-3aclone) | <code>fn clone(&amp;self) -&gt; Self</code> | Copies the typed owner-tagged key without incrementing resource ownership. Explicit unload invalidates every copied alias. |
| [engine::Handle::impl::core::cmp::PartialEq::eq](#api-engine-3a-3aHandle-3a-3aimpl-3a-3acore-3a-3acmp-3a-3aPartialEq-3a-3aeq) | <code>fn eq(&amp;self, other: &amp;Self) -&gt; bool</code> | Compares complete typed handle identity, including owner and generation, rather than just the displayed diagnostic number. |
| [engine::Handle::impl::core::fmt::Debug::fmt](#api-engine-3a-3aHandle-3a-3aimpl-3a-3acore-3a-3afmt-3a-3aDebug-3a-3afmt) | <code>fn fmt(&amp;self, f: &amp;mut core::fmt::Formatter&lt;'_&gt;) -&gt; core::fmt::Result</code> | Formats this value for diagnostics. Debug output may expose runtime IDs or metadata, but is not a stable serialization format or a way to reconstruct resource ownership. |
| [engine::Handle::impl::core::hash::Hash::hash](#api-engine-3a-3aHandle-3a-3aimpl-3a-3acore-3a-3ahash-3a-3aHash-3a-3ahash) | <code>fn hash&lt;H: core::hash::Hasher&gt;(&amp;self, state: &amp;mut H)</code> | Hashes the typed key including its owner identity for use in game-side lookup collections. A hash value is not a persisted asset identifier. |

<a id="api-engine-3a-3aHandle-3a-3aimpl-3a-3acore-3a-3aclone-3a-3aClone-3a-3aclone"></a>

#### `engine::Handle::impl::core::clone::Clone::clone`

```rust
fn clone(&self) -> Self
```

Implementation bounds:

```rust
impl<T: engine::Asset> core::clone::Clone for engine::Handle<T>
```

Copies the typed owner-tagged key without incrementing resource ownership. Explicit unload invalidates every copied alias.

[Trait documentation: `core::clone::Clone`](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/generic_assets.rs#L43)

<a id="api-engine-3a-3aHandle-3a-3aimpl-3a-3acore-3a-3acmp-3a-3aPartialEq-3a-3aeq"></a>

#### `engine::Handle::impl::core::cmp::PartialEq::eq`

```rust
fn eq(&self, other: &Self) -> bool
```

Implementation bounds:

```rust
impl<T: engine::Asset> core::cmp::PartialEq for engine::Handle<T>
```

Compares complete typed handle identity, including owner and generation, rather than just the displayed diagnostic number.

[Trait documentation: `core::cmp::PartialEq`](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/generic_assets.rs#L51)

<a id="api-engine-3a-3aHandle-3a-3aimpl-3a-3acore-3a-3afmt-3a-3aDebug-3a-3afmt"></a>

#### `engine::Handle::impl::core::fmt::Debug::fmt`

```rust
fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result
```

Implementation bounds:

```rust
impl<T: engine::Asset> core::fmt::Debug for engine::Handle<T>
```

Formats this value for diagnostics. Debug output may expose runtime IDs or metadata, but is not a stable serialization format or a way to reconstruct resource ownership.

[Trait documentation: `core::fmt::Debug`](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/generic_assets.rs#L65)

<a id="api-engine-3a-3aHandle-3a-3aimpl-3a-3acore-3a-3ahash-3a-3aHash-3a-3ahash"></a>

#### `engine::Handle::impl::core::hash::Hash::hash`

```rust
fn hash<H: core::hash::Hasher>(&self, state: &mut H)
```

Implementation bounds:

```rust
impl<T: engine::Asset> core::hash::Hash for engine::Handle<T>
```

Hashes the typed key including its owner identity for use in game-side lookup collections. A hash value is not a persisted asset identifier.

[Trait documentation: `core::hash::Hash`](https://doc.rust-lang.org/stable/core/hash/trait.Hash.html)

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/generic_assets.rs#L59)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

```rust
impl<Q, K> equivalent::Equivalent<K> for engine::Handle<T> where Q: core::cmp::Eq + ?core::marker::Sized, K: core::borrow::Borrow<Q> + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.Into.html)

```rust
impl<T, U> core::convert::Into<U> for engine::Handle<T> where U: core::convert::From<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryFrom.html)

```rust
impl<T, U> core::convert::TryFrom<U> for engine::Handle<T> where U: core::convert::Into<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryInto.html)

```rust
impl<T, U> core::convert::TryInto<U> for engine::Handle<T> where U: core::convert::TryFrom<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl<T: engine::Asset> core::clone::Clone for engine::Handle<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl<T: engine::Asset> core::cmp::Eq for engine::Handle<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl<T: engine::Asset> core::cmp::PartialEq for engine::Handle<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl<T: engine::Asset> core::fmt::Debug for engine::Handle<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/hash/trait.Hash.html)

```rust
impl<T: engine::Asset> core::hash::Hash for engine::Handle<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl<T: engine::Asset> core::marker::Copy for engine::Handle<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/alloc/borrow/trait.ToOwned.html)

```rust
impl<T> alloc::borrow::ToOwned for engine::Handle<T> where T: core::clone::Clone
```

[Trait documentation](https://doc.rust-lang.org/stable/core/any/trait.Any.html)

```rust
impl<T> core::any::Any for engine::Handle<T> where T: 'static + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.Borrow.html)

```rust
impl<T> core::borrow::Borrow<T> for engine::Handle<T> where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.BorrowMut.html)

```rust
impl<T> core::borrow::BorrowMut<T> for engine::Handle<T> where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.From.html)

```rust
impl<T> core::convert::From<T> for engine::Handle<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl<T> core::marker::Send for engine::Handle<T> where core::marker::PhantomData<fn() -> T>: core::marker::Send
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl<T> core::marker::Sync for engine::Handle<T> where core::marker::PhantomData<fn() -> T>: core::marker::Sync
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl<T> core::marker::Unpin for engine::Handle<T> where core::marker::PhantomData<fn() -> T>: core::marker::Unpin
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl<T> core::panic::RefUnwindSafe for engine::Handle<T> where core::marker::PhantomData<fn() -> T>: core::panic::RefUnwindSafe
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl<T> core::panic::UnwindSafe for engine::Handle<T> where core::marker::PhantomData<fn() -> T>: core::panic::UnwindSafe
```

</details>



## Continue

Related types: [Assets](/reference/assets/), [AssetReadiness](/reference/asset-readiness/), [Loader](/reference/loader/), [LoadDeps](/reference/load-deps/).

[Assets and loading](/concepts/assets-loading/) connects requests to readiness. [Custom asset pipelines](/advanced/custom-asset-pipelines/) covers application formats and dependencies.
