+++
title = "MissingLoader"
+++

`MissingLoader` means no loader matched a requested extension and output type. It is distinct from bytes failing to decode: no parser was selected. Generic roots and dependencies cache the failed entry until explicit unload.

Register application loaders in Game::loaders. Built-in media formats are registered by default and binary has a terminal fallback. Requesting the same extension as a different output type may legitimately require another loader.

## Use it

This helper shows contextual error inspection. Use the same downcast pattern with the error type on this page when your recovery depends on it.

The checked example uses `use engine::prelude::*;`. Functions receiving
`FrameContext`, layers or handles run inside an initialized game callback; the
parameters identify setup supplied by the caller.

<!-- BEGIN COMPILED: reference-errors -->

```rust
pub fn report_resource_error(error: &anyhow::Error) {
    if let Some(stale) = error.downcast_ref::<engine::StaleHandle>() {
        eprintln!(
            "resource {:?} #{} is no longer usable",
            stale.kind, stale.id
        );
    } else if let Some(path) = error.downcast_ref::<engine::InvalidAssetPath>() {
        eprintln!("fix asset path {}: {}", path.path, path.reason);
    } else if let Some(missing) = error.downcast_ref::<AssetNotFound>() {
        eprintln!("{} does not exist", missing.path);
    } else if let Some(load) = error.downcast_ref::<engine::AssetLoadFailed>() {
        eprintln!("{} failed: {}", load.path, load.source);
    } else if let Some(missing) = error.downcast_ref::<engine::MissingLoader>() {
        eprintln!("{} needs a loader for {}", missing.path, missing.output);
    } else if let Some(duplicate) = error.downcast_ref::<engine::DuplicateLoaderRegistration>() {
        eprintln!(
            "duplicate .{} loader for {}",
            duplicate.extension, duplicate.output
        );
    } else if let Some(viewport) = error.downcast_ref::<InvalidLogicalViewport>() {
        eprintln!("keep the previous viewport: {viewport}");
    } else {
        eprintln!("{error}");
    }
}
```
<!-- END COMPILED: reference-errors -->

<!-- API: engine::MissingLoader -->

## Continue

Related types: [Loader](@/reference/loader.md), [BoxedLoader](@/reference/boxed-loader.md), [DuplicateLoaderRegistration](@/reference/duplicate-loader-registration.md), [AssetLoadFailed](@/reference/asset-load-failed.md).

[Assets and loading](@/concepts/assets-loading.md) connects requests to readiness. [Custom asset pipelines](@/advanced/custom-asset-pipelines.md) covers application formats and dependencies.
