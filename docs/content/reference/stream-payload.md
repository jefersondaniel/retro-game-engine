+++
title = "StreamPayload"
[extra]
generated_by = "docs-generator"
+++

`StreamPayload` is an owned, seekable byte reader supplied to a Loader. The alias lets parsers use ordinary Read and Seek operations without depending on a native file, browser response or archive implementation.

Consume it inside loading code and return pure parsed data. A loader should not store the stream as a proxy for platform I/O on later frames. Binary take also returns this stream abstraction after transferring ownership of loaded bytes.

## Use it

The loader reads the stream into a string using std::io::Read. Binary formats can seek or read bounded records instead.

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

<a id="api-engine-3a-3aStreamPayload"></a>

## API: `engine::StreamPayload`

```rust
type StreamPayload = alloc::boxed::Box<dyn engine::ReadSeek + core::marker::Send + 'static>
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading.rs#L36)

Available in the checked configurations: android, libretro, native, wasm.



## Continue

Related types: [Loader](/reference/loader/), [ReadSeek](/reference/read-seek/), [BinaryAsset](/reference/binary-asset/).

[Assets and loading](/concepts/assets-loading/) connects requests to readiness. [Custom asset pipelines](/advanced/custom-asset-pipelines/) covers application formats and dependencies.
