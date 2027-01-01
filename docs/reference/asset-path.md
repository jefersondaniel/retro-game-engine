+++
title = "AssetPath"
+++

`AssetPath` makes the base of a loader dependency explicit: Relative means beside the parent asset; Root means inside the mounted game-content root. It separates portable naming from whichever storage mechanism the host uses.

Use forward slashes. A path may start with a source: no prefix is the game's content, `user://` is content the player supplied, `app://` is the program's own files where available, and other prefixes name sources mounted with `Assets::mount`. Relative dependencies without a prefix stay in their parent's source. `..` may move up while it stays inside the source. Absolute paths, URLs, backslashes, and empty components are rejected during resolution. Constructing an AssetPath chooses intent; the dependency request performs validation, so do not treat the enum constructor as a filesystem existence check.

## Use it

Relative paths are convenient for metadata and its sibling sprite sheet. Use AssetPath::root when the dependency is anchored to the game's content root.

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

`GameConfig::asset_path_case` chooses how hosts match names. `AssetPathCase::Insensitive` suits content authored on Windows: each path component matches regardless of case, an exact match wins, and several matches without an exact one are ambiguous. The cache shares a key across case variants, so avoid shipping names that differ only in case.

<!-- API: engine::AssetPathCase -->

## Continue

Related types: [LoadDeps](@/reference/load-deps.md), [InvalidAssetPath](@/reference/invalid-asset-path.md), [Loader](@/reference/loader.md).

[Assets and loading](@/concepts/assets-loading.md) connects requests to readiness. [Custom asset pipelines](@/advanced/custom-asset-pipelines.md) covers application formats and dependencies.
