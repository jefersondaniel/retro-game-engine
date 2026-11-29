+++
title = "AssetReadiness"
+++

`AssetReadiness<T>` bundles the three useful outcomes of polling a generic load: still loading, a ready read view, or a shared error. It avoids a separate status-then-read sequence and keeps the original failure available for inspection.

A stale or foreign handle is a failure of the readiness query itself, not another enum variant. A Ready parent asset may still contain pending child handles; games decide when those dependencies are sufficient to activate a scene.

## Use it

Match the enum once per update while waiting. Transition game state after materialization so Ready does not create resources repeatedly.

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

<!-- API: engine::AssetReadiness -->

## Continue

Related types: [Assets](@/reference/assets.md), [Handle](@/reference/handle.md), [Loader](@/reference/loader.md), [LoadDeps](@/reference/load-deps.md).

[Assets and loading](@/concepts/assets-loading.md) connects requests to readiness. [Custom asset pipelines](@/advanced/custom-asset-pipelines.md) covers application formats and dependencies.
