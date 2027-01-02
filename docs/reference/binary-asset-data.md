+++
title = "BinaryAssetData"
+++

`BinaryAssetData` is the stored raw-byte payload behind binary loading. Construct it with an owned Vec when implementing a typed loader that produces binary data; otherwise the default binary fallback preserves the bytes fetched by the host.

Bytes are consumed through the owner's BinaryAsset operation rather than borrowed as a permanently shared slice. A registered loader for a binary output extension takes precedence over the raw fallback. Extensionless paths are also valid binary requests.

## Use it

Return `BinaryAssetData` from a custom loader when the game should take the decoded bytes once. This helper removes a four-byte header first.

<!-- BEGIN COMPILED: reference-binary-asset-data -->

```rust
pub fn strip_header(mut bytes: Vec<u8>) -> engine::Result<engine::BinaryAssetData> {
    anyhow::ensure!(bytes.len() >= 4, "missing header");
    bytes.drain(..4);
    Ok(engine::BinaryAssetData::new(bytes))
}
```
<!-- END COMPILED: reference-binary-asset-data -->

<!-- API: engine::BinaryAssetData -->

## Continue

Related types: [BinaryAsset](@/reference/binary-asset.md), [BinaryAssetTaken](@/reference/binary-asset-taken.md), [Loader](@/reference/loader.md).

[Assets and loading](@/concepts/assets-loading.md) connects requests to readiness. [Custom asset pipelines](@/advanced/custom-asset-pipelines.md) covers application formats and dependencies.
