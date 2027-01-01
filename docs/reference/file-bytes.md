+++
title = "FileBytes"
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

<!-- API: engine::FileBytes -->

## Continue

Related types: [BinaryAsset](@/reference/binary-asset.md), [BinaryAssetMapped](@/reference/binary-asset-mapped.md), [BinaryRange](@/reference/binary-range.md), [AssetSource](@/reference/asset-source.md).

[Keeping big files out of memory](@/concepts/assets-loading.md#keeping-big-files-out-of-memory) explains where files map.
