+++
title = "BinaryAssetMapped"
[extra]
generated_by = "docs-generator"
+++

`BinaryAssetMapped` is the error of `take_binary` or `take_binary_range` on an asset loaded with `load_binary_mapped`. Those return bytes the game owns in its memory, and a mapped file can be hundreds of megabytes, so they refuse rather than copy it. The asset is left as it was: take it with `take_binary_mapped`, which hands over [FileBytes](@/reference/file-bytes.md).

Every platform refuses, whether or not it could map the file, so a game that works on one works on all. The error can be recognized through anyhow downcasting.

## Use it

Supply a ready handle from `ctx.assets.load_binary_mapped`. The example shows the refusal and then takes the bytes the right way.

The checked example uses `use engine::prelude::*;`. Functions receiving
`FrameContext`, layers or handles run inside an initialized game callback; the
parameters identify setup supplied by the caller.

<!-- BEGIN COMPILED: reference-binary-mapped -->

```rust
/// A mapped load refuses `take_binary` rather than copy the file, and is
/// still there to take mapped.
pub fn take_a_mapped_load(
    ctx: &mut FrameContext<'_>,
    binary: BinaryAsset,
) -> anyhow::Result<FileBytes> {
    match ctx.assets.take_binary(binary) {
        Err(error) if error.is::<engine::BinaryAssetMapped>() => {}
        Err(error) => return Err(error),
        Ok(_) => anyhow::bail!("this asset was not loaded with load_binary_mapped"),
    }
    ctx.assets.take_binary_mapped(binary)
}
```
<!-- END COMPILED: reference-binary-mapped -->

<a id="api-engine-3a-3aBinaryAssetMapped"></a>

## API: `engine::BinaryAssetMapped`

```rust
struct BinaryAssetMapped
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/generic_assets.rs#L340)

Available in the checked configurations: libretro, native, wasm.

`take_binary` or `take_binary_range` of an asset loaded with
`load_binary_mapped` (ADR 0098). Take it with `take_binary_mapped`, which
hands over the mapping instead of copying the file to the heap; the asset
is left as it was. Every host refuses, whether or not it could map.

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/error/trait.Error.html)

```rust
impl core::error::Error for engine::BinaryAssetMapped
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::BinaryAssetMapped
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Display.html)

```rust
impl core::fmt::Display for engine::BinaryAssetMapped
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::BinaryAssetMapped
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::BinaryAssetMapped
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::BinaryAssetMapped
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::BinaryAssetMapped
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::BinaryAssetMapped
```

```rust
impl<'a, T> thiserror::aserror::AsDynError<'a> for T where T: core::error::Error + 'a
```

```rust
impl<E> anyhow::kind::TraitKind for E where E: core::convert::Into<anyhow::Error>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.Into.html)

```rust
impl<T, U> core::convert::Into<U> for T where U: core::convert::From<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryFrom.html)

```rust
impl<T, U> core::convert::TryFrom<U> for T where U: core::convert::Into<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.TryInto.html)

```rust
impl<T, U> core::convert::TryInto<U> for T where U: core::convert::TryFrom<T>
```

[Trait documentation](https://doc.rust-lang.org/stable/alloc/string/trait.ToString.html)

```rust
impl<T> alloc::string::ToString for T where T: core::fmt::Display + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/any/trait.Any.html)

```rust
impl<T> core::any::Any for T where T: 'static + ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.Borrow.html)

```rust
impl<T> core::borrow::Borrow<T> for T where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/borrow/trait.BorrowMut.html)

```rust
impl<T> core::borrow::BorrowMut<T> for T where T: ?core::marker::Sized
```

[Trait documentation](https://doc.rust-lang.org/stable/core/convert/trait.From.html)

```rust
impl<T> core::convert::From<T> for T
```

```rust
impl<T> thiserror::provide::ThiserrorProvide for T where T: core::error::Error + ?core::marker::Sized
```

</details>



## Continue

Related types: [BinaryAsset](@/reference/binary-asset.md), [FileBytes](@/reference/file-bytes.md), [BinaryAssetTaken](@/reference/binary-asset-taken.md).
