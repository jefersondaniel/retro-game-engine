+++
title = "AssetNotFound"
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

<!-- API: engine::AssetNotFound -->

## Continue

Related types: [AssetLoadFailed](@/reference/asset-load-failed.md), [AssetSource](@/reference/asset-source.md), [BinaryAsset](@/reference/binary-asset.md).

[Assets and loading](@/concepts/assets-loading.md) explains failed loads and searching for files.
