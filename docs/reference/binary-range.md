+++
title = "BinaryRange"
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

<!-- API: engine::BinaryRange -->

## Continue

Related types: [BinaryAsset](@/reference/binary-asset.md), [AssetRangePastEnd](@/reference/asset-range-past-end.md), [AssetSource](@/reference/asset-source.md), [Asset queries](@/reference/asset-queries.md).

[Reading part of a big file](@/concepts/assets-loading.md#reading-part-of-a-big-file) explains what a ranged read costs on each platform.
