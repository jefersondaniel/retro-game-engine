+++
title = "AssetRead"
+++

`AssetRead` is the temporary read view returned when a generic asset is ready. It dereferences to the stored payload without holding the generic store's mutex, so nested asset queries do not require releasing a lock first.

The view retains the payload allocation, but its borrow is still tied to the Assets facade. Copy the metadata needed by a mutating helper or end the read's scope before borrowing that facade mutably. The view is not a substitute for owning a reusable Handle.

## Use it

The Ready branch reads dimensions through its AssetRead. A larger scene builder can copy setup data there and perform mutations after the match.

The checked example uses `use engine::prelude::*;`. Functions receiving
`FrameContext`, layers or handles run inside an initialized game callback; the
parameters identify setup supplied by the caller.

<!-- BEGIN COMPILED: reference-assets -->

```rust
pub fn inspect_pixels(ctx: &mut FrameContext<'_>, pixels: Handle<ImageData>) -> anyhow::Result<()> {
    match ctx.assets.readiness(pixels)? {
        AssetReadiness::Loading => {}
        AssetReadiness::Ready(data) => {
            println!("{:?}", data.dimensions());
        }
        AssetReadiness::Failed(error) => {
            eprintln!("{error}");
        }
    }
    Ok(())
}
pub fn request_pixels(ctx: &mut FrameContext<'_>) -> Handle<ImageData> {
    // Pure decoded data; load_image returns a different, renderer-installed handle.
    ctx.assets.load::<ImageData>("game/flag.png")
}
```
<!-- END COMPILED: reference-assets -->

<!-- API: engine::AssetRead -->

## Continue

Related types: [Assets](@/reference/assets.md), [Handle](@/reference/handle.md), [AssetReadiness](@/reference/asset-readiness.md), [Loader](@/reference/loader.md).

[Assets and loading](@/concepts/assets-loading.md) connects requests to readiness. [Custom asset pipelines](@/advanced/custom-asset-pipelines.md) covers application formats and dependencies.
