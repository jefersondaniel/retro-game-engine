+++
title = "AssetNotFound"
[extra]
generated_by = "docs-generator"
+++

`AssetNotFound` is the error of a load whose file does not exist: no file at the path, or a folder on the way to it is missing. It tells "not there" apart from "there but broken", so a game that looks for a file in several places can move on to the next place only when the file is missing.

Generic and binary handles preserve this error. Read it through `Assets::error` or `Assets::binary_error` and test `error.is::<AssetNotFound>()`. The dedicated image, font and sound error queries return messages. If distinguishing missing from broken matters, load the bytes first or use a generic loader. Network errors, server errors, permission errors and files that fail to decode stay ordinary failures, as does a loader returning `AssetNotFound` for another path. A missing dependency requested through `LoadDeps` has its own failed handle. Check it separately. Browser fetches recognize HTTP 404 and 410 as missing. An MP3 streamed directly from a URL uses the browser's media element, which reports a media failure instead. A game's own `AssetSource` returns `AssetNotFound` from `read`, `read_range` and `list` for a path it does not have.

## Use it

The example looks for one file in a list of folders, in order. Call it every frame with the current attempt; it starts the next folder's load when the file is missing, and gives up on any other failure. Each place is loaded with `load_optional_binary`, so a missing file there logs no warning and the search reports its own outcome; a plain `load_binary` warns about every missing file.

The checked example uses `use engine::prelude::*;`. Functions receiving
`FrameContext`, layers or handles run inside an initialized game callback; the
parameters identify setup supplied by the caller.

<!-- BEGIN COMPILED: reference-asset-not-found -->

```rust
/// Looks for a file in several folders, in order: the player's mods first,
/// then the game's own files. Start with `load_optional_binary` of the first
/// folder's file, then call it each frame with the handle of the current
/// attempt; a missing file moves on to the next folder, and any other
/// failure stops the search. Optional loads log no warning for a missing
/// file, so the search reports its own outcome, once.
pub fn find_in_folders(
    ctx: &mut FrameContext<'_>,
    folders: &[&str],
    name: &str,
    attempt: &mut (usize, BinaryAsset),
) -> anyhow::Result<Option<Vec<u8>>> {
    let (folder, file) = *attempt;
    match ctx.assets.binary_status(file)? {
        ResourceStatus::Ready => Ok(Some(ctx.assets.take_binary(file)?)),
        ResourceStatus::Failed => {
            let error = ctx
                .assets
                .binary_error(file)?
                .expect("failed loads keep their error");
            if !error.is::<AssetNotFound>() {
                anyhow::bail!("{error:#}");
            }
            let Some(next) = folders.get(folder + 1) else {
                anyhow::bail!("{name} is in none of {folders:?}");
            };
            *attempt = (
                folder + 1,
                ctx.assets.load_optional_binary(&format!("{next}/{name}")),
            );
            Ok(None)
        }
        _ => Ok(None),
    }
}
```
<!-- END COMPILED: reference-asset-not-found -->

<a id="api-engine-3a-3aAssetNotFound"></a>

## API: `engine::AssetNotFound`

```rust
struct AssetNotFound
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/source.rs#L36)

Available in the checked configurations: libretro, native, wasm.

Nothing is at an asset path: the file, or a directory on the way to it,
does not exist (ADR 0047).

A failed load of a missing file holds this error instead of
`AssetLoadFailed`, with `path` as the game wrote it (including any
`user://` or `name://` prefix), so a game can tell "not there" from "there
but broken": `error.is::<AssetNotFound>()`. Network errors, server errors
and permission errors are ordinary failures. A dependency requested
through `LoadDeps` has its own handle and can fail independently.
A loader returning this error for a different path fails the parent
with `AssetLoadFailed`.

`AssetSource`s return it for a missing path from `read`, `read_range` and
`list`; anything else they return is a failure.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::AssetNotFound::field::path](#api-engine-3a-3aAssetNotFound-3a-3afield-3a-3apath) | <code>path: alloc::string::String</code> | The missing path. |
| [engine::AssetNotFound::hint](#api-engine-3a-3aAssetNotFound-3a-3ahint) | <code>fn hint(self, detail: impl core::fmt::Display) -&gt; Self</code> | Add where the source looked, or a hint for fixing it, to the message. |
| [engine::AssetNotFound::new](#api-engine-3a-3aAssetNotFound-3a-3anew) | <code>fn new(path: impl core::convert::Into&lt;alloc::string::String&gt;) -&gt; Self</code> | Creates the error for a missing path. Game-written AssetSource implementations return it from read, read_range and list for a path they do not have, so loads can report the file as missing rather than broken. |

<a id="api-engine-3a-3aAssetNotFound-3a-3afield-3a-3apath"></a>

#### `engine::AssetNotFound::field::path`

```rust
path: alloc::string::String
```

The missing path.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/source.rs#L38)

<a id="api-engine-3a-3aAssetNotFound-3a-3ahint"></a>

#### `engine::AssetNotFound::hint`

```rust
fn hint(self, detail: impl core::fmt::Display) -> Self
```

Implementation bounds:

```rust
impl engine::AssetNotFound
```

Add where the source looked, or a hint for fixing it, to the message.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/source.rs#L51)

<a id="api-engine-3a-3aAssetNotFound-3a-3anew"></a>

#### `engine::AssetNotFound::new`

```rust
fn new(path: impl core::convert::Into<alloc::string::String>) -> Self
```

Implementation bounds:

```rust
impl engine::AssetNotFound
```

Creates the error for a missing path. Game-written AssetSource implementations return it from read, read_range and list for a path they do not have, so loads can report the file as missing rather than broken.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/source.rs#L43)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::AssetNotFound
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::AssetNotFound
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::AssetNotFound
```

[Trait documentation](https://doc.rust-lang.org/stable/core/error/trait.Error.html)

```rust
impl core::error::Error for engine::AssetNotFound
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::AssetNotFound
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Display.html)

```rust
impl core::fmt::Display for engine::AssetNotFound
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::AssetNotFound
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::AssetNotFound
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::AssetNotFound
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::AssetNotFound
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::AssetNotFound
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

Related types: [AssetLoadFailed](@/reference/asset-load-failed.md), [AssetSource](@/reference/asset-source.md), [BinaryAsset](@/reference/binary-asset.md).

[Assets and loading](@/concepts/assets-loading.md) explains failed loads and searching for files.
