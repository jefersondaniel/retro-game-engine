+++
title = "ReadSeek"
[extra]
generated_by = "docs-generator"
+++

`ReadSeek` combines Rust's Read and Seek traits for the StreamPayload trait object. It exists because custom parsers often need both sequential reads and repositioning; loader authors normally use StreamPayload instead of naming the helper bound.

Types implementing both standard traits receive the blanket implementation. This capability describes navigation within already supplied bytes, not permission for a game callback to open host files or wait for dependencies.

## Use it

Accept `ReadSeek` when a parser needs to inspect a file header and rewind the stream for the next step.

<!-- BEGIN COMPILED: reference-read-seek -->

```rust
pub fn signature(reader: &mut impl engine::ReadSeek) -> std::io::Result<[u8; 4]> {
    reader.rewind()?;
    let mut header = [0; 4];
    reader.read_exact(&mut header)?;
    reader.rewind()?;
    Ok(header)
}
```
<!-- END COMPILED: reference-read-seek -->

<a id="api-engine-3a-3aReadSeek"></a>

## API: `engine::ReadSeek`

```rust
trait ReadSeek: std::io::Read + std::io::Seek
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading.rs#L47)

Available in the checked configurations: libretro, native, wasm.



## Continue

Related types: [StreamPayload](@/reference/stream-payload.md), [Loader](@/reference/loader.md), [BinaryAsset](@/reference/binary-asset.md).

[Assets and loading](@/concepts/assets-loading.md) connects requests to readiness. [Custom asset pipelines](@/advanced/custom-asset-pipelines.md) covers application formats and dependencies.
