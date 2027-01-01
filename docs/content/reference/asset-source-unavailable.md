+++
title = "AssetSourceUnavailable"
[extra]
generated_by = "docs-generator"
+++

`AssetSourceUnavailable` is the error of an `app://` load on a host that has no program files. Libretro and the experimental Vita host have no `app://` source. The error says nothing about the file: no `app://` file can load there. That tells a host that can't have the file apart from a deployment that forgot it, which fails with [AssetNotFound](@/reference/asset-not-found.md).

A failed handle holds it in place of `AssetLoadFailed`, with `path` as the game wrote it, `app://` included, and `source_name` without `://`. Recognize it by downcasting: `error.is::<AssetSourceUnavailable>()`. `user://` on a host without player content keeps failing with `AssetNotFound`.

## Use it

The example takes a large font from `app://`, so the browser downloads it only when a screen needs it, and falls back to a copy compiled into the game where the host has no program files. The example returns any other error to its caller. A missing file, a network failure or a read error can all cause that.

The checked example uses `use engine::prelude::*;`. Functions receiving
`FrameContext`, layers or handles run inside an initialized game callback; the
parameters identify setup supplied by the caller.

<!-- BEGIN COMPILED: reference-asset-source-unavailable -->

```rust
/// Where a large font's bytes come from.
pub enum FontBytes {
    Loading,
    /// Fetched from the program's files.
    Fetched(Vec<u8>),
    /// This host has no program files: use the copy compiled into the game.
    CompiledIn,
}

pub fn font_bytes(ctx: &mut FrameContext<'_>, font: BinaryAsset) -> anyhow::Result<FontBytes> {
    match ctx.assets.binary_status(font)? {
        ResourceStatus::Ready => Ok(FontBytes::Fetched(ctx.assets.take_binary(font)?)),
        ResourceStatus::Failed => {
            let error = ctx
                .assets
                .binary_error(font)?
                .expect("failed loads keep their error");
            if error.is::<AssetSourceUnavailable>() {
                Ok(FontBytes::CompiledIn)
            } else {
                anyhow::bail!("{error:#}")
            }
        }
        _ => Ok(FontBytes::Loading),
    }
}
```
<!-- END COMPILED: reference-asset-source-unavailable -->

<a id="api-engine-3a-3aAssetSourceUnavailable"></a>

## API: `engine::AssetSourceUnavailable`

```rust
struct AssetSourceUnavailable
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/source.rs#L74)

Available in the checked configurations: libretro, native, wasm.

An `app://` path on a host without program files, such as libretro
(ADR 0074).

Unlike [`AssetNotFound`], it says nothing about the file: no file under
that source can load on this host. A game that ships a file both ways,
compiled in on some hosts and fetched on others, can tell
`error.is::<AssetSourceUnavailable>()` apart from a broken deployment.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::AssetSourceUnavailable::field::path](#api-engine-3a-3aAssetSourceUnavailable-3a-3afield-3a-3apath) | <code>path: alloc::string::String</code> | The path, with its source prefix. |
| [engine::AssetSourceUnavailable::field::source_name](#api-engine-3a-3aAssetSourceUnavailable-3a-3afield-3a-3asource-5fname) | <code>source_name: alloc::string::String</code> | The source's name, without `://`. |

<a id="api-engine-3a-3aAssetSourceUnavailable-3a-3afield-3a-3apath"></a>

#### `engine::AssetSourceUnavailable::field::path`

```rust
path: alloc::string::String
```

The path, with its source prefix.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/source.rs#L76)

<a id="api-engine-3a-3aAssetSourceUnavailable-3a-3afield-3a-3asource-5fname"></a>

#### `engine::AssetSourceUnavailable::field::source_name`

```rust
source_name: alloc::string::String
```

The source's name, without `://`.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/source.rs#L78)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::AssetSourceUnavailable
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::AssetSourceUnavailable
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::AssetSourceUnavailable
```

[Trait documentation](https://doc.rust-lang.org/stable/core/error/trait.Error.html)

```rust
impl core::error::Error for engine::AssetSourceUnavailable
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::AssetSourceUnavailable
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Display.html)

```rust
impl core::fmt::Display for engine::AssetSourceUnavailable
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::AssetSourceUnavailable
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::AssetSourceUnavailable
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::AssetSourceUnavailable
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::AssetSourceUnavailable
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::AssetSourceUnavailable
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

[Trait documentation](https://doc.rust-lang.org/stable/alloc/borrow/trait.ToOwned.html)

```rust
impl<T> alloc::borrow::ToOwned for T where T: core::clone::Clone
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

Related types: [AssetNotFound](@/reference/asset-not-found.md), [AssetLoadFailed](@/reference/asset-load-failed.md), [BinaryAsset](@/reference/binary-asset.md).

[Program files: `app://`](@/concepts/assets-loading.md#program-files-app) explains where each host keeps them.
