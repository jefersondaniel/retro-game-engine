+++
title = "AssetSourceUnavailable"
+++

`AssetSourceUnavailable` is the error of an `app://` load on a host that has no program files. Libretro and the experimental Vita host have no `app://` source. The error says nothing about the file: no `app://` file can load there. That tells a host that can't have the file apart from a deployment that forgot it, which fails with [AssetNotFound](@/reference/asset-not-found.md).

A failed handle holds it in place of `AssetLoadFailed`, with `path` as the game wrote it, `app://` included, and `source_name` without `://`. Recognize it by downcasting: `error.is::<AssetSourceUnavailable>()`. `user://` on a host without player content keeps failing with `AssetNotFound`.

## Use it

The example takes a large font from `app://`, so the browser downloads it only when a screen needs it, and falls back to a copy compiled into the game where the host has no program files. The example returns any other error to its caller. A missing file, a network failure or a read error can all cause that.

The checked example uses `use engine::prelude::*;`. Functions receiving
`FrameContext`, layers or handles run inside an initialized game callback; the
parameters identify setup supplied by the caller.

<!-- BEGIN COMPILED: reference-asset-source-unavailable -->

```rust
/// Where a large font's bytes come from.
pub enum FontBytes {
    Loading,
    /// Fetched from the program's files.
    Fetched(Vec<u8>),
    /// This host has no program files: use the copy compiled into the game.
    CompiledIn,
}

pub fn font_bytes(ctx: &mut FrameContext<'_>, font: BinaryAsset) -> anyhow::Result<FontBytes> {
    match ctx.assets.binary_status(font)? {
        ResourceStatus::Ready => Ok(FontBytes::Fetched(ctx.assets.take_binary(font)?)),
        ResourceStatus::Failed => {
            let error = ctx
                .assets
                .binary_error(font)?
                .expect("failed loads keep their error");
            if error.is::<AssetSourceUnavailable>() {
                Ok(FontBytes::CompiledIn)
            } else {
                anyhow::bail!("{error:#}")
            }
        }
        _ => Ok(FontBytes::Loading),
    }
}
```
<!-- END COMPILED: reference-asset-source-unavailable -->

<!-- API: engine::AssetSourceUnavailable -->

## Continue

Related types: [AssetNotFound](@/reference/asset-not-found.md), [AssetLoadFailed](@/reference/asset-load-failed.md), [BinaryAsset](@/reference/binary-asset.md).

[Program files: `app://`](@/concepts/assets-loading.md#program-files-app) explains where each host keeps them.
