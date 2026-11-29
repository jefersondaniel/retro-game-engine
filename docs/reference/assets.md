+++
title = "Assets"
+++

`Assets` reserves and owns typed loading entries so a game can request content without opening platform files. Calls return handles immediately; the host fetches bytes and invokes the selected loader, then the framework settles completed data between callbacks.

Generic `Handle<T>` values expose pure data through `get` or `readiness`. Dedicated image, sound and font handles proceed through their subsystem's installation stage. These routes share decoder selection but have separate stores and identities; loading a PNG generically does not create a drawable Image.

## Use it

Retain the handle returned by `request_pixels` and call `inspect_pixels` on later frames. Do not resubmit or reconstruct a scene on every Ready poll.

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

<!-- API: engine::Assets -->

## Continue

Related types: [Handle](@/reference/handle.md), [AssetReadiness](@/reference/asset-readiness.md), [Loader](@/reference/loader.md), [LoadDeps](@/reference/load-deps.md).

[Assets and loading](@/concepts/assets-loading.md) connects requests to readiness. [Custom asset pipelines](@/advanced/custom-asset-pipelines.md) covers application formats and dependencies.
