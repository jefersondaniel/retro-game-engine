+++
title = "AssetSource"
[extra]
generated_by = "docs-generator"
+++

`AssetSource` serves a path namespace the game defines. Mount one with `Assets::mount("pack", source)`, then load `pack://...` paths through the ordinary `load_*` calls, probes, listings, and ranged reads. Relative dependencies without a source prefix stay in that source. An explicit prefix selects its own root.

The engine reads no archive or compression format. A game that keeps content in zip files, packs, or a format of its own reads the container once (for example with `load_binary`, or from `user://` content the player supplied) and mounts an `AssetSource` over it. Sources run on load threads, and on the browser main thread, so they are `Send + Sync` and each call should be quick: decompress or index up front.

Paths arrive without the `name://` prefix, normalized (`/` separators, no `.` or `..`), with `""` for the source root in `list`. Under `AssetPathCase::Insensitive`, match names case-insensitively. `read_range` defaults to reading the whole file and answering with all of it, in a [BinaryRange](@/reference/binary-range.md), so a game can use the rest without another read. Override it when your format can reach those bytes directly: answer with `BinaryRange::new(start, bytes)`, and fail with [AssetRangePastEnd](@/reference/asset-range-past-end.md) for a range starting past the end (`BinaryRange::from_slice` does this for a file in memory).

## Use it

The example uses the default, case-sensitive paths. Give it a map of
normalized file paths and their bytes. Include `title.png` at the root.
For example, with the PNG bytes in `bytes`, call
`load_from_pack(ctx, MemoryPack { files: [("title.png".to_owned(), bytes)].into_iter().collect() })?`.
The returned image can still be loading.

The checked example uses `use engine::prelude::*;`. Functions receiving
`FrameContext`, layers or handles run inside an initialized game callback; the
parameters identify setup supplied by the caller.

<!-- BEGIN COMPILED: reference-asset-source -->

```rust
/// Normalized, case-sensitive paths and their file contents.
/// A directory exists when it contains at least one file.
pub struct MemoryPack {
    pub files: std::collections::HashMap<String, Vec<u8>>,
}

impl AssetSource for MemoryPack {
    fn read(&self, path: &str) -> anyhow::Result<Vec<u8>> {
        self.files
            .get(path)
            .cloned()
            .ok_or_else(|| AssetNotFound::new(path).into())
    }

    fn probe(&self, path: &str) -> anyhow::Result<Option<AssetEntry>> {
        let name = path.rsplit('/').next().unwrap_or(path);
        if let Some(bytes) = self.files.get(path) {
            return Ok(Some(AssetEntry::file(name, bytes.len() as u64)));
        }
        let prefix = format!("{path}/");
        let exists = path.is_empty() || self.files.keys().any(|key| key.starts_with(&prefix));
        Ok(exists.then(|| AssetEntry::directory(name)))
    }

    fn list(&self, directory: &str) -> anyhow::Result<Vec<AssetEntry>> {
        if !self
            .probe(directory)?
            .is_some_and(|entry| entry.is_directory())
        {
            return Err(AssetNotFound::new(directory).into());
        }
        let prefix = if directory.is_empty() {
            String::new()
        } else {
            format!("{directory}/")
        };
        let mut entries = Vec::new();
        let mut folders = std::collections::HashSet::new();
        for (path, bytes) in &self.files {
            let Some(rest) = path.strip_prefix(&prefix) else {
                continue;
            };
            match rest.split_once('/') {
                Some((folder, _)) if folders.insert(folder) => {
                    entries.push(AssetEntry::directory(folder));
                }
                Some(_) => {}
                None => entries.push(AssetEntry::file(rest, bytes.len() as u64)),
            }
        }
        Ok(entries)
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

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/source.rs#L335)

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

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/source.rs#L369)

<a id="api-engine-3a-3aAssetSource-3a-3aprobe"></a>

#### `engine::AssetSource::probe`

```rust
fn probe(&self, path: &str) -> engine::Result<core::option::Option<engine::AssetEntry>>
```

The entry at `path`, or `None` when there is nothing there.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/source.rs#L365)

<a id="api-engine-3a-3aAssetSource-3a-3aread"></a>

#### `engine::AssetSource::read`

```rust
fn read(&self, path: &str) -> engine::Result<alloc::vec::Vec<u8>>
```

The whole file. A missing file is an `AssetNotFound` error.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/source.rs#L337)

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

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/source.rs#L360)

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

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/source.rs#L348)



## Continue

Related types: [AssetPath](@/reference/asset-path.md), [Asset queries](@/reference/asset-queries.md), [Assets](@/reference/assets.md).
