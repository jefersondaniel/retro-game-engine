+++
title = "Storage"
[extra]
generated_by = "docs-generator"
+++

`Storage` is the game's saved data, available as `ctx.storage` in every callback. It maps short string keys to byte values. The host loads everything saved for the game before `Game::new` runs, so reads in the constructor already see the previous session's data.

Reads and writes work on memory and return immediately; they never wait for a disk or the browser. The host writes changes in the background, coalescing repeated `set` calls on the same key, and tries to finish pending writes on normal shutdown where the host allows it. A failed write, timeout or abrupt exit can still lose pending changes. Storage is disabled until [`GameConfig::storage_id`](@/reference/storage-id.md) is set.

## Load And Save

Set a storage id in the configuration and read saved values in `Game::new`. The example stores a high score as four little-endian bytes. An unreadable score starts at zero. Before replacing it, the save helper keeps its bytes under a backup key that sorts first. If either `set` fails, report the error and let the player carry on.

<!-- BEGIN COMPILED: storage-config -->

```rust
pub struct SavingGame {
    pub high_score: u32,
}

impl Game for SavingGame {
    fn config() -> GameConfig {
        GameConfig {
            title: "Space Dodge",
            // Choose once and never change it: a new id starts with empty storage.
            storage_id: StorageId::new("com.example.space-dodge"),
            ..GameConfig::default()
        }
    }

    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        if let StorageStatus::Failed(reason) = ctx.storage.status() {
            anyhow::bail!("could not load saved scores: {reason}");
        }
        let high_score = match ctx.storage.get("high_score") {
            None => 0,
            Some(bytes) => match bytes.try_into() {
                Ok(score) => u32::from_le_bytes(score),
                Err(_) => {
                    engine::log::warn!("Unreadable high score. Starting at zero.");
                    0
                }
            },
        };
        Ok(Self { high_score })
    }

    fn frame(&mut self, _ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        Ok(())
    }
}
```
<!-- END COMPILED: storage-config -->

`set` returns an error and changes nothing when storage is disabled, the key breaks the naming rules, or a [size limit](@/reference/storage-limits.md) would be exceeded. `flush` asks the host to write pending changes as soon as possible and returns a request immediately. Check `flush_status(request)` on later frames before reporting that a checkpoint was saved.

<!-- BEGIN COMPILED: storage-save -->

```rust
pub fn save_high_score(storage: &mut Storage, score: u32) -> Result<StorageFlush, StorageError> {
    if let Some(old) = storage.get("high_score").filter(|bytes| bytes.len() != 4) {
        storage.set("backup-high_score", old.to_vec())?;
    }
    storage.set("high_score", score.to_le_bytes())?;
    // Keep the returned request and check flush_status on later frames.
    Ok(storage.flush())
}
```
<!-- END COMPILED: storage-save -->

## Report Save Problems

A failed write never loses data in memory; the engine keeps the change and retries. `status` tells the game whether it should show a saving indicator or warn the player.

<!-- BEGIN COMPILED: storage-status -->

```rust
pub fn save_indicator(storage: &Storage) -> &'static str {
    match storage.status() {
        StorageStatus::Saved => "",
        StorageStatus::Saving => "Saving...",
        StorageStatus::Failed(_) => "Progress could not be saved",
    }
}
```
<!-- END COMPILED: storage-status -->

`status` covers the whole store, so an older failure keeps it `Failed` until some write succeeds. To tell the player how one save went, keep the request `flush` returns and ask `flush_status`, which allocates nothing and can be asked every frame: it is `Saving` until a write holding everything set before the request succeeds (`Saved`) or fails (`Failed`, until a retry succeeds).

<!-- BEGIN COMPILED: storage-flush-status -->

```rust
/// A settings screen's Save: the message follows this save alone, so an
/// older failure that a later write fixes doesn't show here.
pub struct SaveMessage {
    pub flush: Option<StorageFlush>,
}

impl SaveMessage {
    pub fn save(&mut self, storage: &mut Storage, settings: &[u8]) {
        self.flush = match storage.set("settings", settings) {
            Ok(()) => Some(storage.flush()),
            // Nothing was kept: no request to wait for.
            Err(_) => None,
        };
    }

    pub fn text(&self, storage: &Storage) -> &'static str {
        let Some(flush) = self.flush else {
            return "Settings not saved";
        };
        match storage.flush_status(flush) {
            StorageFlushStatus::Saving => "Saving...",
            StorageFlushStatus::Saved => "Settings saved",
            StorageFlushStatus::Failed => "Settings not saved",
        }
    }
}
```
<!-- END COMPILED: storage-flush-status -->

<a id="api-engine-3a-3aStorage"></a>

## API: `engine::Storage`

```rust
struct Storage
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/storage.rs#L120)

Available in the checked configurations: libretro, native, wasm.

Saved game data for one game, available as `ctx.storage`.

Reads and writes use memory and return immediately. The host writes
changes in the background. Normal shutdown can attempt a final write,
which may fail or time out. `flush` requests an early write. Use
`flush_status` to check that request and `status` for the whole store.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::Storage::contains_key](#api-engine-3a-3aStorage-3a-3acontains-5fkey) | <code>fn contains_key(&amp;self, key: &amp;str) -&gt; bool</code> | Whether `key` has a value. |
| [engine::Storage::flush](#api-engine-3a-3aStorage-3a-3aflush) | <code>fn flush(&amp;mut self) -&gt; engine::StorageFlush</code> | Ask the host to write pending changes now, skipping any retry delay after a failure. The returned request tells `flush_status` when everything set before it is saved, or that writing it failed; keep it only to report that outcome, for example as a &quot;Saved&quot; message. |
| [engine::Storage::flush_status](#api-engine-3a-3aStorage-3a-3aflush-5fstatus) | <code>fn flush_status(&amp;self, flush: engine::StorageFlush) -&gt; engine::StorageFlushStatus</code> | Whether everything set before `flush` was requested is saved, still saving, or failed to save. Later changes don't hold it back. A failed write is retried, and the request turns `Saved` once a retry succeeds. |
| [engine::Storage::get](#api-engine-3a-3aStorage-3a-3aget) | <code>fn get(&amp;self, key: &amp;str) -&gt; core::option::Option&lt;&amp;[u8]&gt;</code> | The saved bytes for `key`, including values set this session. |
| [engine::Storage::is_enabled](#api-engine-3a-3aStorage-3a-3ais-5fenabled) | <code>fn is_enabled(&amp;self) -&gt; bool</code> | Whether `GameConfig::storage_id` is set, so data can be saved. |
| [engine::Storage::keys](#api-engine-3a-3aStorage-3a-3akeys) | <code>fn keys(&amp;self) -&gt; impl core::iter::Iterator&lt;Item = &amp;str&gt;</code> | Saved keys in sorted order. |
| [engine::Storage::remove](#api-engine-3a-3aStorage-3a-3aremove) | <code>fn remove(&amp;mut self, key: &amp;str) -&gt; core::result::Result&lt;(), engine::StorageError&gt;</code> | Delete `key`. Removing a missing key is a no-op. |
| [engine::Storage::set](#api-engine-3a-3aStorage-3a-3aset) | <code>fn set(&amp;mut self, key: &amp;str, value: impl core::convert::Into&lt;alloc::vec::Vec&lt;u8&gt;&gt;) -&gt; core::result::Result&lt;(), engine::StorageError&gt;</code> | Store `value` under `key`. Fails if storage is disabled, the key is invalid, or a size limit would be exceeded; nothing changes then. Setting the same bytes again is a no-op and schedules no write. |
| [engine::Storage::status](#api-engine-3a-3aStorage-3a-3astatus) | <code>fn status(&amp;self) -&gt; engine::StorageStatus</code> | Whether changes are saved, still saving, or failed to save. |

<a id="api-engine-3a-3aStorage-3a-3acontains-5fkey"></a>

#### `engine::Storage::contains_key`

```rust
fn contains_key(&self, key: &str) -> bool
```

Implementation bounds:

```rust
impl engine::Storage
```

Whether `key` has a value.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/storage.rs#L140)

<a id="api-engine-3a-3aStorage-3a-3aflush"></a>

#### `engine::Storage::flush`

```rust
fn flush(&mut self) -> engine::StorageFlush
```

Implementation bounds:

```rust
impl engine::Storage
```

Ask the host to write pending changes now, skipping any retry delay
after a failure. The returned request tells `flush_status` when
everything set before it is saved, or that writing it failed; keep it
only to report that outcome, for example as a "Saved" message.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/storage.rs#L195)

<a id="api-engine-3a-3aStorage-3a-3aflush-5fstatus"></a>

#### `engine::Storage::flush_status`

```rust
fn flush_status(&self, flush: engine::StorageFlush) -> engine::StorageFlushStatus
```

Implementation bounds:

```rust
impl engine::Storage
```

Whether everything set before `flush` was requested is saved, still
saving, or failed to save. Later changes don't hold it back. A failed
write is retried, and the request turns `Saved` once a retry succeeds.

Unlike `status`, a failure from before the request doesn't count: the
request is `Failed` only once a write holding its changes failed, or
when nothing can be written at all (storage disabled, or saved data
that never loaded). It doesn't allocate, so it can be asked every
frame; `status` gives the reason for a failure.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/storage.rs#L210)

<a id="api-engine-3a-3aStorage-3a-3aget"></a>

#### `engine::Storage::get`

```rust
fn get(&self, key: &str) -> core::option::Option<&[u8]>
```

Implementation bounds:

```rust
impl engine::Storage
```

The saved bytes for `key`, including values set this session.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/storage.rs#L135)

<a id="api-engine-3a-3aStorage-3a-3ais-5fenabled"></a>

#### `engine::Storage::is_enabled`

```rust
fn is_enabled(&self) -> bool
```

Implementation bounds:

```rust
impl engine::Storage
```

Whether `GameConfig::storage_id` is set, so data can be saved.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/storage.rs#L229)

<a id="api-engine-3a-3aStorage-3a-3akeys"></a>

#### `engine::Storage::keys`

```rust
fn keys(&self) -> impl core::iter::Iterator<Item = &str>
```

Implementation bounds:

```rust
impl engine::Storage
```

Saved keys in sorted order.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/storage.rs#L145)

<a id="api-engine-3a-3aStorage-3a-3aremove"></a>

#### `engine::Storage::remove`

```rust
fn remove(&mut self, key: &str) -> core::result::Result<(), engine::StorageError>
```

Implementation bounds:

```rust
impl engine::Storage
```

Delete `key`. Removing a missing key is a no-op.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/storage.rs#L181)

<a id="api-engine-3a-3aStorage-3a-3aset"></a>

#### `engine::Storage::set`

```rust
fn set(&mut self, key: &str, value: impl core::convert::Into<alloc::vec::Vec<u8>>) -> core::result::Result<(), engine::StorageError>
```

Implementation bounds:

```rust
impl engine::Storage
```

Store `value` under `key`. Fails if storage is disabled, the key is
invalid, or a size limit would be exceeded; nothing changes then.
Setting the same bytes again is a no-op and schedules no write.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/storage.rs#L152)

<a id="api-engine-3a-3aStorage-3a-3astatus"></a>

#### `engine::Storage::status`

```rust
fn status(&self) -> engine::StorageStatus
```

Implementation bounds:

```rust
impl engine::Storage
```

Whether changes are saved, still saving, or failed to save.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/storage.rs#L218)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/default/trait.Default.html)

```rust
impl core::default::Default for engine::Storage
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::Storage
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::Storage
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::Storage
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::Storage
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::Storage
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::Storage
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



<a id="api-engine-3a-3aStorageFlush"></a>

## API: `engine::StorageFlush`

```rust
struct StorageFlush
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/storage/flush.rs#L33)

Available in the checked configurations: libretro, native, wasm.

One `Storage::flush` request, to pass to `Storage::flush_status`.

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::StorageFlush
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::StorageFlush
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Ord.html)

```rust
impl core::cmp::Ord for engine::StorageFlush
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::StorageFlush
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialOrd.html)

```rust
impl core::cmp::PartialOrd for engine::StorageFlush
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::StorageFlush
```

[Trait documentation](https://doc.rust-lang.org/stable/core/hash/trait.Hash.html)

```rust
impl core::hash::Hash for engine::StorageFlush
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::StorageFlush
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::StorageFlush
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::StorageFlush
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::StorageFlush
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::StorageFlush
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::StorageFlush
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



<a id="api-engine-3a-3aStorageFlushStatus"></a>

## API: `engine::StorageFlushStatus`

```rust
enum StorageFlushStatus
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/storage/flush.rs#L37)

Available in the checked configurations: libretro, native, wasm.

What one `flush` request has come to.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::StorageFlushStatus::Failed](#api-engine-3a-3aStorageFlushStatus-3a-3aFailed) | <code>Failed</code> | A write holding its changes failed, or nothing can be written. The data stays in memory and writes are retried; it turns `Saved` once a retry succeeds. `Storage::status` gives the reason. |
| [engine::StorageFlushStatus::Saved](#api-engine-3a-3aStorageFlushStatus-3a-3aSaved) | <code>Saved</code> | Everything set before the request is persisted. |
| [engine::StorageFlushStatus::Saving](#api-engine-3a-3aStorageFlushStatus-3a-3aSaving) | <code>Saving</code> | Its changes are waiting to be written or being written. |

<a id="api-engine-3a-3aStorageFlushStatus-3a-3aFailed"></a>

#### `engine::StorageFlushStatus::Failed`

```rust
Failed
```

A write holding its changes failed, or nothing can be written. The
data stays in memory and writes are retried; it turns `Saved` once a
retry succeeds. `Storage::status` gives the reason.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/storage/flush.rs#L45)

<a id="api-engine-3a-3aStorageFlushStatus-3a-3aSaved"></a>

#### `engine::StorageFlushStatus::Saved`

```rust
Saved
```

Everything set before the request is persisted.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/storage/flush.rs#L41)

<a id="api-engine-3a-3aStorageFlushStatus-3a-3aSaving"></a>

#### `engine::StorageFlushStatus::Saving`

```rust
Saving
```

Its changes are waiting to be written or being written.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/storage/flush.rs#L39)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::StorageFlushStatus
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::StorageFlushStatus
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::StorageFlushStatus
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::StorageFlushStatus
```

[Trait documentation](https://doc.rust-lang.org/stable/core/hash/trait.Hash.html)

```rust
impl core::hash::Hash for engine::StorageFlushStatus
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::StorageFlushStatus
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::StorageFlushStatus
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::StorageFlushStatus
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::StorageFlushStatus
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::StorageFlushStatus
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::StorageFlushStatus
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



<a id="api-engine-3a-3aStorageStatus"></a>

## API: `engine::StorageStatus`

```rust
enum StorageStatus
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/storage.rs#L81)

Available in the checked configurations: libretro, native, wasm.

Whether everything set so far has been written by the backend.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::StorageStatus::Failed](#api-engine-3a-3aStorageStatus-3a-3aFailed) | <code>Failed(alloc::string::String)</code> | The last load or write failed. Data stays in memory and writes are retried; the status returns to `Saved` after a successful write. |
| [engine::StorageStatus::Failed::field::0](#api-engine-3a-3aStorageStatus-3a-3aFailed-3a-3afield-3a-3a0) | <code>0: alloc::string::String</code> | Human-readable reason for the last failed load or write, suitable for logs; show players a game-specific message instead. |
| [engine::StorageStatus::Saved](#api-engine-3a-3aStorageStatus-3a-3aSaved) | <code>Saved</code> | All changes are persisted (or there were none). |
| [engine::StorageStatus::Saving](#api-engine-3a-3aStorageStatus-3a-3aSaving) | <code>Saving</code> | Changes are waiting to be written or being written. |

<a id="api-engine-3a-3aStorageStatus-3a-3aFailed"></a>

#### `engine::StorageStatus::Failed`

```rust
Failed(alloc::string::String)
```

The last load or write failed. Data stays in memory and writes are
retried; the status returns to `Saved` after a successful write.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/storage.rs#L88)

<a id="api-engine-3a-3aStorageStatus-3a-3aFailed-3a-3afield-3a-3a0"></a>

#### `engine::StorageStatus::Failed::field::0`

```rust
0: alloc::string::String
```

Human-readable reason for the last failed load or write, suitable for logs; show players a game-specific message instead.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/storage.rs#L88)

<a id="api-engine-3a-3aStorageStatus-3a-3aSaved"></a>

#### `engine::StorageStatus::Saved`

```rust
Saved
```

All changes are persisted (or there were none).

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/storage.rs#L83)

<a id="api-engine-3a-3aStorageStatus-3a-3aSaving"></a>

#### `engine::StorageStatus::Saving`

```rust
Saving
```

Changes are waiting to be written or being written.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/storage.rs#L85)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::StorageStatus
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::StorageStatus
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::StorageStatus
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::StorageStatus
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::StorageStatus
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::StorageStatus
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::StorageStatus
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::StorageStatus
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::StorageStatus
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



<a id="api-engine-3a-3aStorageError"></a>

## API: `engine::StorageError`

```rust
enum StorageError
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/storage.rs#L93)

Available in the checked configurations: libretro, native, wasm.

Why a storage call or startup was rejected. Rejected calls change nothing.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::StorageError::Disabled](#api-engine-3a-3aStorageError-3a-3aDisabled) | <code>Disabled</code> | `GameConfig::storage_id` is unset. |
| [engine::StorageError::InvalidId](#api-engine-3a-3aStorageError-3a-3aInvalidId) | <code>InvalidId { id: alloc::string::String }</code> | `GameConfig::storage_id` breaks the naming rules; the game fails to start. |
| [engine::StorageError::InvalidId::field::id](#api-engine-3a-3aStorageError-3a-3aInvalidId-3a-3afield-3a-3aid) | <code>id: alloc::string::String</code> | The rejected `GameConfig::storage_id` text. |
| [engine::StorageError::InvalidKey](#api-engine-3a-3aStorageError-3a-3aInvalidKey) | <code>InvalidKey { key: alloc::string::String }</code> | The key breaks the naming rules or is longer than `MAX_STORAGE_KEY_LEN`. |
| [engine::StorageError::InvalidKey::field::key](#api-engine-3a-3aStorageError-3a-3aInvalidKey-3a-3afield-3a-3akey) | <code>key: alloc::string::String</code> | The rejected key. |
| [engine::StorageError::StorageFull](#api-engine-3a-3aStorageError-3a-3aStorageFull) | <code>StorageFull { key: alloc::string::String, total: usize }</code> | Storing the value would exceed `MAX_STORAGE_TOTAL_BYTES`. |
| [engine::StorageError::StorageFull::field::key](#api-engine-3a-3aStorageError-3a-3aStorageFull-3a-3afield-3a-3akey) | <code>key: alloc::string::String</code> | The key whose value was rejected. |
| [engine::StorageError::StorageFull::field::total](#api-engine-3a-3aStorageError-3a-3aStorageFull-3a-3afield-3a-3atotal) | <code>total: usize</code> | Total bytes all values would use if the change were accepted. |
| [engine::StorageError::ValueTooLarge](#api-engine-3a-3aStorageError-3a-3aValueTooLarge) | <code>ValueTooLarge { key: alloc::string::String, len: usize }</code> | The value is larger than `MAX_STORAGE_VALUE_BYTES`. |
| [engine::StorageError::ValueTooLarge::field::key](#api-engine-3a-3aStorageError-3a-3aValueTooLarge-3a-3afield-3a-3akey) | <code>key: alloc::string::String</code> | The key whose value was rejected. |
| [engine::StorageError::ValueTooLarge::field::len](#api-engine-3a-3aStorageError-3a-3aValueTooLarge-3a-3afield-3a-3alen) | <code>len: usize</code> | Size of the rejected value in bytes. |

<a id="api-engine-3a-3aStorageError-3a-3aDisabled"></a>

#### `engine::StorageError::Disabled`

```rust
Disabled
```

`GameConfig::storage_id` is unset.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/storage.rs#L96)

<a id="api-engine-3a-3aStorageError-3a-3aInvalidId"></a>

#### `engine::StorageError::InvalidId`

```rust
InvalidId { id: alloc::string::String }
```

`GameConfig::storage_id` breaks the naming rules; the game fails to start.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/storage.rs#L99)

<a id="api-engine-3a-3aStorageError-3a-3aInvalidId-3a-3afield-3a-3aid"></a>

#### `engine::StorageError::InvalidId::field::id`

```rust
id: alloc::string::String
```

The rejected `GameConfig::storage_id` text.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/storage.rs#L99)

<a id="api-engine-3a-3aStorageError-3a-3aInvalidKey"></a>

#### `engine::StorageError::InvalidKey`

```rust
InvalidKey { key: alloc::string::String }
```

The key breaks the naming rules or is longer than `MAX_STORAGE_KEY_LEN`.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/storage.rs#L102)

<a id="api-engine-3a-3aStorageError-3a-3aInvalidKey-3a-3afield-3a-3akey"></a>

#### `engine::StorageError::InvalidKey::field::key`

```rust
key: alloc::string::String
```

The rejected key.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/storage.rs#L102)

<a id="api-engine-3a-3aStorageError-3a-3aStorageFull"></a>

#### `engine::StorageError::StorageFull`

```rust
StorageFull { key: alloc::string::String, total: usize }
```

Storing the value would exceed `MAX_STORAGE_TOTAL_BYTES`.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/storage.rs#L110)

<a id="api-engine-3a-3aStorageError-3a-3aStorageFull-3a-3afield-3a-3akey"></a>

#### `engine::StorageError::StorageFull::field::key`

```rust
key: alloc::string::String
```

The key whose value was rejected.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/storage.rs#L110)

<a id="api-engine-3a-3aStorageError-3a-3aStorageFull-3a-3afield-3a-3atotal"></a>

#### `engine::StorageError::StorageFull::field::total`

```rust
total: usize
```

Total bytes all values would use if the change were accepted.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/storage.rs#L110)

<a id="api-engine-3a-3aStorageError-3a-3aValueTooLarge"></a>

#### `engine::StorageError::ValueTooLarge`

```rust
ValueTooLarge { key: alloc::string::String, len: usize }
```

The value is larger than `MAX_STORAGE_VALUE_BYTES`.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/storage.rs#L107)

<a id="api-engine-3a-3aStorageError-3a-3aValueTooLarge-3a-3afield-3a-3akey"></a>

#### `engine::StorageError::ValueTooLarge::field::key`

```rust
key: alloc::string::String
```

The key whose value was rejected.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/storage.rs#L107)

<a id="api-engine-3a-3aStorageError-3a-3aValueTooLarge-3a-3afield-3a-3alen"></a>

#### `engine::StorageError::ValueTooLarge::field::len`

```rust
len: usize
```

Size of the rejected value in bytes.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/storage.rs#L107)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::StorageError
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::StorageError
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::StorageError
```

[Trait documentation](https://doc.rust-lang.org/stable/core/error/trait.Error.html)

```rust
impl core::error::Error for engine::StorageError
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::StorageError
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Display.html)

```rust
impl core::fmt::Display for engine::StorageError
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::StorageError
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::StorageError
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::StorageError
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::StorageError
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::StorageError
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

[Trait documentation](https://doc.rust-lang.org/stable/alloc/borrow/trait.ToOwned.html)

```rust
impl<T> alloc::borrow::ToOwned for T where T: core::clone::Clone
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

[StorageId](@/reference/storage-id.md) names the saved data, [Storage limits](@/reference/storage-limits.md) lists the size limits, and [StorageBackend](@/reference/storage-backend.md) replaces where data is kept. [Saving data](@/concepts/saving-data.md) explains where each host stores it.

For a complete example, [keep a game's best time](@/tutorials/finish-the-game.md#keep-the-best-time).
The game checks each save request, shows a failure and can show a later confirmation after a retry.
