+++
title = "AssetSource"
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

<!-- API: engine::AssetSource -->

## Continue

Related types: [AssetPath](@/reference/asset-path.md), [Asset queries](@/reference/asset-queries.md), [Assets](@/reference/assets.md).
