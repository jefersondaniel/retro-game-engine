+++
title = "BinaryAsset"
+++

`BinaryAsset` is the raw-byte convenience handle for one-shot consumption. Its underlying entry is the same one used by `Handle<BinaryAssetData>` for the same normalized path, unlike the separate generic and dedicated image routes.

Call `take_binary` only when ready; it moves the bytes into a seekable stream. Every copied alias observes that the payload has been taken. Unload the entry when its bookkeeping is no longer needed; the returned stream owns its bytes independently.

## Use it

Supply a ready handle from `ctx.assets.load_binary`. The example consumes the bytes and explicitly unloads the central entry.

The checked example uses `use engine::prelude::*;`. Functions receiving
`FrameContext`, layers or handles run inside an initialized game callback; the
parameters identify setup supplied by the caller.

<!-- BEGIN COMPILED: reference-binary -->

```rust
pub fn read_binary(ctx: &mut FrameContext<'_>, binary: BinaryAsset) -> anyhow::Result<Vec<u8>> {
    use std::io::Read;
    let mut stream = ctx.assets.take_binary(binary)?;
    let mut bytes = Vec::new();
    stream.read_to_end(&mut bytes)?;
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

Related types: [Assets](/reference/assets/), [BinaryAssetData](/reference/binary-asset-data/), [BinaryAssetTaken](/reference/binary-asset-taken/), [StreamPayload](/reference/stream-payload/).

[Assets and loading](/concepts/assets-loading/) connects requests to readiness. [Custom asset pipelines](/advanced/custom-asset-pipelines/) covers application formats and dependencies.
