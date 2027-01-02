+++
title = "Asset queries"
[extra]
generated_by = "docs-generator"
+++

`Assets::probe(path)` asks whether a file or directory exists and its size; `Assets::list(dir)` lists a directory. Both return handles that become ready like any load, holding an `AssetProbe` or `AssetListing`. They are fresh queries every call, never shared, so `unload` each handle once read. A missing file probes as `None`; a missing directory fails its listing.

`Assets::load_binary_range(path, start..end)` reads part of a file, for formats that keep an index of their contents: read the header, then only the parts you need. A range that extends beyond the file is shortened. When the file size is known, starting exactly at the end returns no bytes and starting past it fails with [AssetRangePastEnd](@/reference/asset-range-past-end.md). On the web, if the server returns HTTP 416 and the engine cannot determine the file size, even a request starting exactly at the end fails with `AssetRangePastEnd`. Requests for the same path and range share a handle. `take_binary` returns exactly the range; `take_binary_range` returns a [BinaryRange](@/reference/binary-range.md) with everything that was fetched, which can be the whole file. [Reading part of a big file](@/concepts/assets-loading.md#reading-part-of-a-big-file) shows what this costs on each platform.

Entry names keep the case the source stores, which matters under `AssetPathCase::Insensitive`. The web origin and the Android APK cannot list themselves: they answer from `asset-index.txt`, which `cargo rge asset-index <dir>` writes (`cargo rge web` and Android packaging write it for you). Without the index, web probes use HTTP `HEAD` and listings fail.

## Use it

Pass a ready probe to `file_size` to get the reported size in bytes. On the web without an asset index, `file_size` returns `Some(0)` if the HTTP `HEAD` response omits `Content-Length`. Do not reject a file as empty on that result alone.

To find all the level packs instead, start a folder scan and call `poll` each frame while the listing loads.

<!-- BEGIN COMPILED: reference-asset-queries -->

```rust
pub fn file_size(probe: &AssetProbe) -> Option<u64> {
    let entry = probe.entry()?;
    (entry.kind == AssetEntryKind::File).then_some(entry.size)
}

/// Builds a level menu from the packs players put in `user://levels/`:
/// one folder per pack, each with a `level.pak` whose first 64 bytes hold
/// its title and author. Requests those bytes. Some sources read the whole pack.
pub struct LevelMenuScan {
    listing: Option<Handle<AssetListing>>,
    headers: Vec<BinaryAsset>,
}

impl LevelMenuScan {
    pub fn start(ctx: &mut FrameContext<'_>) -> Self {
        Self {
            listing: Some(ctx.assets.list("user://levels")),
            headers: Vec::new(),
        }
    }

    pub fn poll(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        let Some(listing) = self.listing else {
            return Ok(());
        };
        let packs: Vec<String> = match ctx.assets.readiness(listing)? {
            AssetReadiness::Loading => return Ok(()),
            AssetReadiness::Ready(entries) => {
                entries.directories().map(|dir| dir.name.clone()).collect()
            }
            AssetReadiness::Failed(error) if error.is::<AssetNotFound>() => Vec::new(),
            AssetReadiness::Failed(error) => anyhow::bail!("listing levels: {error:#}"),
        };
        for pack in packs {
            let level = format!("user://levels/{pack}/level.pak");
            self.headers
                .push(ctx.assets.load_binary_range(&level, 0..64));
        }
        // Listings are fresh queries: unload each one once it is read.
        ctx.assets.unload(listing)?;
        self.listing = None;
        Ok(())
    }
}
```
<!-- END COMPILED: reference-asset-queries -->

<a id="api-engine-3a-3aAssetProbe"></a>

## API: `engine::AssetProbe`

```rust
struct AssetProbe
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/source.rs#L258)

Available in the checked configurations: libretro, native, wasm.

The answer to `Assets::probe`: the entry at a path, if any.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::AssetProbe::entry](#api-engine-3a-3aAssetProbe-3a-3aentry) | <code>fn entry(&amp;self) -&gt; core::option::Option&lt;&amp;engine::AssetEntry&gt;</code> | What is at the path, with the name as stored. |
| [engine::AssetProbe::exists](#api-engine-3a-3aAssetProbe-3a-3aexists) | <code>fn exists(&amp;self) -&gt; bool</code> | Whether anything is at the path. |
| [engine::AssetProbe::is_directory](#api-engine-3a-3aAssetProbe-3a-3ais-5fdirectory) | <code>fn is_directory(&amp;self) -&gt; bool</code> | Whether a directory is at the path. |
| [engine::AssetProbe::is_file](#api-engine-3a-3aAssetProbe-3a-3ais-5ffile) | <code>fn is_file(&amp;self) -&gt; bool</code> | Whether a file is at the path. |
| [engine::AssetProbe::new](#api-engine-3a-3aAssetProbe-3a-3anew) | <code>fn new(entry: core::option::Option&lt;engine::AssetEntry&gt;) -&gt; Self</code> | Hosts build answers; games read them through `Assets::get`. |
| [engine::AssetProbe::size](#api-engine-3a-3aAssetProbe-3a-3asize) | <code>fn size(&amp;self) -&gt; core::option::Option&lt;u64&gt;</code> | The file size in bytes, or `None` when nothing is there. |

<a id="api-engine-3a-3aAssetProbe-3a-3aentry"></a>

#### `engine::AssetProbe::entry`

```rust
fn entry(&self) -> core::option::Option<&engine::AssetEntry>
```

Implementation bounds:

```rust
impl engine::AssetProbe
```

What is at the path, with the name as stored.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/source.rs#L269)

<a id="api-engine-3a-3aAssetProbe-3a-3aexists"></a>

#### `engine::AssetProbe::exists`

```rust
fn exists(&self) -> bool
```

Implementation bounds:

```rust
impl engine::AssetProbe
```

Whether anything is at the path.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/source.rs#L274)

<a id="api-engine-3a-3aAssetProbe-3a-3ais-5fdirectory"></a>

#### `engine::AssetProbe::is_directory`

```rust
fn is_directory(&self) -> bool
```

Implementation bounds:

```rust
impl engine::AssetProbe
```

Whether a directory is at the path.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/source.rs#L284)

<a id="api-engine-3a-3aAssetProbe-3a-3ais-5ffile"></a>

#### `engine::AssetProbe::is_file`

```rust
fn is_file(&self) -> bool
```

Implementation bounds:

```rust
impl engine::AssetProbe
```

Whether a file is at the path.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/source.rs#L279)

<a id="api-engine-3a-3aAssetProbe-3a-3anew"></a>

#### `engine::AssetProbe::new`

```rust
fn new(entry: core::option::Option<engine::AssetEntry>) -> Self
```

Implementation bounds:

```rust
impl engine::AssetProbe
```

Hosts build answers; games read them through `Assets::get`.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/source.rs#L264)

<a id="api-engine-3a-3aAssetProbe-3a-3asize"></a>

#### `engine::AssetProbe::size`

```rust
fn size(&self) -> core::option::Option<u64>
```

Implementation bounds:

```rust
impl engine::AssetProbe
```

The file size in bytes, or `None` when nothing is there.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/source.rs#L289)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::AssetProbe
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::AssetProbe
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::AssetProbe
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::AssetProbe
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::AssetProbe
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::AssetProbe
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::AssetProbe
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::AssetProbe
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::AssetProbe
```

[Trait documentation](@/reference/asset.md#api-engine-3a-3aAsset)

```rust
impl engine::Asset for engine::AssetProbe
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



<a id="api-engine-3a-3aAssetListing"></a>

## API: `engine::AssetListing`

```rust
struct AssetListing
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/source.rs#L298)

Available in the checked configurations: libretro, native, wasm.

The answer to `Assets::list`: a directory's entries, sorted by name.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::AssetListing::directories](#api-engine-3a-3aAssetListing-3a-3adirectories) | <code>fn directories(&amp;self) -&gt; impl core::iter::Iterator&lt;Item = &amp;engine::AssetEntry&gt;</code> | The subdirectories, sorted by name. |
| [engine::AssetListing::entries](#api-engine-3a-3aAssetListing-3a-3aentries) | <code>fn entries(&amp;self) -&gt; &amp;[engine::AssetEntry]</code> | Every entry, sorted by name. |
| [engine::AssetListing::files](#api-engine-3a-3aAssetListing-3a-3afiles) | <code>fn files(&amp;self) -&gt; impl core::iter::Iterator&lt;Item = &amp;engine::AssetEntry&gt;</code> | The files, sorted by name. |
| [engine::AssetListing::new](#api-engine-3a-3aAssetListing-3a-3anew) | <code>fn new(entries: alloc::vec::Vec&lt;engine::AssetEntry&gt;) -&gt; Self</code> | Hosts build answers; the entries are sorted here. |

<a id="api-engine-3a-3aAssetListing-3a-3adirectories"></a>

#### `engine::AssetListing::directories`

```rust
fn directories(&self) -> impl core::iter::Iterator<Item = &engine::AssetEntry>
```

Implementation bounds:

```rust
impl engine::AssetListing
```

The subdirectories, sorted by name.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/source.rs#L320)

<a id="api-engine-3a-3aAssetListing-3a-3aentries"></a>

#### `engine::AssetListing::entries`

```rust
fn entries(&self) -> &[engine::AssetEntry]
```

Implementation bounds:

```rust
impl engine::AssetListing
```

Every entry, sorted by name.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/source.rs#L310)

<a id="api-engine-3a-3aAssetListing-3a-3afiles"></a>

#### `engine::AssetListing::files`

```rust
fn files(&self) -> impl core::iter::Iterator<Item = &engine::AssetEntry>
```

Implementation bounds:

```rust
impl engine::AssetListing
```

The files, sorted by name.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/source.rs#L315)

<a id="api-engine-3a-3aAssetListing-3a-3anew"></a>

#### `engine::AssetListing::new`

```rust
fn new(entries: alloc::vec::Vec<engine::AssetEntry>) -> Self
```

Implementation bounds:

```rust
impl engine::AssetListing
```

Hosts build answers; the entries are sorted here.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/source.rs#L304)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::AssetListing
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::AssetListing
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::AssetListing
```

[Trait documentation](https://doc.rust-lang.org/stable/core/default/trait.Default.html)

```rust
impl core::default::Default for engine::AssetListing
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::AssetListing
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::AssetListing
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::AssetListing
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::AssetListing
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::AssetListing
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::AssetListing
```

[Trait documentation](@/reference/asset.md#api-engine-3a-3aAsset)

```rust
impl engine::Asset for engine::AssetListing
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



<a id="api-engine-3a-3aAssetEntry"></a>

## API: `engine::AssetEntry`

```rust
struct AssetEntry
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/source.rs#L216)

Available in the checked configurations: libretro, native, wasm.

One file or directory, as a source stores it.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::AssetEntry::directory](#api-engine-3a-3aAssetEntry-3a-3adirectory) | <code>fn directory(name: impl core::convert::Into&lt;alloc::string::String&gt;) -&gt; Self</code> | A directory entry; its size is 0. |
| [engine::AssetEntry::field::kind](#api-engine-3a-3aAssetEntry-3a-3afield-3a-3akind) | <code>kind: engine::AssetEntryKind</code> | File or directory. |
| [engine::AssetEntry::field::name](#api-engine-3a-3aAssetEntry-3a-3afield-3a-3aname) | <code>name: alloc::string::String</code> | The last path component with the case the source stores, which may differ from the request under `AssetPathCase::Insensitive`. |
| [engine::AssetEntry::field::size](#api-engine-3a-3aAssetEntry-3a-3afield-3a-3asize) | <code>size: u64</code> | Size in bytes; 0 for directories. |
| [engine::AssetEntry::file](#api-engine-3a-3aAssetEntry-3a-3afile) | <code>fn file(name: impl core::convert::Into&lt;alloc::string::String&gt;, size: u64) -&gt; Self</code> | A file entry, as sources return from `probe` and `list`. |
| [engine::AssetEntry::is_directory](#api-engine-3a-3aAssetEntry-3a-3ais-5fdirectory) | <code>fn is_directory(&amp;self) -&gt; bool</code> | Whether this is a directory. |
| [engine::AssetEntry::is_file](#api-engine-3a-3aAssetEntry-3a-3ais-5ffile) | <code>fn is_file(&amp;self) -&gt; bool</code> | Whether this is a file. |

<a id="api-engine-3a-3aAssetEntry-3a-3adirectory"></a>

#### `engine::AssetEntry::directory`

```rust
fn directory(name: impl core::convert::Into<alloc::string::String>) -> Self
```

Implementation bounds:

```rust
impl engine::AssetEntry
```

A directory entry; its size is 0.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/source.rs#L237)

<a id="api-engine-3a-3aAssetEntry-3a-3afield-3a-3akind"></a>

#### `engine::AssetEntry::field::kind`

```rust
kind: engine::AssetEntryKind
```

File or directory.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/source.rs#L221)

<a id="api-engine-3a-3aAssetEntry-3a-3afield-3a-3aname"></a>

#### `engine::AssetEntry::field::name`

```rust
name: alloc::string::String
```

The last path component with the case the source stores, which may
differ from the request under `AssetPathCase::Insensitive`.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/source.rs#L219)

<a id="api-engine-3a-3aAssetEntry-3a-3afield-3a-3asize"></a>

#### `engine::AssetEntry::field::size`

```rust
size: u64
```

Size in bytes; 0 for directories.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/source.rs#L223)

<a id="api-engine-3a-3aAssetEntry-3a-3afile"></a>

#### `engine::AssetEntry::file`

```rust
fn file(name: impl core::convert::Into<alloc::string::String>, size: u64) -> Self
```

Implementation bounds:

```rust
impl engine::AssetEntry
```

A file entry, as sources return from `probe` and `list`.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/source.rs#L228)

<a id="api-engine-3a-3aAssetEntry-3a-3ais-5fdirectory"></a>

#### `engine::AssetEntry::is_directory`

```rust
fn is_directory(&self) -> bool
```

Implementation bounds:

```rust
impl engine::AssetEntry
```

Whether this is a directory.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/source.rs#L251)

<a id="api-engine-3a-3aAssetEntry-3a-3ais-5ffile"></a>

#### `engine::AssetEntry::is_file`

```rust
fn is_file(&self) -> bool
```

Implementation bounds:

```rust
impl engine::AssetEntry
```

Whether this is a file.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/source.rs#L246)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::AssetEntry
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::AssetEntry
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::AssetEntry
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::AssetEntry
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::AssetEntry
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::AssetEntry
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::AssetEntry
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::AssetEntry
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::AssetEntry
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



<a id="api-engine-3a-3aAssetEntryKind"></a>

## API: `engine::AssetEntryKind`

```rust
enum AssetEntryKind
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/source.rs#L207)

Available in the checked configurations: libretro, native, wasm.

Whether a directory entry is a file or a directory.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::AssetEntryKind::Directory](#api-engine-3a-3aAssetEntryKind-3a-3aDirectory) | <code>Directory</code> | A directory that `Assets::list` can open. |
| [engine::AssetEntryKind::File](#api-engine-3a-3aAssetEntryKind-3a-3aFile) | <code>File</code> | A readable file. |

<a id="api-engine-3a-3aAssetEntryKind-3a-3aDirectory"></a>

#### `engine::AssetEntryKind::Directory`

```rust
Directory
```

A directory that `Assets::list` can open.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/source.rs#L211)

<a id="api-engine-3a-3aAssetEntryKind-3a-3aFile"></a>

#### `engine::AssetEntryKind::File`

```rust
File
```

A readable file.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/source.rs#L209)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::AssetEntryKind
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::AssetEntryKind
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::AssetEntryKind
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::AssetEntryKind
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Copy.html)

```rust
impl core::marker::Copy for engine::AssetEntryKind
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::AssetEntryKind
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::AssetEntryKind
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::AssetEntryKind
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::AssetEntryKind
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::AssetEntryKind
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

Related types: [AssetSource](@/reference/asset-source.md), [AssetPath](@/reference/asset-path.md), [BinaryAsset](@/reference/binary-asset.md), [BinaryRange](@/reference/binary-range.md).
