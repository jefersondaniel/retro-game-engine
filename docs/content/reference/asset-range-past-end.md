+++
title = "AssetRangePastEnd"
[extra]
generated_by = "docs-generator"
+++

`AssetRangePastEnd` is the error of a `load_binary_range` that starts past the end of its file. It tells a bad offset apart from a network error, so a game can treat a damaged file the same way wherever it runs.

A failed handle holds it in place of `AssetLoadFailed`, with `path` as the game wrote it. Recognize it by downcasting: `error.is::<AssetRangePastEnd>()`. Only a range that starts past the end fails. One that runs past the end is shortened, and one that starts exactly at the end reads as empty, on every platform. So a read-ahead that reaches the end of a file is not an error.

`file_length` is the file's size when the source could tell. On the web it can be `None`: a cross-origin server may hide the size, and with no other way to learn it, a range starting exactly at the end also reports this error.

## Use it

The example reads a record that a file's table of contents points at. A damaged file can point past its end; that is reported as damage, while any other failure stops the game's loading.

The checked example uses `use engine::prelude::*;`. Functions receiving
`FrameContext`, layers or handles run inside an initialized game callback; the
parameters identify setup supplied by the caller.

<!-- BEGIN COMPILED: reference-asset-range-past-end -->

```rust
/// What became of a record that a file's table of contents points at.
pub enum Record {
    Loading,
    Ready(Vec<u8>),
    /// The table of contents points past the end of the file.
    Damaged,
}

pub fn read_record(ctx: &mut FrameContext<'_>, record: BinaryAsset) -> anyhow::Result<Record> {
    match ctx.assets.binary_status(record)? {
        ResourceStatus::Ready => Ok(Record::Ready(ctx.assets.take_binary(record)?)),
        ResourceStatus::Failed => {
            let error = ctx
                .assets
                .binary_error(record)?
                .expect("failed loads keep their error");
            if error.is::<AssetRangePastEnd>() {
                Ok(Record::Damaged)
            } else {
                anyhow::bail!("{error:#}")
            }
        }
        _ => Ok(Record::Loading),
    }
}
```
<!-- END COMPILED: reference-asset-range-past-end -->

<a id="api-engine-3a-3aAssetRangePastEnd"></a>

## API: `engine::AssetRangePastEnd`

```rust
struct AssetRangePastEnd
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/source.rs#L75)

Available in the checked configurations: libretro, native, wasm.

A ranged read started past the end of its file (ADR 0048).

A failed `load_binary_range` holds this error instead of
`AssetLoadFailed`, with `path` as the game wrote it, so a game can tell a
bad offset from a network error: `error.is::<AssetRangePastEnd>()`. A range
starting exactly at the end is not an error; it reads as empty.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::AssetRangePastEnd::field::file_length](#api-engine-3a-3aAssetRangePastEnd-3a-3afield-3a-3afile-5flength) | <code>file_length: core::option::Option&lt;u64&gt;</code> | The file's size in bytes, when the source could tell. A cross-origin web server may hide it. |
| [engine::AssetRangePastEnd::field::path](#api-engine-3a-3aAssetRangePastEnd-3a-3afield-3a-3apath) | <code>path: alloc::string::String</code> | The file that was read. |
| [engine::AssetRangePastEnd::field::range](#api-engine-3a-3aAssetRangePastEnd-3a-3afield-3a-3arange) | <code>range: core::ops::Range&lt;u64&gt;</code> | The range that was asked for. |

<a id="api-engine-3a-3aAssetRangePastEnd-3a-3afield-3a-3afile-5flength"></a>

#### `engine::AssetRangePastEnd::field::file_length`

```rust
file_length: core::option::Option<u64>
```

The file's size in bytes, when the source could tell. A cross-origin
web server may hide it.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/source.rs#L82)

<a id="api-engine-3a-3aAssetRangePastEnd-3a-3afield-3a-3apath"></a>

#### `engine::AssetRangePastEnd::field::path`

```rust
path: alloc::string::String
```

The file that was read.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/source.rs#L77)

<a id="api-engine-3a-3aAssetRangePastEnd-3a-3afield-3a-3arange"></a>

#### `engine::AssetRangePastEnd::field::range`

```rust
range: core::ops::Range<u64>
```

The range that was asked for.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/source.rs#L79)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::AssetRangePastEnd
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::AssetRangePastEnd
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::AssetRangePastEnd
```

[Trait documentation](https://doc.rust-lang.org/stable/core/error/trait.Error.html)

```rust
impl core::error::Error for engine::AssetRangePastEnd
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::AssetRangePastEnd
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Display.html)

```rust
impl core::fmt::Display for engine::AssetRangePastEnd
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::AssetRangePastEnd
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::AssetRangePastEnd
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::AssetRangePastEnd
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::AssetRangePastEnd
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::AssetRangePastEnd
```

```rust
impl<'a, T> thiserror::aserror::AsDynError<'a> for T where T: core::error::Error + 'a
```

```rust
impl<E> anyhow::kind::TraitKind for E where E: core::convert::Into<anyhow::Error>
```

```rust
impl<Q, K> equivalent::Equivalent<K> for Q where Q: core::cmp::Eq + ?core::marker::Sized, K: core::borrow::Borrow<Q> + ?core::marker::Sized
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

Related types: [BinaryRange](/reference/binary-range/), [AssetNotFound](/reference/asset-not-found/), [AssetLoadFailed](/reference/asset-load-failed/), [AssetSource](/reference/asset-source/).

[Reading part of a big file](/concepts/assets-loading/#reading-part-of-a-big-file) explains the rules at the end of a file.
