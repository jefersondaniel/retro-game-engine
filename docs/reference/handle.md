+++
title = "Handle"
+++

`Handle<T>` is a copyable key for one generic asset entry, not a smart pointer owning T. Its type parameter prevents reading the entry as an unrelated payload; its owner identity also prevents using another runtime's asset facade to access it.

Copying or dropping a handle does not change resource lifetime. The owning Assets facade exposes readiness, reads and explicit unload. Unloading invalidates all copied aliases, while a read already obtained from the store has its own retained view of the payload.

## Use it

The function parameter is the retained handle from an earlier request. It remains valid across frames until the owner unloads it.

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

<!-- API: engine::Handle -->

## Continue

Related types: [Assets](@/reference/assets.md), [AssetReadiness](@/reference/asset-readiness.md), [Loader](@/reference/loader.md), [LoadDeps](@/reference/load-deps.md).

[Assets and loading](@/concepts/assets-loading.md) connects requests to readiness. [Custom asset pipelines](@/advanced/custom-asset-pipelines.md) covers application formats and dependencies.
