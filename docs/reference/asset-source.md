+++
title = "AssetSource"
+++

`AssetSource` serves a path namespace the game defines. Mount one with `Assets::mount("pack", source)`, then load `pack://...` paths through the ordinary `load_*` calls, probes, listings, and ranged reads. Relative dependencies of a file loaded from a source stay in that source.

The engine reads no archive or compression format. A game that keeps content in zip files, packs, or a format of its own reads the container once (for example with `load_binary`, or from `user://` content the player supplied) and mounts an `AssetSource` over it. Sources run on load threads, and on the browser main thread, so they are `Send + Sync` and each call should be quick: decompress or index up front.

Paths arrive without the `name://` prefix, normalized (`/` separators, no `.` or `..`), with `""` for the source root in `list`. Under `AssetPathCase::Insensitive`, match names case-insensitively. `read_range` defaults to reading the whole file and copying the range out with `slice_range`.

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

<!-- API: engine::AssetSource -->

<!-- API: engine::slice_range -->

## Continue

Related types: [AssetPath](/reference/asset-path/), [Asset queries](/reference/asset-queries/), [Assets](/reference/assets/).
