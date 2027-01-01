+++
title = "BinaryAsset"
+++

`BinaryAsset` is the raw-byte convenience handle for one-shot consumption. Its underlying entry is the same one used by `Handle<BinaryAssetData>` for the same normalized path, unlike the separate generic and dedicated image routes.

Call `take_binary` only when ready; it returns a `Vec<u8>`. A whole-file buffer moves out directly. Extracting part of a larger response can require a copy. Every copied alias observes that the payload has been taken. Unload the entry when its bookkeeping is no longer needed; the returned bytes are yours independently. A load of a missing file fails with [AssetNotFound](@/reference/asset-not-found.md). After `load_binary_range`, `take_binary_range` is the other way to take the bytes: it returns a [BinaryRange](@/reference/binary-range.md) with everything that was fetched. After `load_binary_mapped`, `take_binary_mapped` takes the file as [FileBytes](@/reference/file-bytes.md), mapped where the platform can map it, and `take_binary` and `take_binary_range` refuse with [BinaryAssetMapped](@/reference/binary-asset-mapped.md). Taking any way counts as the one take.

## Use it

Supply a ready handle from `ctx.assets.load_binary`. The example consumes the bytes and explicitly unloads the central entry.

The checked example uses `use engine::prelude::*;`. Functions receiving
`FrameContext`, layers or handles run inside an initialized game callback; the
parameters identify setup supplied by the caller.

<!-- BEGIN COMPILED: reference-binary -->

```rust
pub fn read_binary(ctx: &mut FrameContext<'_>, binary: BinaryAsset) -> anyhow::Result<Vec<u8>> {
    // The loaded bytes themselves, not a copy.
    let bytes = ctx.assets.take_binary(binary)?;
    ctx.assets.unload_binary(binary)?;
    Ok(bytes)
}
pub fn was_already_taken(error: &anyhow::Error) -> bool {
    error.is::<engine::BinaryAssetTaken>()
}
```
<!-- END COMPILED: reference-binary -->

<!-- API: engine::BinaryAsset -->

## Continue

Related types: [Assets](@/reference/assets.md), [BinaryAssetData](@/reference/binary-asset-data.md), [BinaryAssetTaken](@/reference/binary-asset-taken.md), [BinaryRange](@/reference/binary-range.md), [AssetNotFound](@/reference/asset-not-found.md).

[Assets and loading](@/concepts/assets-loading.md) connects requests to readiness. [Custom asset pipelines](@/advanced/custom-asset-pipelines.md) covers application formats and dependencies.
