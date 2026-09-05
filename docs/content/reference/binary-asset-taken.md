+++
title = "BinaryAssetTaken"
[extra]
generated_by = "docs-generator"
+++

`BinaryAssetTaken` identifies a second attempt to consume an already-taken binary payload. It distinguishes ownership transfer from an I/O failure: the first stream may still be perfectly usable even though the central entry no longer has bytes.

Do not retry take through another copied BinaryAsset alias. Retain or move the first returned stream, or explicitly unload and request the asset again when a new read is required. The error can be recognized through anyhow downcasting.

## Use it

Supply a ready binary handle. The example takes its bytes, checks that a second take before unload reports `BinaryAssetTaken`, then releases the entry. Taking through that handle after unload instead reports `StaleHandle`; the first returned stream remains usable.

The checked example uses `use engine::prelude::*;`. Functions receiving
`FrameContext`, layers or handles run inside an initialized game callback; the
parameters identify setup supplied by the caller.

<!-- BEGIN COMPILED: reference-binary-taken -->

```rust
/// Shows the difference between consumed bytes and an unloaded asset entry.
pub fn demonstrate_taken(
    ctx: &mut FrameContext<'_>,
    binary: BinaryAsset,
) -> anyhow::Result<StreamPayload> {
    let first_stream = ctx.assets.take_binary(binary)?;
    // The entry still exists, but its bytes have moved into first_stream.
    match ctx.assets.take_binary(binary) {
        Err(error) if error.is::<engine::BinaryAssetTaken>() => {}
        Err(error) => return Err(error),
        Ok(_) => anyhow::bail!("the binary payload was unexpectedly available twice"),
    }
    ctx.assets.unload_binary(binary)?;
    // After unload, another take would instead report StaleHandle.
    Ok(first_stream)
}
```
<!-- END COMPILED: reference-binary-taken -->

<a id="api-engine-3a-3aBinaryAssetTaken"></a>

## API: `engine::BinaryAssetTaken`

```rust
struct BinaryAssetTaken
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/generic_assets.rs#L179)

Available in the checked configurations: android, libretro, native, wasm.

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/error/trait.Error.html)

```rust
impl core::error::Error for engine::BinaryAssetTaken
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::BinaryAssetTaken
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Display.html)

```rust
impl core::fmt::Display for engine::BinaryAssetTaken
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::BinaryAssetTaken
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::BinaryAssetTaken
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::BinaryAssetTaken
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::BinaryAssetTaken
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::BinaryAssetTaken
```

```rust
impl<'a, T> thiserror::aserror::AsDynError<'a> for engine::BinaryAssetTaken where T: core::error::Error + 'a
```

```rust
impl<E> anyhow::kind::TraitKind for engine::BinaryAssetTaken where E: core::convert::Into<anyhow::Error>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.Into.html)

```rust
impl<T, U> core::convert::Into<U> for engine::BinaryAssetTaken where U: core::convert::From<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryFrom.html)

```rust
impl<T, U> core::convert::TryFrom<U> for engine::BinaryAssetTaken where U: core::convert::Into<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryInto.html)

```rust
impl<T, U> core::convert::TryInto<U> for engine::BinaryAssetTaken where U: core::convert::TryFrom<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/alloc/string/trait.ToString.html)

```rust
impl<T> alloc::string::ToString for engine::BinaryAssetTaken where T: core::fmt::Display + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/any/trait.Any.html)

```rust
impl<T> core::any::Any for engine::BinaryAssetTaken where T: 'static + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.Borrow.html)

```rust
impl<T> core::borrow::Borrow<T> for engine::BinaryAssetTaken where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.BorrowMut.html)

```rust
impl<T> core::borrow::BorrowMut<T> for engine::BinaryAssetTaken where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.From.html)

```rust
impl<T> core::convert::From<T> for engine::BinaryAssetTaken
```

```rust
impl<T> thiserror::provide::ThiserrorProvide for engine::BinaryAssetTaken where T: core::error::Error + ?core::marker::Sized
```

</details>



## Continue

Related types: [BinaryAsset](/reference/binary-asset/), [StaleHandle](/reference/stale-handle/), [StreamPayload](/reference/stream-payload/).

[Assets and loading](/concepts/assets-loading/) connects requests to readiness. [Custom asset pipelines](/advanced/custom-asset-pipelines/) covers application formats and dependencies.
