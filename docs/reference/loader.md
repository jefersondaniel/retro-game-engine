+++
title = "Loader"
+++

`Loader` converts a seekable input stream into one declared pure Asset output. Dispatch uses both normalized extension and output type, so unrelated formats can share an extension without confusing their payloads. Built-in format registrations participate in the same duplicate policy.

Parsing runs on a host load pump, not through renderer or audio callbacks. Request dependencies with LoadDeps and return their handles in parsed data rather than waiting for their decoding. Register the loader before Game::new submits requests.

## Use it

CaptionLoader parses a small text payload. Return the boxed list from Game::loaders; application format meaning belongs in this implementation.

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

<!-- API: engine::Loader -->

## Continue

Related types: [Assets](@/reference/assets.md), [Handle](@/reference/handle.md), [AssetReadiness](@/reference/asset-readiness.md), [LoadDeps](@/reference/load-deps.md).

[Assets and loading](@/concepts/assets-loading.md) connects requests to readiness. [Custom asset pipelines](@/advanced/custom-asset-pipelines.md) covers application formats and dependencies.
