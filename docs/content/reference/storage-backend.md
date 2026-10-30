+++
title = "StorageBackend"
[extra]
generated_by = "docs-generator"
+++

A `StorageBackend` decides where a game's saved data lives. Each host has a default: `FileStorage` in the user data directory on desktop, `FileStorage` in the frontend save directory on libretro, and IndexedDB on the web. Return a backend from `Game::storage()` to replace it, for example to keep data only in memory or to sync it to a service.

Backends only move bytes. Key validation, size limits, change coalescing, and retries are done by the engine, so every backend behaves the same for game code. A backend lives on the game thread and must never block a frame: `start_load` and `start_write` begin work and return, and the host polls `poll_load` and `poll_write` once per frame until they are ready. Slow work belongs on a background thread or an asynchronous browser API.

## Choose Where Data Lives

`MemoryStorage` keeps data only while the game runs, which suits kiosk builds, demos, and tests.

<!-- BEGIN COMPILED: storage-backend -->

```rust
pub struct DemoGame;

impl Game for DemoGame {
    fn config() -> GameConfig {
        GameConfig {
            title: "Kiosk Demo",
            storage_id: StorageId::new("com.example.kiosk-demo"),
            ..GameConfig::default()
        }
    }

    // A kiosk build keeps progress only until the game closes.
    fn storage() -> Option<Box<dyn StorageBackend>> {
        Some(Box::new(MemoryStorage::new()))
    }

    fn new(_ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        Ok(Self)
    }

    fn frame(&mut self, _ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        Ok(())
    }
}
```
<!-- END COMPILED: storage-backend -->

`FileStorage::new(root)` stores each key as `<root>/<storage id>/<key>.bin`, replacing files atomically. It is not available on the web host.

<a id="api-engine-3a-3aStorageBackend"></a>

## API: `engine::StorageBackend`

```rust
trait StorageBackend
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/storage/backend.rs#L20)

Available in the checked configurations: libretro, native, wasm.

Where a game's saved data lives. Return one from `Game::storage()` to
replace the host default (files on desktop, Android, iOS, and libretro, IndexedDB
on web).

Backends live on the game thread. Implementations that do slow work (disk,
network) must hand it to a background thread or an async browser API.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::StorageBackend::poll_load](#api-engine-3a-3aStorageBackend-3a-3apoll-5fload) | <code>fn poll_load(&amp;mut self) -&gt; core::task::poll::Poll&lt;anyhow::Result&lt;engine::StoredEntries&gt;&gt;</code> | Polled until `Ready`; the game is constructed after that. A load error leaves the game running with empty storage and a failed status. |
| [engine::StorageBackend::poll_write](#api-engine-3a-3aStorageBackend-3a-3apoll-5fwrite) | <code>fn poll_write(&amp;mut self) -&gt; core::task::poll::Poll&lt;anyhow::Result&lt;()&gt;&gt;</code> | Polled until `Ready`. On error the engine keeps the changes and retries. |
| [engine::StorageBackend::start_load](#api-engine-3a-3aStorageBackend-3a-3astart-5fload) | <code>fn start_load(&amp;mut self, id: &amp;str) -&gt; anyhow::Result&lt;()&gt;</code> | Begin reading everything saved for `id`, a validated `StorageId`. |
| [engine::StorageBackend::start_write](#api-engine-3a-3aStorageBackend-3a-3astart-5fwrite) | <code>fn start_write(&amp;mut self, changes: engine::StorageChanges) -&gt; anyhow::Result&lt;()&gt;</code> | Begin persisting `changes`, in order. At most one write is in flight. |

<a id="api-engine-3a-3aStorageBackend-3a-3apoll-5fload"></a>

#### `engine::StorageBackend::poll_load`

```rust
fn poll_load(&mut self) -> core::task::poll::Poll<anyhow::Result<engine::StoredEntries>>
```

Polled until `Ready`; the game is constructed after that. A load error
leaves the game running with empty storage and a failed status.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/storage/backend.rs#L26)

<a id="api-engine-3a-3aStorageBackend-3a-3apoll-5fwrite"></a>

#### `engine::StorageBackend::poll_write`

```rust
fn poll_write(&mut self) -> core::task::poll::Poll<anyhow::Result<()>>
```

Polled until `Ready`. On error the engine keeps the changes and retries.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/storage/backend.rs#L32)

<a id="api-engine-3a-3aStorageBackend-3a-3astart-5fload"></a>

#### `engine::StorageBackend::start_load`

```rust
fn start_load(&mut self, id: &str) -> anyhow::Result<()>
```

Begin reading everything saved for `id`, a validated `StorageId`.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/storage/backend.rs#L22)

<a id="api-engine-3a-3aStorageBackend-3a-3astart-5fwrite"></a>

#### `engine::StorageBackend::start_write`

```rust
fn start_write(&mut self, changes: engine::StorageChanges) -> anyhow::Result<()>
```

Begin persisting `changes`, in order. At most one write is in flight.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/storage/backend.rs#L29)



<a id="api-engine-3a-3aStoredEntries"></a>

## API: `engine::StoredEntries`

```rust
struct StoredEntries
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/storage/backend.rs#L37)

Available in the checked configurations: libretro, native, wasm.

Key-value pairs read by a backend at startup.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::StoredEntries::is_empty](#api-engine-3a-3aStoredEntries-3a-3ais-5fempty) | <code>fn is_empty(&amp;self) -&gt; bool</code> | Whether nothing was read. |
| [engine::StoredEntries::iter](#api-engine-3a-3aStoredEntries-3a-3aiter) | <code>fn iter(&amp;self) -&gt; impl core::iter::Iterator&lt;Item = (&amp;str, &amp;[u8])&gt;</code> | Entries in the order they were pushed. |
| [engine::StoredEntries::len](#api-engine-3a-3aStoredEntries-3a-3alen) | <code>fn len(&amp;self) -&gt; usize</code> | Number of entries read. |
| [engine::StoredEntries::new](#api-engine-3a-3aStoredEntries-3a-3anew) | <code>fn new() -&gt; Self</code> | An empty set, for a backend with nothing saved yet. |
| [engine::StoredEntries::push](#api-engine-3a-3aStoredEntries-3a-3apush) | <code>fn push(&amp;mut self, key: impl core::convert::Into&lt;alloc::string::String&gt;, value: impl core::convert::Into&lt;alloc::vec::Vec&lt;u8&gt;&gt;)</code> | Add one saved entry. Entries with invalid keys or oversized values are skipped at install time and reported through `Storage::status`. |

<a id="api-engine-3a-3aStoredEntries-3a-3ais-5fempty"></a>

#### `engine::StoredEntries::is_empty`

```rust
fn is_empty(&self) -> bool
```

Implementation bounds:

```rust
impl engine::StoredEntries
```

Whether nothing was read.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/storage/backend.rs#L59)

<a id="api-engine-3a-3aStoredEntries-3a-3aiter"></a>

#### `engine::StoredEntries::iter`

```rust
fn iter(&self) -> impl core::iter::Iterator<Item = (&str, &[u8])>
```

Implementation bounds:

```rust
impl engine::StoredEntries
```

Entries in the order they were pushed.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/storage/backend.rs#L64)

<a id="api-engine-3a-3aStoredEntries-3a-3alen"></a>

#### `engine::StoredEntries::len`

```rust
fn len(&self) -> usize
```

Implementation bounds:

```rust
impl engine::StoredEntries
```

Number of entries read.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/storage/backend.rs#L54)

<a id="api-engine-3a-3aStoredEntries-3a-3anew"></a>

#### `engine::StoredEntries::new`

```rust
fn new() -> Self
```

Implementation bounds:

```rust
impl engine::StoredEntries
```

An empty set, for a backend with nothing saved yet.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/storage/backend.rs#L43)

<a id="api-engine-3a-3aStoredEntries-3a-3apush"></a>

#### `engine::StoredEntries::push`

```rust
fn push(&mut self, key: impl core::convert::Into<alloc::string::String>, value: impl core::convert::Into<alloc::vec::Vec<u8>>)
```

Implementation bounds:

```rust
impl engine::StoredEntries
```

Add one saved entry. Entries with invalid keys or oversized values are
skipped at install time and reported through `Storage::status`.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/storage/backend.rs#L49)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::StoredEntries
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::StoredEntries
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::StoredEntries
```

[Trait documentation](https://doc.rust-lang.org/stable/core/default/trait.Default.html)

```rust
impl core::default::Default for engine::StoredEntries
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::StoredEntries
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::StoredEntries
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::StoredEntries
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::StoredEntries
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::StoredEntries
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::StoredEntries
```

```rust
impl<Q, K> equivalent::Equivalent<K> for Q where Q: core::cmp::Eq + ?core::marker::Sized, K: core::borrow::Borrow<Q> + ?core::marker::Sized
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



<a id="api-engine-3a-3aStorageChanges"></a>

## API: `engine::StorageChanges`

```rust
struct StorageChanges
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/storage/backend.rs#L95)

Available in the checked configurations: libretro, native, wasm.

The changes a backend should persist in one write, at most one per key.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::StorageChanges::is_empty](#api-engine-3a-3aStorageChanges-3a-3ais-5fempty) | <code>fn is_empty(&amp;self) -&gt; bool</code> | Whether this write has no changes. |
| [engine::StorageChanges::iter](#api-engine-3a-3aStorageChanges-3a-3aiter) | <code>fn iter(&amp;self) -&gt; impl core::iter::Iterator&lt;Item = &amp;engine::StorageChange&gt;</code> | Changes in key order. |
| [engine::StorageChanges::len](#api-engine-3a-3aStorageChanges-3a-3alen) | <code>fn len(&amp;self) -&gt; usize</code> | Number of changes in this write. |

<a id="api-engine-3a-3aStorageChanges-3a-3ais-5fempty"></a>

#### `engine::StorageChanges::is_empty`

```rust
fn is_empty(&self) -> bool
```

Implementation bounds:

```rust
impl engine::StorageChanges
```

Whether this write has no changes.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/storage/backend.rs#L111)

<a id="api-engine-3a-3aStorageChanges-3a-3aiter"></a>

#### `engine::StorageChanges::iter`

```rust
fn iter(&self) -> impl core::iter::Iterator<Item = &engine::StorageChange>
```

Implementation bounds:

```rust
impl engine::StorageChanges
```

Changes in key order.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/storage/backend.rs#L101)

<a id="api-engine-3a-3aStorageChanges-3a-3alen"></a>

#### `engine::StorageChanges::len`

```rust
fn len(&self) -> usize
```

Implementation bounds:

```rust
impl engine::StorageChanges
```

Number of changes in this write.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/storage/backend.rs#L106)

### Engine trait implementations

| Member | Signature | Description |
| --- | --- | --- |
| [engine::StorageChanges::impl::core::iter::IntoIterator::IntoIter](#api-engine-3a-3aStorageChanges-3a-3aimpl-3a-3acore-3a-3aiter-3a-3aIntoIterator-3a-3aIntoIter) | <code>type IntoIter = core::slice::iter::Iter&lt;'a, engine::StorageChange&gt;</code> | Implementation of [core::iter::IntoIterator](https://doc.rust-lang.org/stable/core/iter/trait.IntoIterator.html). |
| [engine::StorageChanges::impl::core::iter::IntoIterator::Item](#api-engine-3a-3aStorageChanges-3a-3aimpl-3a-3acore-3a-3aiter-3a-3aIntoIterator-3a-3aItem) | <code>type Item = &amp;'a engine::StorageChange</code> | Implementation of [core::iter::IntoIterator](https://doc.rust-lang.org/stable/core/iter/trait.IntoIterator.html). |
| [engine::StorageChanges::impl::core::iter::IntoIterator::into_iter](#api-engine-3a-3aStorageChanges-3a-3aimpl-3a-3acore-3a-3aiter-3a-3aIntoIterator-3a-3ainto-5fiter) | <code>fn into_iter(self) -&gt; &lt;Self as core::iter::IntoIterator&gt;::IntoIter</code> | Implementation of [core::iter::IntoIterator](https://doc.rust-lang.org/stable/core/iter/trait.IntoIterator.html). |

<a id="api-engine-3a-3aStorageChanges-3a-3aimpl-3a-3acore-3a-3aiter-3a-3aIntoIterator-3a-3aIntoIter"></a>

#### `engine::StorageChanges::impl::core::iter::IntoIterator::IntoIter`

```rust
type IntoIter = core::slice::iter::Iter<'a, engine::StorageChange>
```

Implementation bounds:

```rust
impl<'a> core::iter::IntoIterator for &'a engine::StorageChanges
```



[Trait documentation: `core::iter::IntoIterator`](https://doc.rust-lang.org/stable/core/iter/trait.IntoIterator.html)

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/storage/backend.rs#L134)

<a id="api-engine-3a-3aStorageChanges-3a-3aimpl-3a-3acore-3a-3aiter-3a-3aIntoIterator-3a-3aItem"></a>

#### `engine::StorageChanges::impl::core::iter::IntoIterator::Item`

```rust
type Item = &'a engine::StorageChange
```

Implementation bounds:

```rust
impl<'a> core::iter::IntoIterator for &'a engine::StorageChanges
```



[Trait documentation: `core::iter::IntoIterator`](https://doc.rust-lang.org/stable/core/iter/trait.IntoIterator.html)

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/storage/backend.rs#L133)

<a id="api-engine-3a-3aStorageChanges-3a-3aimpl-3a-3acore-3a-3aiter-3a-3aIntoIterator-3a-3ainto-5fiter"></a>

#### `engine::StorageChanges::impl::core::iter::IntoIterator::into_iter`

```rust
fn into_iter(self) -> <Self as core::iter::IntoIterator>::IntoIter
```

Implementation bounds:

```rust
impl<'a> core::iter::IntoIterator for &'a engine::StorageChanges
```



[Trait documentation: `core::iter::IntoIterator`](https://doc.rust-lang.org/stable/core/iter/trait.IntoIterator.html)

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/storage/backend.rs#L136)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::StorageChanges
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::StorageChanges
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::StorageChanges
```

[Trait documentation](https://doc.rust-lang.org/stable/core/default/trait.Default.html)

```rust
impl core::default::Default for engine::StorageChanges
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::StorageChanges
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::StorageChanges
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::StorageChanges
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::StorageChanges
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::StorageChanges
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::StorageChanges
```

[Trait documentation](https://doc.rust-lang.org/stable/core/iter/trait.IntoIterator.html)

```rust
impl<'a> core::iter::IntoIterator for &'a engine::StorageChanges
```

```rust
impl<Q, K> equivalent::Equivalent<K> for Q where Q: core::cmp::Eq + ?core::marker::Sized, K: core::borrow::Borrow<Q> + ?core::marker::Sized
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



<a id="api-engine-3a-3aStorageChange"></a>

## API: `engine::StorageChange`

```rust
enum StorageChange
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/storage/backend.rs#L77)

Available in the checked configurations: libretro, native, wasm.

One change to persist.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::StorageChange::Remove](#api-engine-3a-3aStorageChange-3a-3aRemove) | <code>Remove { key: alloc::string::String }</code> | Delete `key`; deleting a missing key must succeed. |
| [engine::StorageChange::Remove::field::key](#api-engine-3a-3aStorageChange-3a-3aRemove-3a-3afield-3a-3akey) | <code>key: alloc::string::String</code> | The key to delete. |
| [engine::StorageChange::Set](#api-engine-3a-3aStorageChange-3a-3aSet) | <code>Set { key: alloc::string::String, value: alloc::sync::Arc&lt;[u8]&gt; }</code> | Save `value` under `key`, replacing any earlier value. |
| [engine::StorageChange::Set::field::key](#api-engine-3a-3aStorageChange-3a-3aSet-3a-3afield-3a-3akey) | <code>key: alloc::string::String</code> | The key to write. It already passed the engine's naming rules, so file backends may use it as a file name. |
| [engine::StorageChange::Set::field::value](#api-engine-3a-3aStorageChange-3a-3aSet-3a-3afield-3a-3avalue) | <code>value: alloc::sync::Arc&lt;[u8]&gt;</code> | The bytes to store. Shared with the engine's in-memory copy, so cloning is cheap; backends must not assume they are the only owner. |
| [engine::StorageChange::key](#api-engine-3a-3aStorageChange-3a-3akey) | <code>fn key(&amp;self) -&gt; &amp;str</code> | The key this change applies to. |

<a id="api-engine-3a-3aStorageChange-3a-3aRemove"></a>

#### `engine::StorageChange::Remove`

```rust
Remove { key: alloc::string::String }
```

Delete `key`; deleting a missing key must succeed.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/storage/backend.rs#L81)

<a id="api-engine-3a-3aStorageChange-3a-3aRemove-3a-3afield-3a-3akey"></a>

#### `engine::StorageChange::Remove::field::key`

```rust
key: alloc::string::String
```

The key to delete.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/storage/backend.rs#L81)

<a id="api-engine-3a-3aStorageChange-3a-3aSet"></a>

#### `engine::StorageChange::Set`

```rust
Set { key: alloc::string::String, value: alloc::sync::Arc<[u8]> }
```

Save `value` under `key`, replacing any earlier value.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/storage/backend.rs#L79)

<a id="api-engine-3a-3aStorageChange-3a-3aSet-3a-3afield-3a-3akey"></a>

#### `engine::StorageChange::Set::field::key`

```rust
key: alloc::string::String
```

The key to write. It already passed the engine's naming rules, so file backends may use it as a file name.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/storage/backend.rs#L79)

<a id="api-engine-3a-3aStorageChange-3a-3aSet-3a-3afield-3a-3avalue"></a>

#### `engine::StorageChange::Set::field::value`

```rust
value: alloc::sync::Arc<[u8]>
```

The bytes to store. Shared with the engine's in-memory copy, so cloning is cheap; backends must not assume they are the only owner.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/storage/backend.rs#L79)

<a id="api-engine-3a-3aStorageChange-3a-3akey"></a>

#### `engine::StorageChange::key`

```rust
fn key(&self) -> &str
```

Implementation bounds:

```rust
impl engine::StorageChange
```

The key this change applies to.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/storage/backend.rs#L86)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::StorageChange
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::StorageChange
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::StorageChange
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::StorageChange
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::StorageChange
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::StorageChange
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::StorageChange
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::StorageChange
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::StorageChange
```

```rust
impl<Q, K> equivalent::Equivalent<K> for Q where Q: core::cmp::Eq + ?core::marker::Sized, K: core::borrow::Borrow<Q> + ?core::marker::Sized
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



<a id="api-engine-3a-3aMemoryStorage"></a>

## API: `engine::MemoryStorage`

```rust
struct MemoryStorage
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/storage/backend.rs#L144)

Available in the checked configurations: libretro, native, wasm.

Keeps data only while the game runs. Useful for tests, demos, and games
that must not write anything to the player's machine.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::MemoryStorage::new](#api-engine-3a-3aMemoryStorage-3a-3anew) | <code>fn new() -&gt; Self</code> | Start with nothing saved. |
| [engine::MemoryStorage::with_entries](#api-engine-3a-3aMemoryStorage-3a-3awith-5fentries) | <code>fn with_entries(entries: impl core::iter::IntoIterator&lt;Item = (alloc::string::String, alloc::vec::Vec&lt;u8&gt;)&gt;) -&gt; Self</code> | Start with these entries already &quot;saved&quot;, for tests. |

<a id="api-engine-3a-3aMemoryStorage-3a-3anew"></a>

#### `engine::MemoryStorage::new`

```rust
fn new() -> Self
```

Implementation bounds:

```rust
impl engine::MemoryStorage
```

Start with nothing saved.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/storage/backend.rs#L150)

<a id="api-engine-3a-3aMemoryStorage-3a-3awith-5fentries"></a>

#### `engine::MemoryStorage::with_entries`

```rust
fn with_entries(entries: impl core::iter::IntoIterator<Item = (alloc::string::String, alloc::vec::Vec<u8>)>) -> Self
```

Implementation bounds:

```rust
impl engine::MemoryStorage
```

Start with these entries already "saved", for tests.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/storage/backend.rs#L155)

### Engine trait implementations

| Member | Signature | Description |
| --- | --- | --- |
| [engine::MemoryStorage::impl::engine::StorageBackend::poll_load](#api-engine-3a-3aMemoryStorage-3a-3aimpl-3a-3aengine-3a-3aStorageBackend-3a-3apoll-5fload) | <code>fn poll_load(&amp;mut self) -&gt; core::task::poll::Poll&lt;anyhow::Result&lt;engine::StoredEntries&gt;&gt;</code> | Implementation of [engine::StorageBackend](/reference/storage-backend/#api-engine-3a-3aStorageBackend). |
| [engine::MemoryStorage::impl::engine::StorageBackend::poll_write](#api-engine-3a-3aMemoryStorage-3a-3aimpl-3a-3aengine-3a-3aStorageBackend-3a-3apoll-5fwrite) | <code>fn poll_write(&amp;mut self) -&gt; core::task::poll::Poll&lt;anyhow::Result&lt;()&gt;&gt;</code> | Implementation of [engine::StorageBackend](/reference/storage-backend/#api-engine-3a-3aStorageBackend). |
| [engine::MemoryStorage::impl::engine::StorageBackend::start_load](#api-engine-3a-3aMemoryStorage-3a-3aimpl-3a-3aengine-3a-3aStorageBackend-3a-3astart-5fload) | <code>fn start_load(&amp;mut self, _id: &amp;str) -&gt; anyhow::Result&lt;()&gt;</code> | Implementation of [engine::StorageBackend](/reference/storage-backend/#api-engine-3a-3aStorageBackend). |
| [engine::MemoryStorage::impl::engine::StorageBackend::start_write](#api-engine-3a-3aMemoryStorage-3a-3aimpl-3a-3aengine-3a-3aStorageBackend-3a-3astart-5fwrite) | <code>fn start_write(&amp;mut self, changes: engine::StorageChanges) -&gt; anyhow::Result&lt;()&gt;</code> | Implementation of [engine::StorageBackend](/reference/storage-backend/#api-engine-3a-3aStorageBackend). |

<a id="api-engine-3a-3aMemoryStorage-3a-3aimpl-3a-3aengine-3a-3aStorageBackend-3a-3apoll-5fload"></a>

#### `engine::MemoryStorage::impl::engine::StorageBackend::poll_load`

```rust
fn poll_load(&mut self) -> core::task::poll::Poll<anyhow::Result<engine::StoredEntries>>
```

Implementation bounds:

```rust
impl engine::StorageBackend for engine::MemoryStorage
```



[Trait documentation: `engine::StorageBackend`](/reference/storage-backend/#api-engine-3a-3aStorageBackend)

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/storage/backend.rs#L167)

<a id="api-engine-3a-3aMemoryStorage-3a-3aimpl-3a-3aengine-3a-3aStorageBackend-3a-3apoll-5fwrite"></a>

#### `engine::MemoryStorage::impl::engine::StorageBackend::poll_write`

```rust
fn poll_write(&mut self) -> core::task::poll::Poll<anyhow::Result<()>>
```

Implementation bounds:

```rust
impl engine::StorageBackend for engine::MemoryStorage
```



[Trait documentation: `engine::StorageBackend`](/reference/storage-backend/#api-engine-3a-3aStorageBackend)

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/storage/backend.rs#L189)

<a id="api-engine-3a-3aMemoryStorage-3a-3aimpl-3a-3aengine-3a-3aStorageBackend-3a-3astart-5fload"></a>

#### `engine::MemoryStorage::impl::engine::StorageBackend::start_load`

```rust
fn start_load(&mut self, _id: &str) -> anyhow::Result<()>
```

Implementation bounds:

```rust
impl engine::StorageBackend for engine::MemoryStorage
```



[Trait documentation: `engine::StorageBackend`](/reference/storage-backend/#api-engine-3a-3aStorageBackend)

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/storage/backend.rs#L163)

<a id="api-engine-3a-3aMemoryStorage-3a-3aimpl-3a-3aengine-3a-3aStorageBackend-3a-3astart-5fwrite"></a>

#### `engine::MemoryStorage::impl::engine::StorageBackend::start_write`

```rust
fn start_write(&mut self, changes: engine::StorageChanges) -> anyhow::Result<()>
```

Implementation bounds:

```rust
impl engine::StorageBackend for engine::MemoryStorage
```



[Trait documentation: `engine::StorageBackend`](/reference/storage-backend/#api-engine-3a-3aStorageBackend)

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/storage/backend.rs#L175)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/default/trait.Default.html)

```rust
impl core::default::Default for engine::MemoryStorage
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::MemoryStorage
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::MemoryStorage
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::MemoryStorage
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::MemoryStorage
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::MemoryStorage
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::MemoryStorage
```

[Trait documentation](/reference/storage-backend/#api-engine-3a-3aStorageBackend)

```rust
impl engine::StorageBackend for engine::MemoryStorage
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



<a id="api-engine-3a-3aFileStorage"></a>

## API: `engine::FileStorage`

```rust
struct FileStorage
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/storage/file.rs#L25)

Available in the checked configurations: libretro, native.

Saves each key as a file under `<root>/<storage id>/`, writing atomically
on a background thread. The native desktop, Android, iOS, and libretro hosts use
it by default;
return one from `Game::storage()` to choose a different root.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::FileStorage::new](#api-engine-3a-3aFileStorage-3a-3anew) | <code>fn new(root: impl core::convert::Into&lt;std::path::PathBuf&gt;) -&gt; Self</code> | Store data in `&lt;root&gt;/&lt;storage id&gt;/`. The directory is created on the first write. |

<a id="api-engine-3a-3aFileStorage-3a-3anew"></a>

#### `engine::FileStorage::new`

```rust
fn new(root: impl core::convert::Into<std::path::PathBuf>) -> Self
```

Implementation bounds:

```rust
impl engine::FileStorage
```

Store data in `<root>/<storage id>/`. The directory is created on the
first write.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/storage/file.rs#L40)

### Engine trait implementations

| Member | Signature | Description |
| --- | --- | --- |
| [engine::FileStorage::impl::engine::StorageBackend::poll_load](#api-engine-3a-3aFileStorage-3a-3aimpl-3a-3aengine-3a-3aStorageBackend-3a-3apoll-5fload) | <code>fn poll_load(&amp;mut self) -&gt; core::task::poll::Poll&lt;anyhow::Result&lt;engine::StoredEntries&gt;&gt;</code> | Implementation of [engine::StorageBackend](/reference/storage-backend/#api-engine-3a-3aStorageBackend). |
| [engine::FileStorage::impl::engine::StorageBackend::poll_write](#api-engine-3a-3aFileStorage-3a-3aimpl-3a-3aengine-3a-3aStorageBackend-3a-3apoll-5fwrite) | <code>fn poll_write(&amp;mut self) -&gt; core::task::poll::Poll&lt;anyhow::Result&lt;()&gt;&gt;</code> | Implementation of [engine::StorageBackend](/reference/storage-backend/#api-engine-3a-3aStorageBackend). |
| [engine::FileStorage::impl::engine::StorageBackend::start_load](#api-engine-3a-3aFileStorage-3a-3aimpl-3a-3aengine-3a-3aStorageBackend-3a-3astart-5fload) | <code>fn start_load(&amp;mut self, id: &amp;str) -&gt; anyhow::Result&lt;()&gt;</code> | Implementation of [engine::StorageBackend](/reference/storage-backend/#api-engine-3a-3aStorageBackend). |
| [engine::FileStorage::impl::engine::StorageBackend::start_write](#api-engine-3a-3aFileStorage-3a-3aimpl-3a-3aengine-3a-3aStorageBackend-3a-3astart-5fwrite) | <code>fn start_write(&amp;mut self, changes: engine::StorageChanges) -&gt; anyhow::Result&lt;()&gt;</code> | Implementation of [engine::StorageBackend](/reference/storage-backend/#api-engine-3a-3aStorageBackend). |

<a id="api-engine-3a-3aFileStorage-3a-3aimpl-3a-3aengine-3a-3aStorageBackend-3a-3apoll-5fload"></a>

#### `engine::FileStorage::impl::engine::StorageBackend::poll_load`

```rust
fn poll_load(&mut self) -> core::task::poll::Poll<anyhow::Result<engine::StoredEntries>>
```

Implementation bounds:

```rust
impl engine::StorageBackend for engine::FileStorage
```



[Trait documentation: `engine::StorageBackend`](/reference/storage-backend/#api-engine-3a-3aStorageBackend)

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/storage/file.rs#L70)

<a id="api-engine-3a-3aFileStorage-3a-3aimpl-3a-3aengine-3a-3aStorageBackend-3a-3apoll-5fwrite"></a>

#### `engine::FileStorage::impl::engine::StorageBackend::poll_write`

```rust
fn poll_write(&mut self) -> core::task::poll::Poll<anyhow::Result<()>>
```

Implementation bounds:

```rust
impl engine::StorageBackend for engine::FileStorage
```



[Trait documentation: `engine::StorageBackend`](/reference/storage-backend/#api-engine-3a-3aStorageBackend)

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/storage/file.rs#L91)

<a id="api-engine-3a-3aFileStorage-3a-3aimpl-3a-3aengine-3a-3aStorageBackend-3a-3astart-5fload"></a>

#### `engine::FileStorage::impl::engine::StorageBackend::start_load`

```rust
fn start_load(&mut self, id: &str) -> anyhow::Result<()>
```

Implementation bounds:

```rust
impl engine::StorageBackend for engine::FileStorage
```



[Trait documentation: `engine::StorageBackend`](/reference/storage-backend/#api-engine-3a-3aStorageBackend)

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/storage/file.rs#L63)

<a id="api-engine-3a-3aFileStorage-3a-3aimpl-3a-3aengine-3a-3aStorageBackend-3a-3astart-5fwrite"></a>

#### `engine::FileStorage::impl::engine::StorageBackend::start_write`

```rust
fn start_write(&mut self, changes: engine::StorageChanges) -> anyhow::Result<()>
```

Implementation bounds:

```rust
impl engine::StorageBackend for engine::FileStorage
```



[Trait documentation: `engine::StorageBackend`](/reference/storage-backend/#api-engine-3a-3aStorageBackend)

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/storage/file.rs#L77)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl !core::marker::Sync for engine::FileStorage
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::FileStorage
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::FileStorage
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::FileStorage
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::FileStorage
```

[Trait documentation](/reference/storage-backend/#api-engine-3a-3aStorageBackend)

```rust
impl engine::StorageBackend for engine::FileStorage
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

[Storage](/reference/storage/) is the game-facing side of every backend. [Saving data](/concepts/saving-data/) describes the host defaults.
