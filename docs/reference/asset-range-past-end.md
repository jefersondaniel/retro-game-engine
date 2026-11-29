+++
title = "AssetRangePastEnd"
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

<!-- API: engine::AssetRangePastEnd -->

## Continue

Related types: [BinaryRange](@/reference/binary-range.md), [AssetNotFound](@/reference/asset-not-found.md), [AssetLoadFailed](@/reference/asset-load-failed.md), [AssetSource](@/reference/asset-source.md).

[Reading part of a big file](@/concepts/assets-loading.md#reading-part-of-a-big-file) explains the rules at the end of a file.
