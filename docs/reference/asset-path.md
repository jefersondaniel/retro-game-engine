+++
title = "AssetPath"
+++

`AssetPath` makes the base of a loader dependency explicit: Relative means beside the parent asset; Root means inside the mounted game-content root. It separates portable naming from whichever storage mechanism the host uses.

Use forward slashes. Absolute paths, URLs, backslashes, empty components and parent traversal are rejected during resolution. Constructing an AssetPath chooses intent; the dependency request performs validation, so do not treat the enum constructor as a filesystem existence check.

## Use it

Relative paths are convenient for metadata and its sibling spritesheet. Use AssetPath::root when the dependency is anchored to the game's content root.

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

<!-- API: engine::AssetPath -->

## Continue

Related types: [LoadDeps](/reference/load-deps/), [InvalidAssetPath](/reference/invalid-asset-path/), [Loader](/reference/loader/).

[Assets and loading](/concepts/assets-loading/) connects requests to readiness. [Custom asset pipelines](/advanced/custom-asset-pipelines/) covers application formats and dependencies.
