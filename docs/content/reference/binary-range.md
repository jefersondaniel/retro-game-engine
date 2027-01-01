+++
title = "BinaryRange"
[extra]
generated_by = "docs-generator"
+++

`BinaryRange` is what a ranged read really fetched: `bytes`, where they start in the file (`start`), and the file's size when it is known (`file_length`). `Assets::take_binary_range` returns one. It covers the requested bytes up to the end of the file and can hold more. Check the length before reading a fixed-size record.

It holds more when the source had to fetch the whole file to answer: a web server that ignores `Range`, or a mounted source with no `read_range` of its own. `take_binary` throws the rest away, which is what you want for a single read. If you are about to read other parts of the same file, use `take_binary_range` and keep the result, because the next part may already be there. `get(range)` returns a part if these bytes hold it, and `None` if you still need to load it. `is_whole_file()` says whether nothing else is left to fetch.

On a server that honours `Range`, or a source that seeks, it holds just the range, and nothing is lost by asking for it this way.

A game's own `AssetSource` builds one in `read_range`. `new` takes bytes and their offset, `with_file_length` adds the size when the source knows it, `whole_file` answers with a whole file, and `from_slice` cuts a range out of a file held in memory.

## Use it

The example reads parts of one big file and fetches again only when the last read did not reach the part it needs. On a server that ignores `Range`, every part after the first comes from memory.

The checked example uses `use engine::prelude::*;`. Functions receiving
`FrameContext`, layers or handles run inside an initialized game callback; the
parameters identify setup supplied by the caller.

<!-- BEGIN COMPILED: reference-binary-range -->

```rust
/// Reads parts of one big file, fetching only when the last read did not
/// reach the part it needs. Call `read` each frame until it returns the
/// bytes.
pub struct PartReader {
    path: String,
    loading: Option<(std::ops::Range<u64>, BinaryAsset)>,
    fetched: Option<BinaryRange>,
}

impl PartReader {
    pub fn new(path: &str) -> Self {
        Self {
            path: path.to_string(),
            loading: None,
            fetched: None,
        }
    }

    pub fn read(
        &mut self,
        ctx: &mut FrameContext<'_>,
        part: std::ops::Range<u64>,
    ) -> anyhow::Result<Option<Vec<u8>>> {
        // A server that ignored `Range` left the whole file here.
        let held = self
            .fetched
            .as_ref()
            .and_then(|read| read.get(part.clone()));
        if let Some(bytes) = held {
            return Ok(Some(bytes.to_vec()));
        }
        let (asked, loading) = self
            .loading
            .get_or_insert_with(|| {
                let loading = ctx.assets.load_binary_range(&self.path, part.clone());
                (part.clone(), loading)
            })
            .clone();
        match ctx.assets.binary_status(loading)? {
            ResourceStatus::Ready => {
                let read = ctx.assets.take_binary_range(loading)?;
                ctx.assets.unload_binary(loading)?;
                self.loading = None;
                // When the file's size is unknown, `get` cannot tell a part
                // that the end of the file cut short. This is all there is.
                let cut_short = asked == part
                    && read.start == part.start
                    && read.file_length.is_none()
                    && read.get(part).is_none();
                let bytes = cut_short.then(|| read.bytes.clone());
                self.fetched = Some(read);
                Ok(bytes) // on `None`, the next call finds the part in `fetched`
            }
            ResourceStatus::Failed => {
                let error = ctx.assets.binary_error(loading)?;
                anyhow::bail!("reading {}: {error:?}", self.path)
            }
            _ => Ok(None),
        }
    }
}
```
<!-- END COMPILED: reference-binary-range -->

<a id="api-engine-3a-3aBinaryRange"></a>

## API: `engine::BinaryRange`

```rust
struct BinaryRange
```

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/source.rs#L118)

Available in the checked configurations: libretro, native, wasm.

Bytes of a file as a ranged read fetched them (ADR 0048): at least what
was asked for up to the end of the file, possibly the whole file.
`Assets::take_binary_range` returns
one, and `AssetSource::read_range` builds one.

A source that cannot read part of a file, or a web server that ignores
`Range`, has already fetched all of it. Keeping those bytes lets a game
finish in one pass instead of fetching the file again for its next range.

### Members

| Member | Signature | Description |
| --- | --- | --- |
| [engine::BinaryRange::field::bytes](#api-engine-3a-3aBinaryRange-3a-3afield-3a-3abytes) | <code>bytes: alloc::vec::Vec&lt;u8&gt;</code> | The bytes, which can begin before and end after the requested range. |
| [engine::BinaryRange::field::file_length](#api-engine-3a-3aBinaryRange-3a-3afield-3a-3afile-5flength) | <code>file_length: core::option::Option&lt;u64&gt;</code> | The file's size in bytes, when the source could tell. A cross-origin web server may hide it. |
| [engine::BinaryRange::field::start](#api-engine-3a-3aBinaryRange-3a-3afield-3a-3astart) | <code>start: u64</code> | Where `bytes` starts in the file. |
| [engine::BinaryRange::from_slice](#api-engine-3a-3aBinaryRange-3a-3afrom-5fslice) | <code>fn from_slice(path: &amp;str, file: &amp;[u8], range: core::ops::Range&lt;u64&gt;) -&gt; engine::Result&lt;Self&gt;</code> | Bytes `range` of `file`, copied out and shortened at its end, for a source that keeps the file in memory. A range starting past the end is an `AssetRangePastEnd` error naming `path`; one starting exactly at the end is empty. |
| [engine::BinaryRange::get](#api-engine-3a-3aBinaryRange-3a-3aget) | <code>fn get(&amp;self, range: core::ops::Range&lt;u64&gt;) -&gt; core::option::Option&lt;&amp;[u8]&gt;</code> | The part of the file in `range`, or `None` when these bytes do not reach it. A range past the end of the file is shortened, when the file's size is known. |
| [engine::BinaryRange::is_whole_file](#api-engine-3a-3aBinaryRange-3a-3ais-5fwhole-5ffile) | <code>fn is_whole_file(&amp;self) -&gt; bool</code> | Whether `bytes` is the whole file. `false` when the file's size is unknown. |
| [engine::BinaryRange::new](#api-engine-3a-3aBinaryRange-3a-3anew) | <code>fn new(start: u64, bytes: alloc::vec::Vec&lt;u8&gt;) -&gt; Self</code> | `bytes` starting at offset `start` of a file of unknown size. Sources that know the size add it with [`Self::with_file_length`](@/reference/binary-range.md#api-engine-3a-3aBinaryRange-3a-3awith-5ffile-5flength). |
| [engine::BinaryRange::whole_file](#api-engine-3a-3aBinaryRange-3a-3awhole-5ffile) | <code>fn whole_file(bytes: alloc::vec::Vec&lt;u8&gt;) -&gt; Self</code> | A whole file. |
| [engine::BinaryRange::with_file_length](#api-engine-3a-3aBinaryRange-3a-3awith-5ffile-5flength) | <code>fn with_file_length(self, file_length: u64) -&gt; Self</code> | Record the file's size in bytes. |

<a id="api-engine-3a-3aBinaryRange-3a-3afield-3a-3abytes"></a>

#### `engine::BinaryRange::field::bytes`

```rust
bytes: alloc::vec::Vec<u8>
```

The bytes, which can begin before and end after the requested range.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/source.rs#L122)

<a id="api-engine-3a-3aBinaryRange-3a-3afield-3a-3afile-5flength"></a>

#### `engine::BinaryRange::field::file_length`

```rust
file_length: core::option::Option<u64>
```

The file's size in bytes, when the source could tell. A cross-origin
web server may hide it.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/source.rs#L125)

<a id="api-engine-3a-3aBinaryRange-3a-3afield-3a-3astart"></a>

#### `engine::BinaryRange::field::start`

```rust
start: u64
```

Where `bytes` starts in the file.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/source.rs#L120)

<a id="api-engine-3a-3aBinaryRange-3a-3afrom-5fslice"></a>

#### `engine::BinaryRange::from_slice`

```rust
fn from_slice(path: &str, file: &[u8], range: core::ops::Range<u64>) -> engine::Result<Self>
```

Implementation bounds:

```rust
impl engine::BinaryRange
```

Bytes `range` of `file`, copied out and shortened at its end, for a
source that keeps the file in memory. A range starting past the end
is an `AssetRangePastEnd` error naming `path`; one starting exactly at
the end is empty.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/source.rs#L152)

<a id="api-engine-3a-3aBinaryRange-3a-3aget"></a>

#### `engine::BinaryRange::get`

```rust
fn get(&self, range: core::ops::Range<u64>) -> core::option::Option<&[u8]>
```

Implementation bounds:

```rust
impl engine::BinaryRange
```

The part of the file in `range`, or `None` when these bytes do not
reach it. A range past the end of the file is shortened, when the
file's size is known.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/source.rs#L175)

<a id="api-engine-3a-3aBinaryRange-3a-3ais-5fwhole-5ffile"></a>

#### `engine::BinaryRange::is_whole_file`

```rust
fn is_whole_file(&self) -> bool
```

Implementation bounds:

```rust
impl engine::BinaryRange
```

Whether `bytes` is the whole file. `false` when the file's size is
unknown.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/source.rs#L168)

<a id="api-engine-3a-3aBinaryRange-3a-3anew"></a>

#### `engine::BinaryRange::new`

```rust
fn new(start: u64, bytes: alloc::vec::Vec<u8>) -> Self
```

Implementation bounds:

```rust
impl engine::BinaryRange
```

`bytes` starting at offset `start` of a file of unknown size. Sources
that know the size add it with [`Self::with_file_length`](@/reference/binary-range.md#api-engine-3a-3aBinaryRange-3a-3awith-5ffile-5flength).

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/source.rs#L131)

<a id="api-engine-3a-3aBinaryRange-3a-3awhole-5ffile"></a>

#### `engine::BinaryRange::whole_file`

```rust
fn whole_file(bytes: alloc::vec::Vec<u8>) -> Self
```

Implementation bounds:

```rust
impl engine::BinaryRange
```

A whole file.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/source.rs#L140)

<a id="api-engine-3a-3aBinaryRange-3a-3awith-5ffile-5flength"></a>

#### `engine::BinaryRange::with_file_length`

```rust
fn with_file_length(self, file_length: u64) -> Self
```

Implementation bounds:

```rust
impl engine::BinaryRange
```

Record the file's size in bytes.

[Source](https://github.com/jefersondaniel/retro-game-engine/blob/__SOURCE_REVISION__/crates/engine-core/src/loading/source.rs#L161)

### Trait implementation inventory

<details>
<summary>Standard, derived and blanket trait implementations</summary>

Concrete trait arguments are preserved below. Standard and blanket trait semantics are documented in the [Rust standard library](https://doc.rust-lang.org/std/).

[Trait documentation](https://doc.rust-lang.org/stable/core/clone/trait.Clone.html)

```rust
impl core::clone::Clone for engine::BinaryRange
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.Eq.html)

```rust
impl core::cmp::Eq for engine::BinaryRange
```

[Trait documentation](https://doc.rust-lang.org/stable/core/cmp/trait.PartialEq.html)

```rust
impl core::cmp::PartialEq for engine::BinaryRange
```

[Trait documentation](https://doc.rust-lang.org/stable/core/fmt/trait.Debug.html)

```rust
impl core::fmt::Debug for engine::BinaryRange
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Send.html)

```rust
impl core::marker::Send for engine::BinaryRange
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Sync.html)

```rust
impl core::marker::Sync for engine::BinaryRange
```

[Trait documentation](https://doc.rust-lang.org/stable/core/marker/trait.Unpin.html)

```rust
impl core::marker::Unpin for engine::BinaryRange
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.RefUnwindSafe.html)

```rust
impl core::panic::RefUnwindSafe for engine::BinaryRange
```

[Trait documentation](https://doc.rust-lang.org/stable/core/panic/trait.UnwindSafe.html)

```rust
impl core::panic::UnwindSafe for engine::BinaryRange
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

</details>



## Continue

Related types: [BinaryAsset](@/reference/binary-asset.md), [AssetRangePastEnd](@/reference/asset-range-past-end.md), [AssetSource](@/reference/asset-source.md), [Asset queries](@/reference/asset-queries.md).

[Reading part of a big file](@/concepts/assets-loading.md#reading-part-of-a-big-file) explains what a ranged read costs on each platform.
