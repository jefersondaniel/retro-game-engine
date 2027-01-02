+++
title = "Asset"
+++

`Asset` marks a pure loader output that can be stored behind a typed handle. Its Send, Sync and 'static requirements allow transport between loading work and the owner thread without carrying renderer or audio backend objects.

Implement it for game-owned metadata such as a caption, level description or atlas definition. Child asset handles may appear in that metadata; Ready describes the parsed parent, not necessarily the readiness of every child it references.

## Use it

Implement `Asset` for the value your loader returns. Here each caption file becomes a `Caption` containing its text.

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

<!-- API: engine::Asset -->

## Continue

Related types: [Assets](@/reference/assets.md), [Handle](@/reference/handle.md), [AssetReadiness](@/reference/asset-readiness.md), [Loader](@/reference/loader.md).

[Assets and loading](@/concepts/assets-loading.md) connects requests to readiness. [Custom asset pipelines](@/advanced/custom-asset-pipelines.md) covers application formats and dependencies.
