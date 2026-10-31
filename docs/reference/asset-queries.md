+++
title = "Asset queries"
+++

`Assets::probe(path)` asks whether a file or directory exists and its size; `Assets::list(dir)` lists a directory. Both return handles that become ready like any load, holding an `AssetProbe` or `AssetListing`. They are fresh queries every call, never shared, so `unload` each handle once read. A missing file probes as `None`; a missing directory fails its listing.

`Assets::load_binary_range(path, start..end)` reads part of a file, for formats that keep an index of their contents: read the header, then only the parts you need. A range past the end is shortened; one that starts past the end fails. Requests for the same path and range share a handle.

Entry names keep the case the source stores, which matters under `AssetPathCase::Insensitive`. The web origin and the Android APK cannot list themselves: they answer from `asset-index.txt`, which `scripts/asset_index.sh` writes (Android packaging runs it). Without the index, web probes use HTTP `HEAD` and listings fail.

## Use it

The checked example uses `use engine::prelude::*;`. Functions receiving
`FrameContext`, layers or handles run inside an initialized game callback; the
parameters identify setup supplied by the caller.

<!-- BEGIN COMPILED: reference-asset-queries -->

```rust
/// Finds the definition files in each folder of `chars/`, then reads only
/// the 32-byte header of each sprite file.
pub struct RosterScan {
    listing: Option<Handle<AssetListing>>,
    headers: Vec<BinaryAsset>,
}

impl RosterScan {
    pub fn start(ctx: &mut FrameContext<'_>) -> Self {
        Self {
            listing: Some(ctx.assets.list("user://chars")),
            headers: Vec::new(),
        }
    }

    pub fn poll(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        let Some(listing) = self.listing else {
            return Ok(());
        };
        let names: Vec<String> = match ctx.assets.get(listing)? {
            Some(listing) => listing.directories().map(|dir| dir.name.clone()).collect(),
            None => return Ok(()), // still listing (or failed: see ctx.assets.error)
        };
        for name in names {
            let sprites = format!("user://chars/{name}/{name}.sff");
            self.headers
                .push(ctx.assets.load_binary_range(&sprites, 0..32));
        }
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

Related types: [AssetSource](/reference/asset-source/), [AssetPath](/reference/asset-path/), [BinaryAsset](/reference/binary-asset/).
