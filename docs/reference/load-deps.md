+++
title = "LoadDeps"
+++

`LoadDeps` is a loader's portable dependency-request interface. It resolves a child path relative to the current metadata file or from the asset root and reserves an appropriate handle without exposing the host's filesystem or network client.

Reservation is not a blocking wait for decoding. Generic child failures appear on their handles; invalid paths can fail the request itself. Dedicated image/audio/font requests retain their owner installation semantics when the game later uses the handles.

## Use it

This helper requests sheet.png beside the metadata being decoded. Store the resulting Image in your parsed asset and materialize atlas regions on the game thread.

The checked example uses `use engine::prelude::*;`. Functions receiving
`FrameContext`, layers or handles run inside an initialized game callback; the
parameters identify setup supplied by the caller.

<!-- BEGIN COMPILED: reference-dependency -->

```rust
pub fn child_image(deps: &LoadDeps) -> anyhow::Result<Image> {
    // Relative to the parent metadata file; this reserves, rather than waits.
    deps.load_image(AssetPath::relative("sheet.png"))
}
```
<!-- END COMPILED: reference-dependency -->

<!-- API: engine::LoadDeps -->

## Continue

Related types: [Assets](@/reference/assets.md), [Handle](@/reference/handle.md), [AssetReadiness](@/reference/asset-readiness.md), [Loader](@/reference/loader.md).

[Assets and loading](@/concepts/assets-loading.md) connects requests to readiness. [Custom asset pipelines](@/advanced/custom-asset-pipelines.md) covers application formats and dependencies.
