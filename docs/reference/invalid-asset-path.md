+++
title = "InvalidAssetPath"
+++

`InvalidAssetPath` reports a portable asset name that cannot be resolved within the game-content root. Its path and reason identify naming problems such as a `..` that would leave the source's root or host-specific separators before transport work begins.

Fix the stored path or metadata; do not convert a rejected virtual name into a platform file open. Root load helpers return failed handles for invalid paths, while invalid dependency paths can return this error immediately to the parent loader.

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

<!-- API: engine::InvalidAssetPath -->

## Continue

Related types: [AssetPath](@/reference/asset-path.md), [LoadDeps](@/reference/load-deps.md), [AssetLoadFailed](@/reference/asset-load-failed.md).

[Assets and loading](@/concepts/assets-loading.md) connects requests to readiness. [Custom asset pipelines](@/advanced/custom-asset-pipelines.md) covers application formats and dependencies.
