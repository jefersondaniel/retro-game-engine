+++
title = "FileBytes"
[extra]
generated_by = "docs-generator"
+++

`FileBytes` is a whole file as `Assets::take_binary_mapped` hands it over after `load_binary_mapped`. Where the platform can map the file, it is a read-only memory mapping: the system reads the bytes in when the game touches them and can drop them again when memory runs short, so a big file kept for a whole level does not count as the game's memory. Elsewhere it is the buffer the read filled, moved in without a copy. `is_mapped()` says which.

It reads as a `&[u8]`. Cloning shares the bytes, it can move to other threads, and the mapping is released when the last clone drops.

Desktop, iOS, RetroArch, `user://` and an APK asset stored uncompressed map. A compressed APK asset, a source the game mounted without a `read_mapped` of its own, and a browser hand over bytes in memory, so a game that must keep its memory low reads big files in parts there. A mapped file must not change while the game holds it: another program cutting it short makes the next read of the lost part crash the game, and Windows refuses to delete or replace it. Load files the game rewrites with `load_binary`.

## Use it

The example keeps a level's archive for as long as the level runs, and logs when it had to come into memory.

The checked example uses `use engine::prelude::*;`. Functions receiving
`FrameContext`, layers or handles run inside an initialized game callback; the
parameters identify setup supplied by the caller.

<!-- BEGIN COMPILED: reference-file-bytes -->

```rust
/// Keeps a level's archive for as long as the level runs, mapped where the
/// platform can map it. Call `poll` each frame until it returns the bytes.
pub struct LevelArchive {
    loading: BinaryAsset,
    bytes: Option<FileBytes>,
}

impl LevelArchive {
    pub fn load(ctx: &mut FrameContext<'_>, path: &str) -> Self {
        Self {
            loading: ctx.assets.load_binary_mapped(path),
            bytes: None,
        }
    }

    pub fn poll(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<Option<&[u8]>> {
        if self.bytes.is_none() {
            match ctx.assets.binary_status(self.loading)? {
                ResourceStatus::Failed => {
                    let error = ctx.assets.binary_error(self.loading)?;
                    anyhow::bail!("loading archive: {error:?}");
                }
                ResourceStatus::Ready => {}
                _ => return Ok(None),
            }
            let bytes = ctx.assets.take_binary_mapped(self.loading)?;
            if !bytes.is_mapped() {
                // A browser or a compressed APK asset: these bytes are in the
                // game's memory, where ranged reads would have kept them out.
                engine::log::info!("{} bytes of the archive are in memory", bytes.len());
            }
            ctx.assets.unload_binary(self.loading)?;
            self.bytes = Some(bytes);
        }
        Ok(self.bytes.as_deref())
    }
}
```
<!-- END COMPILED: reference-file-bytes -->

<a id="api-engine-3a-3aFileBytes"></a>

## API: `engine::FileBytes`

```rust
struct FileBytes
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/file_bytes.rs#L36)

Available in the checked configurations: libretro, native, wasm.

The bytes of a whole file: a read-only memory mapping where the host
could map it, else a heap buffer.

Cloning shares the bytes; the mapping is released when the last clone
drops. Read them as a `&[u8]` (it derefs to one), and ask
[`is_mapped`](@/reference/file-bytes.md#api-engine-3a-3aFileBytes-3a-3ais-5fmapped) to count what the game really holds.

A mapped file must not change while it is mapped: a file another program
truncates makes the next read of the lost part crash the game on Unix,
and Windows refuses to delete or replace a mapped file while any clone
lives. Map only content that stays as it is; read files the game itself
rewrites with `Assets::load_binary`.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::FileBytes::is_mapped](#api-engine-3a-3aFileBytes-3a-3ais-5fmapped) | <code>fn is_mapped(&amp;self) -&gt; bool</code> | Whether the bytes are a memory mapping rather than heap memory. The browser never maps; see ADR 0098 for each host. |

<a id="api-engine-3a-3aFileBytes-3a-3ais-5fmapped"></a>

#### `engine::FileBytes::is_mapped`

```rust
fn is_mapped(&self) -> bool
```

Implementation bounds:

```rust
impl engine::FileBytes
```

Whether the bytes are a memory mapping rather than heap memory. The
browser never maps; see ADR 0098 for each host.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/file_bytes.rs#L61)

### Engine trait implementations

| Member | Signature | Description |
| --- | --- | --- |
| [engine::FileBytes::impl::core::convert::AsRef&lt;[u8]&gt;::as_ref](#api-engine-3a-3aFileBytes-3a-3aimpl-3a-3acore-3a-3aconvert-3a-3aAsRef-3c-5bu8-5d-3e-3a-3aas-5fref) | <code>fn as_ref(&amp;self) -&gt; &amp;[u8]</code> | Implementation of [core::convert::AsRef](https://doc.rust-lang.org/stable/core/convert/trait.AsRef.html). |
| [engine::FileBytes::impl::core::convert::From&lt;alloc::vec::Vec&lt;u8&gt;&gt;::from](#api-engine-3a-3aFileBytes-3a-3aimpl-3a-3acore-3a-3aconvert-3a-3aFrom-3calloc-3a-3avec-3a-3aVec-3cu8-3e-3e-3a-3afrom) | <code>fn from(bytes: alloc::vec::Vec&lt;u8&gt;) -&gt; Self</code> | Heap bytes, moved in without a copy. |
| [engine::FileBytes::impl::core::default::Default::default](#api-engine-3a-3aFileBytes-3a-3aimpl-3a-3acore-3a-3adefault-3a-3aDefault-3a-3adefault) | <code>fn default() -&gt; Self</code> | No bytes: an empty file, which is never mapped. |
| [engine::FileBytes::impl::core::fmt::Debug::fmt](#api-engine-3a-3aFileBytes-3a-3aimpl-3a-3acore-3a-3afmt-3a-3aDebug-3a-3afmt) | <code>fn fmt(&amp;self, formatter: &amp;mut core::fmt::Formatter&lt;'_&gt;) -&gt; core::fmt::Result</code> | Implementation of [core::fmt::Debug](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html). |
| [engine::FileBytes::impl::core::ops::Deref::Target](#api-engine-3a-3aFileBytes-3a-3aimpl-3a-3acore-3a-3aops-3a-3aDeref-3a-3aTarget) | <code>type Target = [u8]</code> | Implementation of [core::ops::Deref](https://doc.rust-lang.org/stable/core/ops/trait.Deref.html). |
| [engine::FileBytes::impl::core::ops::Deref::deref](#api-engine-3a-3aFileBytes-3a-3aimpl-3a-3acore-3a-3aops-3a-3aDeref-3a-3aderef) | <code>fn deref(&amp;self) -&gt; &amp;[u8]</code> | Implementation of [core::ops::Deref](https://doc.rust-lang.org/stable/core/ops/trait.Deref.html). |

<a id="api-engine-3a-3aFileBytes-3a-3aimpl-3a-3acore-3a-3aconvert-3a-3aAsRef-3c-5bu8-5d-3e-3a-3aas-5fref"></a>

#### `engine::FileBytes::impl::core::convert::AsRef<[u8]>::as_ref`

```rust
fn as_ref(&self) -> &[u8]
```

Implementation bounds:

```rust
impl core::convert::AsRef<[u8]> for engine::FileBytes
```



[Trait documentation: `core::convert::AsRef`](https://doc.rust-lang.org/stable/core/convert/trait.AsRef.html)

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/file_bytes.rs#L102)

<a id="api-engine-3a-3aFileBytes-3a-3aimpl-3a-3acore-3a-3aconvert-3a-3aFrom-3calloc-3a-3avec-3a-3aVec-3cu8-3e-3e-3a-3afrom"></a>

#### `engine::FileBytes::impl::core::convert::From<alloc::vec::Vec<u8>>::from`

```rust
fn from(bytes: alloc::vec::Vec<u8>) -> Self
```

Implementation bounds:

```rust
impl core::convert::From<alloc::vec::Vec<u8>> for engine::FileBytes
```

Heap bytes, moved in without a copy.

[Trait documentation: `core::convert::From`](https://doc.rust-lang.org/stable/core/convert/trait.From.html)

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/file_bytes.rs#L76)

<a id="api-engine-3a-3aFileBytes-3a-3aimpl-3a-3acore-3a-3adefault-3a-3aDefault-3a-3adefault"></a>

#### `engine::FileBytes::impl::core::default::Default::default`

```rust
fn default() -> Self
```

Implementation bounds:

```rust
impl core::default::Default for engine::FileBytes
```

No bytes: an empty file, which is never mapped.

[Trait documentation: `core::default::Default`](https://doc.rust-lang.org/stable/core/default/trait.Default.html)

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/file_bytes.rs#L85)

<a id="api-engine-3a-3aFileBytes-3a-3aimpl-3a-3acore-3a-3afmt-3a-3aDebug-3a-3afmt"></a>

#### `engine::FileBytes::impl::core::fmt::Debug::fmt`

```rust
fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result
```

Implementation bounds:

```rust
impl core::fmt::Debug for engine::FileBytes
```



[Trait documentation: `core::fmt::Debug`](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/file_bytes.rs#L108)

<a id="api-engine-3a-3aFileBytes-3a-3aimpl-3a-3acore-3a-3aops-3a-3aDeref-3a-3aTarget"></a>

#### `engine::FileBytes::impl::core::ops::Deref::Target`

```rust
type Target = [u8]
```

Implementation bounds:

```rust
impl core::ops::Deref for engine::FileBytes
```



[Trait documentation: `core::ops::Deref`](https://doc.rust-lang.org/stable/core/ops/trait.Deref.html)

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/file_bytes.rs#L91)

<a id="api-engine-3a-3aFileBytes-3a-3aimpl-3a-3acore-3a-3aops-3a-3aDeref-3a-3aderef"></a>

#### `engine::FileBytes::impl::core::ops::Deref::deref`

```rust
fn deref(&self) -> &[u8]
```

Implementation bounds:

```rust
impl core::ops::Deref for engine::FileBytes
```



[Trait documentation: `core::ops::Deref`](https://doc.rust-lang.org/stable/core/ops/trait.Deref.html)

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/file_bytes.rs#L93)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl !core::panic::RefUnwindSafe for engine::FileBytes
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl !core::panic::UnwindSafe for engine::FileBytes
```

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::FileBytes
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.AsRef.html)

```rust
impl core::convert::AsRef<[u8]> for engine::FileBytes
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.From.html)

```rust
impl core::convert::From<alloc::vec::Vec<u8>> for engine::FileBytes
```

[Trait documentation](https://doc.rust-lang.org/stable/core/default/trait.Default.html)

```rust
impl core::default::Default for engine::FileBytes
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::FileBytes
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::FileBytes
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::FileBytes
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::FileBytes
```

[Trait documentation](https://doc.rust-lang.org/stable/core/ops/trait.Deref.html)

```rust
impl core::ops::Deref for engine::FileBytes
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

Related types: [BinaryAsset](@/reference/binary-asset.md), [BinaryAssetMapped](@/reference/binary-asset-mapped.md), [BinaryRange](@/reference/binary-range.md), [AssetSource](@/reference/asset-source.md).

[Keeping big files out of memory](@/concepts/assets-loading.md#keeping-big-files-out-of-memory) explains where files map.
