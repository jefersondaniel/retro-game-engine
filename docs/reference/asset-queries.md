+++
title = "Asset queries"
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

<!-- API: engine::AssetProbe -->

<!-- API: engine::AssetListing -->

<!-- API: engine::AssetEntry -->

<!-- API: engine::AssetEntryKind -->

## Continue

Related types: [AssetSource](@/reference/asset-source.md), [AssetPath](@/reference/asset-path.md), [BinaryAsset](@/reference/binary-asset.md), [BinaryRange](@/reference/binary-range.md).
