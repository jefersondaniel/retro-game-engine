+++
title = "StorageId"
[extra]
generated_by = "docs-generator"
+++

`StorageId` keeps one game's saved data apart from every other game's on the same machine or browser origin. Set it once in `GameConfig::storage_id` and never change it: a new id starts with empty storage. A reverse-domain name such as `com.example.space-dodge` avoids collisions.

The id uses 1–128 letters, digits, `.`, `-`, and `_`, starts with a letter or digit, and is not a reserved device name such as `con`. These rules let file backends use it as a directory name on every operating system. An invalid id fails startup with `StorageError::InvalidId`; the default, `StorageId::unset()`, disables storage.

## Name Your Saved Data

`StorageId::new` is a `const fn`, so the id can be a constant shared by the configuration and tools.

<!-- BEGIN COMPILED: storage-id -->

```rust
pub const STORAGE_ID: StorageId = StorageId::new("com.example.space-dodge");
```
<!-- END COMPILED: storage-id -->

<a id="api-engine-3a-3aStorageId"></a>

## API: `engine::StorageId`

```rust
struct StorageId
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/storage.rs#L44)

Available in the checked configurations: libretro, native, wasm.

Stable identity that keeps one game's saved data apart from others, set in
`GameConfig::storage_id`. Choose it once and never change it; a new id
starts with empty storage. The default is unset, which disables storage.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::StorageId::as_str](#api-engine-3a-3aStorageId-3a-3aas-5fstr) | <code>const fn as_str(self) -&gt; core::option::Option&lt;&amp;'static str&gt;</code> | The id text, or `None` when unset. |
| [engine::StorageId::new](#api-engine-3a-3aStorageId-3a-3anew) | <code>const fn new(id: &amp;'static str) -&gt; Self</code> | `id` uses letters, digits, `.`, `-`, and `_`, starts with a letter or digit, and is at most 128 bytes, for example `&quot;com.example.space-dodge&quot;`. It is validated when the game starts. |
| [engine::StorageId::unset](#api-engine-3a-3aStorageId-3a-3aunset) | <code>const fn unset() -&gt; Self</code> | No id: storage is disabled and `Storage::set` returns `StorageError::Disabled`. This is the `GameConfig` default. |

<a id="api-engine-3a-3aStorageId-3a-3aas-5fstr"></a>

#### `engine::StorageId::as_str`

```rust
const fn as_str(self) -> core::option::Option<&'static str>
```

Implementation bounds:

```rust
impl engine::StorageId
```

The id text, or `None` when unset.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/storage.rs#L61)

<a id="api-engine-3a-3aStorageId-3a-3anew"></a>

#### `engine::StorageId::new`

```rust
const fn new(id: &'static str) -> Self
```

Implementation bounds:

```rust
impl engine::StorageId
```

`id` uses letters, digits, `.`, `-`, and `_`, starts with a letter or
digit, and is at most 128 bytes, for example `"com.example.space-dodge"`.
It is validated when the game starts.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/storage.rs#L50)

<a id="api-engine-3a-3aStorageId-3a-3aunset"></a>

#### `engine::StorageId::unset`

```rust
const fn unset() -> Self
```

Implementation bounds:

```rust
impl engine::StorageId
```

No id: storage is disabled and `Storage::set` returns
`StorageError::Disabled`. This is the `GameConfig` default.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/storage.rs#L56)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::StorageId
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::StorageId
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::StorageId
```

[Trait documentation](https://doc.rust-lang.org/stable/core/default/trait.Default.html)

```rust
impl core::default::Default for engine::StorageId
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::StorageId
```

[Trait documentation](https://doc.rust-lang.org/stable/core/hash/trait.Hash.html)

```rust
impl core::hash::Hash for engine::StorageId
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::StorageId
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::StorageId
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::StorageId
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::StorageId
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::StorageId
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::StorageId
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



## Continue

[Storage](/reference/storage/) reads and writes the data. [GameConfig](/reference/game-config/) holds the id.
