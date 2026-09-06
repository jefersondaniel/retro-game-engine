+++
title = "BinaryAssetTaken"
+++

`BinaryAssetTaken` identifies a second attempt to consume an already-taken binary payload. It distinguishes ownership transfer from an I/O failure: the first stream may still be perfectly usable even though the central entry no longer has bytes.

Do not retry take through another copied BinaryAsset alias. Retain or move the first returned stream, or explicitly unload and request the asset again when a new read is required. The error can be recognized through anyhow downcasting.

## Use it

Supply a ready binary handle. The example takes its bytes, checks that a second take before unload reports `BinaryAssetTaken`, then releases the entry. Taking through that handle after unload instead reports `StaleHandle`; the first returned stream remains usable.

The checked example uses `use engine::prelude::*;`. Functions receiving
`FrameContext`, layers or handles run inside an initialized game callback; the
parameters identify setup supplied by the caller.

<!-- BEGIN COMPILED: reference-binary-taken -->

```rust
/// Shows the difference between consumed bytes and an unloaded asset entry.
pub fn demonstrate_taken(
    ctx: &mut FrameContext<'_>,
    binary: BinaryAsset,
) -> anyhow::Result<StreamPayload> {
    let first_stream = ctx.assets.take_binary(binary)?;
    // The entry still exists, but its bytes have moved into first_stream.
    match ctx.assets.take_binary(binary) {
        Err(error) if error.is::<engine::BinaryAssetTaken>() => {}
        Err(error) => return Err(error),
        Ok(_) => anyhow::bail!("the binary payload was unexpectedly available twice"),
    }
    ctx.assets.unload_binary(binary)?;
    // After unload, another take would instead report StaleHandle.
    Ok(first_stream)
}
```
<!-- END COMPILED: reference-binary-taken -->

<!-- API: engine::BinaryAssetTaken -->

## Continue

Related types: [BinaryAsset](/reference/binary-asset/), [StaleHandle](/reference/stale-handle/), [StreamPayload](/reference/stream-payload/).

[Assets and loading](/concepts/assets-loading/) connects requests to readiness. [Custom asset pipelines](/advanced/custom-asset-pipelines/) covers application formats and dependencies.
