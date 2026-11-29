+++
title = "BinaryAssetMapped"
+++

`BinaryAssetMapped` is the error of `take_binary` or `take_binary_range` on an asset loaded with `load_binary_mapped`. Those return bytes the game owns in its memory, and a mapped file can be hundreds of megabytes, so they refuse rather than copy it. The asset is left as it was: take it with `take_binary_mapped`, which hands over [FileBytes](@/reference/file-bytes.md).

Every platform refuses, whether or not it could map the file, so a game that works on one works on all. The error can be recognized through anyhow downcasting.

## Use it

Supply a ready handle from `ctx.assets.load_binary_mapped`. The example shows the refusal and then takes the bytes the right way.

The checked example uses `use engine::prelude::*;`. Functions receiving
`FrameContext`, layers or handles run inside an initialized game callback; the
parameters identify setup supplied by the caller.

<!-- BEGIN COMPILED: reference-binary-mapped -->

```rust
/// A mapped load refuses `take_binary` rather than copy the file, and is
/// still there to take mapped.
pub fn take_a_mapped_load(
    ctx: &mut FrameContext<'_>,
    binary: BinaryAsset,
) -> anyhow::Result<FileBytes> {
    match ctx.assets.take_binary(binary) {
        Err(error) if error.is::<engine::BinaryAssetMapped>() => {}
        Err(error) => return Err(error),
        Ok(_) => anyhow::bail!("this asset was not loaded with load_binary_mapped"),
    }
    ctx.assets.take_binary_mapped(binary)
}
```
<!-- END COMPILED: reference-binary-mapped -->

<!-- API: engine::BinaryAssetMapped -->

## Continue

Related types: [BinaryAsset](@/reference/binary-asset.md), [FileBytes](@/reference/file-bytes.md), [BinaryAssetTaken](@/reference/binary-asset-taken.md).
