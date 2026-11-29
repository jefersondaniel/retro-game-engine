+++
title = "Loader"
[extra]
generated_by = "docs-generator"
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

<a id="api-engine-3a-3aLoader"></a>

## API: `engine::Loader`

```rust
trait Loader: core::marker::Send + core::marker::Sync + 'static
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/registry.rs#L15)

Available in the checked configurations: libretro, native, wasm.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::Loader::Output](#api-engine-3a-3aLoader-3a-3aOutput) | <code>type Output: engine::Asset</code> | The pure Asset type produced by this loader. This associated type participates in dispatch alongside the file extension. |
| [engine::Loader::extensions](#api-engine-3a-3aLoader-3a-3aextensions) | <code>fn extensions(&amp;self) -&gt; &amp;'static [&amp;'static str]</code> | Lists supported format suffixes without requiring a particular case or leading dot. Registry normalization uses extension/output pairs and rejects collisions. |
| [engine::Loader::load](#api-engine-3a-3aLoader-3a-3aload) | <code>fn load(&amp;self, stream: engine::StreamPayload, deps: &amp;engine::LoadDeps) -&gt; engine::Result&lt;&lt;Self as engine::Loader&gt;::Output&gt;</code> | Parses the supplied seekable stream into Output. Request child handles through deps and return without waiting for their decoding; renderer/audio materialization belongs on the game thread. |

<a id="api-engine-3a-3aLoader-3a-3aOutput"></a>

#### `engine::Loader::Output`

```rust
type Output: engine::Asset
```

The pure Asset type produced by this loader. This associated type participates in dispatch alongside the file extension.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/registry.rs#L16)

<a id="api-engine-3a-3aLoader-3a-3aextensions"></a>

#### `engine::Loader::extensions`

```rust
fn extensions(&self) -> &'static [&'static str]
```

Lists supported format suffixes without requiring a particular case or leading dot. Registry normalization uses extension/output pairs and rejects collisions.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/registry.rs#L18)

<a id="api-engine-3a-3aLoader-3a-3aload"></a>

#### `engine::Loader::load`

```rust
fn load(&self, stream: engine::StreamPayload, deps: &engine::LoadDeps) -> engine::Result<<Self as engine::Loader>::Output>
```

Parses the supplied seekable stream into Output. Request child handles through deps and return without waiting for their decoding; renderer/audio materialization belongs on the game thread.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/registry.rs#L19)



## Continue

Related types: [Assets](@/reference/assets.md), [Handle](@/reference/handle.md), [AssetReadiness](@/reference/asset-readiness.md), [LoadDeps](@/reference/load-deps.md).

[Assets and loading](@/concepts/assets-loading.md) connects requests to readiness. [Custom asset pipelines](@/advanced/custom-asset-pipelines.md) covers application formats and dependencies.
