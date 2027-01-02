+++
title = "Read a large file"
description = "Choose a whole load, byte range, stream or memory mapping and check how much data the source returned."
weight = 52
+++

Our level menu needs four bytes to recognize a pack. The level itself
might need hundreds of pictures scattered throughout it. Choose how
to read the file separately for each job. Start with the
[player file example](@/concepts/player-content.md) and its `hill.pak`.
Even a tiny file can show you what happens at the end of a read.

## Choose what to keep

| What you need | Start with | Cost to plan for |
| --- | --- | --- |
| All the bytes of a small file | `load_binary`, then `take_binary` | Space for the whole file, plus whatever you build from it |
| A header or a few records at known offsets | `load_binary_range` | A request per distinct range, possibly a whole transfer each time |
| Frequent access throughout a fixed file | `load_binary_mapped`, then `take_binary_mapped` | Address space for the file and possibly a full copy |
| A parser that reads and seeks | A [loader](@/advanced/custom-asset-pipelines.md) receiving a [StreamPayload](@/reference/stream-payload.md) | A reader may already have all the data in memory |
| Long music tracks | [Streaming audio](@/concepts/audio.md) | Playback and buffering depend on the host |

A stream lets the parser ask for bytes in steps. Wrapping a loaded
buffer in a reader still leaves the entire buffer in memory. If the
file cannot fit, check how the source answers a range before committing
to the format. Separate small files can be simpler when you control
the build.

## Reading part of a big file

In the example, `Game::frame` starts one `load_binary_range` for
`user://hill.pak` after finding it. The range `0..4` includes offsets
0, 1, 2 and 3. Offset 4 belongs to the next field.

Here are the two functions below the `Game` implementation in
`src/lib.rs`. Keep calling `inspect` with the same handle until it
returns true. At that point it has released the handle, including
after a failed read. A stale handle means the game has already lost
access to that request.

<!-- BEGIN COMPILED: pack-header -->

```rust
fn inspect(ctx: &mut FrameContext<'_>, handle: BinaryAsset) -> engine::Result<bool> {
    match ctx.assets.binary_status(handle)? {
        ResourceStatus::Loading | ResourceStatus::Installing => return Ok(false),
        ResourceStatus::Stale => anyhow::bail!("Stale pack handle"),
        ResourceStatus::Failed => {
            let error = ctx.assets.binary_error(handle)?;
            engine::log::warn!("Cannot read hill.pak: {error:?}");
        }
        ResourceStatus::Ready => match ctx.assets.take_binary_range(handle) {
            Ok(read) => engine::log::info!("{}", check_header(&read)),
            Err(error) => engine::log::warn!("Cannot take header: {error:#}"),
        },
    }
    ctx.assets.unload_binary(handle)?;
    Ok(true)
}

fn check_header(read: &BinaryRange) -> &'static str {
    match read.get(0..4) {
        Some(b"HILL") => "Header matches",
        Some(bytes) if bytes.len() == 4 => "Unknown header",
        _ => "Incomplete header",
    }
}
```
<!-- END COMPILED: pack-header -->

Try `hillmore`, then `HILLmore`, pressing Space after each change.
In the [desktop test](@/concepts/player-content.md#try-a-replacement),
both files logged eight bytes. The first gave `Unknown header` and
the second gave `Header matches`. Only the first four bytes count.

A file can also disappear between
the listing and the read. In that case look for `Cannot read hill.pak`
and refresh after restoring it.

### At the end of a file

For a file of eight bytes, the result depends on where you start.

| Request | Result |
| --- | --- |
| `6..10` | Two bytes |
| `8..10` | Zero bytes |
| `9..10` | A failed request with [AssetRangePastEnd](@/reference/asset-range-past-end.md) |

A ready handle can therefore contain an incomplete record. Check the
length before indexing. If a pack supplies the offset and length,
limit the length to what your format allows and use `checked_add`
to calculate the end. Reject overflow and check against the file size
when known. Treat a short record as damaged even if a previous probe
said it would fit. Skip empty requests. In particular, a web request
for shipped content starting at `u64::MAX` overflows when the host
adds one to build the HTTP range. With overflow checks enabled this
can stop the game before it receives a load error.

### Reading several parts of one file

For a single header, `take_binary` gives just the requested bytes up
to the end of the file. The example uses `take_binary_range` to let
you inspect everything the source fetched. Choose one take operation.
Taking twice from the same handle fails.

Suppose the next record starts at byte 4. Keep the returned
[BinaryRange](@/reference/binary-range.md) in the game and ask it
for `get(4..8)` before starting another request.

- Four bytes means you can parse the record now.
- A shorter slice means the known end cut the record short.
- `None` means the buffer does not cover that request. Check the
  offset against `file_length` if available before fetching more.

Offsets are relative to the file, even when the buffer starts halfway
through it. `is_whole_file()` checks whether the buffer covers the
entire known file. Discard it when the player replaces the pack.
Unloading a handle leaves bytes you already took in your hands.

## What it really costs

Compare the requested length with `read.bytes.len()` and the file
size. For an eight-byte file and a four-byte request, a buffer of
eight bytes can save the next read. This comparison measures what
the game received. It cannot tell how much work the host did.

| Source | Work behind a range |
| --- | --- |
| Ordinary disk file | Seek to the offset and read the requested part |
| Browser import under `user://` | Slice the stored file locally |
| Web address for shipped content | Request a range from the server, possibly receive the whole file |
| Compressed Android package entry | Decompress preceding data to reach a late offset, potentially on every read |
| [Mounted source](@/concepts/assets-loading.md#your-own-archives-mounting-a-source) using the default `read_range` | Read the whole file |

### Check a web transfer

For a **shipped** pack, open the browser's network panel and inspect
the request. Importing the pack would bypass the server. The request
for `0..4` uses `Range: bytes=0-3` because HTTP includes the last byte.
Look for status `206` and `Content-Range: bytes 0-3/8` for the eight-byte
file. A `200` with all eight bytes means the server sent the whole file.
The host also retries without a range when it detects compression on
a `206` or `416` response.

The browser can hold that whole response until you take or unload it.
Taking only the requested bytes limits the copy into game memory.
Taking everything can save repeated transfers at the cost of a larger
buffer. Compare total bytes transferred across several selections
on the server you intend to use.

### Hosting on another domain

Alongside permission for the game's origin, expose these response headers.

```text
Access-Control-Expose-Headers: Content-Range, Content-Encoding
```

With a readable `Content-Range`, the host can reject a reply starting
at the wrong offset. Without it that error can go unnoticed. If the
host cannot determine the length, an HTTP `416` can mean
`AssetRangePastEnd` even when the request starts exactly at the end.

### Android: store these files uncompressed

For packs shipped in the APK, build once with the usual settings and
once with the following option.

```sh
cargo rge apk --no-compress pak
```

Check the entry's compression method in both packages. Compare the
time from request to readiness for the same small range near the end
of a large pack. Repeat with a range near the start. Storing the file
uncompressed allows direct access and can increase package size.
This option has no effect on a player's external file.

## Keeping big files out of memory

Mapping lets the system bring parts of a file into memory as you
touch them. Those pages still use memory and the mapping needs a
contiguous span of addresses. On a 32-bit target that span can run
out even when plenty of storage remains. Release the previous level
before opening another large pack.

### Where it maps

Use [FileBytes](@/reference/file-bytes.md) and check `is_mapped()`.
Disk sources can map files, as can uncompressed APK entries. Expect
a memory copy in the browser, for compressed APK entries and with
the default mounted source implementation. A mapping request can
also fail. Check the handle before taking the result. Even when it
falls back to a copy, a mapped request needs `take_binary_mapped`.

### Only for files that stay as they are

Keep mapped files unchanged until the last `FileBytes` clone is gone.
Truncating a mapped file can crash the game on a later access. Some
systems block replacement while the mapping exists. For player files
that can change, use ordinary reads and refresh the menu. For fixed
packs, include every retained clone in your
[memory budget](@/advanced/memory.md).
