+++
title = "AssetSource"
[extra]
generated_by = "docs-generator"
+++

`AssetSource` serves a path namespace the game defines. Mount one with `Assets::mount("pack", source)`, then load `pack://...` paths through the ordinary `load_*` calls, probes, listings, and ranged reads. Relative dependencies of a file loaded from a source stay in that source.

The engine reads no archive or compression format. A game that keeps content in zip files, packs, or a format of its own reads the container once (for example with `load_binary`, or from `user://` content the player supplied) and mounts an `AssetSource` over it. Sources run on load threads, and on the browser main thread, so they are `Send + Sync` and each call should be quick: decompress or index up front.

Paths arrive without the `name://` prefix, normalized (`/` separators, no `.` or `..`), with `""` for the source root in `list`. Under `AssetPathCase::Insensitive`, match names case-insensitively. `read_range` defaults to reading the whole file and answering with all of it, in a [BinaryRange](@/reference/binary-range.md), so a game can use the rest without another read. Override it when your format can reach those bytes directly: answer with `BinaryRange::new(start, bytes)`, and fail with [AssetRangePastEnd](@/reference/asset-range-past-end.md) for a range starting past the end (`BinaryRange::from_slice` does this for a file in memory).

## Use it

The checked example uses `use engine::prelude::*;`. Functions receiving
`FrameContext`, layers or handles run inside an initialized game callback; the
parameters identify setup supplied by the caller.

<!-- BEGIN COMPILED: reference-asset-source -->

```rust
/// Files the game already holds in memory, for example unpacked from its
/// own archive format at startup.
pub struct MemoryPack {
    files: std::collections::HashMap<String, Vec<u8>>,
}

impl AssetSource for MemoryPack {
    fn read(&self, path: &str) -> anyhow::Result<Vec<u8>> {
        self.files
            .get(path)
            .cloned()
            .ok_or_else(|| anyhow::anyhow!("{path:?} is not in the pack"))
    }

    fn probe(&self, path: &str) -> anyhow::Result<Option<AssetEntry>> {
        Ok(self
            .files
            .get(path)
            .map(|bytes| AssetEntry::file(path, bytes.len() as u64)))
    }

    fn list(&self, _directory: &str) -> anyhow::Result<Vec<AssetEntry>> {
        Ok(self
            .files
            .iter()
            .map(|(name, bytes)| AssetEntry::file(name.clone(), bytes.len() as u64))
            .collect())
    }
}

/// Mount the pack, then load from it like any other path.
pub fn load_from_pack(ctx: &mut FrameContext<'_>, pack: MemoryPack) -> anyhow::Result<Image> {
    ctx.assets.mount("pack", pack)?;
    Ok(ctx.assets.load_image("pack://title.png"))
}
```
<!-- END COMPILED: reference-asset-source -->

<a id="api-engine-3a-3aAssetSource"></a>

## API: `engine::AssetSource`

```rust
trait AssetSource: core::marker::Send + core::marker::Sync + 'static
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/source.rs#L333)

Available in the checked configurations: libretro, native, wasm.

A namespace of readable files: `name://path` once mounted with
`Assets::mount`.

Paths arrive normalized and without the `name://` prefix: `/`-separated,
no `.` or `..`, and `""` for the source's root in `list`. Under
`AssetPathCase::Insensitive` a source should match case-insensitively.
Sources run on load threads (and on the browser main thread), so keep
each call short: decompress or index up front, not per read.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::AssetSource::list](#api-engine-3a-3aAssetSource-3a-3alist) | <code>fn list(&amp;self, path: &amp;str) -&gt; engine::Result&lt;alloc::vec::Vec&lt;engine::AssetEntry&gt;&gt;</code> | The entries directly inside directory `path`. A missing directory is an `AssetNotFound` error. |
| [engine::AssetSource::probe](#api-engine-3a-3aAssetSource-3a-3aprobe) | <code>fn probe(&amp;self, path: &amp;str) -&gt; engine::Result&lt;core::option::Option&lt;engine::AssetEntry&gt;&gt;</code> | The entry at `path`, or `None` when there is nothing there. |
| [engine::AssetSource::read](#api-engine-3a-3aAssetSource-3a-3aread) | <code>fn read(&amp;self, path: &amp;str) -&gt; engine::Result&lt;alloc::vec::Vec&lt;u8&gt;&gt;</code> | The whole file. A missing file is an `AssetNotFound` error. |
| [engine::AssetSource::read_mapped](#api-engine-3a-3aAssetSource-3a-3aread-5fmapped) | <code>fn read_mapped(&amp;self, path: &amp;str) -&gt; engine::Result&lt;engine::FileBytes&gt;</code> | The whole file, as a read-only memory mapping where the source can map it; answers `Assets::load_binary_mapped` (ADR 0098). A missing file is an `AssetNotFound` error. |
| [engine::AssetSource::read_range](#api-engine-3a-3aAssetSource-3a-3aread-5frange) | <code>fn read_range(&amp;self, path: &amp;str, range: core::ops::Range&lt;u64&gt;) -&gt; engine::Result&lt;engine::BinaryRange&gt;</code> | Bytes covering `range` of the file, shortened at its end; answers `Assets::load_binary_range`. The answer may cover more than the range. A range starting past the end is an `AssetRangePastEnd` error, and one starting exactly at the end is empty. |

<a id="api-engine-3a-3aAssetSource-3a-3alist"></a>

#### `engine::AssetSource::list`

```rust
fn list(&self, path: &str) -> engine::Result<alloc::vec::Vec<engine::AssetEntry>>
```

The entries directly inside directory `path`. A missing directory is
an `AssetNotFound` error.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/source.rs#L367)

<a id="api-engine-3a-3aAssetSource-3a-3aprobe"></a>

#### `engine::AssetSource::probe`

```rust
fn probe(&self, path: &str) -> engine::Result<core::option::Option<engine::AssetEntry>>
```

The entry at `path`, or `None` when there is nothing there.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/source.rs#L363)

<a id="api-engine-3a-3aAssetSource-3a-3aread"></a>

#### `engine::AssetSource::read`

```rust
fn read(&self, path: &str) -> engine::Result<alloc::vec::Vec<u8>>
```

The whole file. A missing file is an `AssetNotFound` error.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/source.rs#L335)

<a id="api-engine-3a-3aAssetSource-3a-3aread-5fmapped"></a>

#### `engine::AssetSource::read_mapped`

```rust
fn read_mapped(&self, path: &str) -> engine::Result<engine::FileBytes>
```

The whole file, as a read-only memory mapping where the source can
map it; answers `Assets::load_binary_mapped` (ADR 0098). A missing
file is an `AssetNotFound` error.

The default reads the file with `read` and keeps those bytes on the
heap. A source holding a file that is already in memory, or one
that wraps another source, overrides it to hand over what it has.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/source.rs#L358)

<a id="api-engine-3a-3aAssetSource-3a-3aread-5frange"></a>

#### `engine::AssetSource::read_range`

```rust
fn read_range(&self, path: &str, range: core::ops::Range<u64>) -> engine::Result<engine::BinaryRange>
```

Bytes covering `range` of the file, shortened at its end; answers
`Assets::load_binary_range`. The answer may cover more than the range.
A range starting past the end is an `AssetRangePastEnd` error, and one
starting exactly at the end is empty.

The default reads the whole file and answers with all of it, so a
game can use the rest instead of paying for another whole read.
Override it when the source can read part of a file directly, such as
by seeking.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/source.rs#L346)



## Continue

Related types: [AssetPath](@/reference/asset-path.md), [Asset queries](@/reference/asset-queries.md), [Assets](@/reference/assets.md).
