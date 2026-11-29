+++
title = "Asset"
[extra]
generated_by = "docs-generator"
+++

`Asset` marks a pure loader output that can be stored behind a typed handle. Its Send, Sync and 'static requirements allow transport between loading work and the owner thread without carrying renderer or audio backend objects.

Implement it for game-owned metadata such as a caption, level description or atlas definition. Child asset handles may appear in that metadata; Ready describes the parsed parent, not necessarily the readiness of every child it references.

## Use it

Caption is a small game-defined payload. The loader can parse it on a load pump while construction of visual resources stays in the Game callback.

The checked example uses `use engine::prelude::*;`. Functions receiving
`FrameContext`, layers or handles run inside an initialized game callback; the
parameters identify setup supplied by the caller.

<!-- BEGIN COMPILED: reference-loader -->

```rust
pub struct Caption(pub String);
impl Asset for Caption {}
pub struct CaptionLoader;
impl Loader for CaptionLoader {
    type Output = Caption;
    fn extensions(&self) -> &'static [&'static str] {
        &["caption"]
    }
    fn load(&self, mut stream: StreamPayload, _deps: &LoadDeps) -> anyhow::Result<Caption> {
        use std::io::Read;
        let mut text = String::new();
        stream.read_to_string(&mut text)?;
        Ok(Caption(text))
    }
}
pub fn game_loaders() -> Vec<BoxedLoader> {
    // Return this from Game::loaders, before Game::new submits loads.
    vec![BoxedLoader::new(CaptionLoader)]
}
```
<!-- END COMPILED: reference-loader -->

<a id="api-engine-3a-3aAsset"></a>

## API: `engine::Asset`

```rust
trait Asset: core::marker::Send + core::marker::Sync + 'static
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/generic_assets.rs#L18)

Available in the checked configurations: libretro, native, wasm.



## Continue

Related types: [Assets](@/reference/assets.md), [Handle](@/reference/handle.md), [AssetReadiness](@/reference/asset-readiness.md), [Loader](@/reference/loader.md).

[Assets and loading](@/concepts/assets-loading.md) connects requests to readiness. [Custom asset pipelines](@/advanced/custom-asset-pipelines.md) covers application formats and dependencies.
