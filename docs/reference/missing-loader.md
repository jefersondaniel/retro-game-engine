+++
title = "MissingLoader"
+++

`MissingLoader` means no loader matched a requested extension and output type. It is distinct from bytes failing to decode: no parser was selected. Generic roots and dependencies cache the failed entry until explicit unload.

Register application loaders in Game::loaders. Built-in media formats are registered by default and binary has a terminal fallback. Requesting the same extension as a different output type may legitimately require another loader.

## Use it

This helper takes an error caught by the caller. With
`use engine::prelude::*;` and the course's `anyhow` dependency,
use `downcast_ref` to check its type without matching words in a
message. The helper [logs a warning](@/concepts/errors-logging.md#where-to-look).
The caller still decides whether to continue.

<!-- BEGIN COMPILED: reference-errors -->

```rust
pub fn report_resource_error(error: &anyhow::Error) {
    if let Some(stale) = error.downcast_ref::<engine::StaleHandle>() {
        engine::log::warn!(
            "resource {:?} #{} is no longer usable",
            stale.kind,
            stale.id
        );
    } else if let Some(path) = error.downcast_ref::<engine::InvalidAssetPath>() {
        engine::log::warn!("fix asset path {}: {}", path.path, path.reason);
    } else if let Some(missing) = error.downcast_ref::<AssetNotFound>() {
        engine::log::warn!("{} does not exist", missing.path);
    } else if let Some(load) = error.downcast_ref::<engine::AssetLoadFailed>() {
        engine::log::warn!("{} failed: {}", load.path, load.source);
    } else if let Some(missing) = error.downcast_ref::<engine::MissingLoader>() {
        engine::log::warn!("{} needs a loader for {}", missing.path, missing.output);
    } else if let Some(duplicate) = error.downcast_ref::<engine::DuplicateLoaderRegistration>() {
        engine::log::warn!(
            "duplicate .{} loader for {}",
            duplicate.extension,
            duplicate.output
        );
    } else if let Some(viewport) = error.downcast_ref::<InvalidLogicalViewport>() {
        engine::log::warn!("keep the previous viewport: {viewport}");
    } else {
        engine::log::warn!("{error:#}");
    }
}
```
<!-- END COMPILED: reference-errors -->

<!-- API: engine::MissingLoader -->

## Continue

Related types: [Loader](@/reference/loader.md), [BoxedLoader](@/reference/boxed-loader.md), [DuplicateLoaderRegistration](@/reference/duplicate-loader-registration.md), [AssetLoadFailed](@/reference/asset-load-failed.md).

[Assets and loading](@/concepts/assets-loading.md) connects requests to readiness. [Custom asset pipelines](@/advanced/custom-asset-pipelines.md) covers application formats and dependencies.
