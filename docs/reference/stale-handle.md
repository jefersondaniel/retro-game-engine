+++
title = "StaleHandle"
+++

`StaleHandle` reports that a runtime handle or item ID cannot be used by the requested owner operation. The kind and diagnostic ID help distinguish an unloaded image, a wrong-kind item or an invalid runtime reference.

Copying an ID does not resurrect its central entry after cleanup. Recreate from game-owned metadata or load again when appropriate. Do not serialize the diagnostic number as a persistent resource identity.

## Use it

Read the owner's actual status or previous-frame statistics. Handle query errors separately from a resource's stored failure state.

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

<!-- API: engine::StaleHandle -->

## Continue

Related types: [ResourceStatus](@/reference/resource-status.md), [HandleKind](@/reference/handle-kind.md), [RenderStats](@/reference/render-stats.md), [RenderPrimitiveStats](@/reference/render-primitive-stats.md).

[Mutations and diagnostics](@/concepts/typed-mutations-diagnostics.md) explains counters. [Resource lifetime](@/concepts/resource-lifetime.md) explains stale handles and cleanup.
