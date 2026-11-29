+++
title = "BinaryAssetData"
+++

`BinaryAssetData` is the stored raw-byte payload behind binary loading. Construct it with an owned Vec when implementing a typed loader that produces binary data; otherwise the default binary fallback preserves the bytes fetched by the host.

Bytes are consumed through the owner's BinaryAsset operation rather than borrowed as a permanently shared slice. A registered loader for a binary output extension takes precedence over the raw fallback. Extensionless paths are also valid binary requests.

## Use it

The convenience handle and generic BinaryAssetData route refer to the same one-shot entry. This consumer uses the convenience facade.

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

<!-- API: engine::BinaryAssetData -->

## Continue

Related types: [BinaryAsset](@/reference/binary-asset.md), [BinaryAssetTaken](@/reference/binary-asset-taken.md), [Loader](@/reference/loader.md).

[Assets and loading](@/concepts/assets-loading.md) connects requests to readiness. [Custom asset pipelines](@/advanced/custom-asset-pipelines.md) covers application formats and dependencies.
