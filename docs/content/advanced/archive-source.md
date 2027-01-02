+++
title = "Mount an archive"
description = "Give two files in one buffer their own paths, test byte ranges and remove the pack safely."
weight = 53
+++

Suppose you want to give players one file to share, but your level
loader expects to open a level and a map separately. A **mount** gives
the files inside the pack a common prefix. Ask for `hill://map.bin`
and the engine asks your [source](@/reference/asset-source.md) for
`map.bin`.

Use a copy of the [Quick Start](@/quick-start/_index.md) project.
Keep its dependencies, including `anyhow`. Replace `src/lib.rs` with
the two blocks below. We'll run a library test first, so you can leave
the desktop launcher alone. All twelve bytes come from the test.

## Find the two files

Our pack starts with the name of a map, then one line break (a single
LF byte), then the map data. The two entry names are fixed. Changing
the first line changes which map the level asks for.

```text
Pack byte      0 1 2 3 4 5 6   7    8 9 10 11
               m a p . b i n   LF   A B  C  D
               └─────┬─────┘        └───┬───┘
hill://start.level ──┘                  │
hill://map.bin ─────────────────────────┘
Map byte                            0 1  2  3
```

The line break belongs to neither file. Byte zero of the map is
`A`, eight bytes into the pack. Find the break once when opening the
pack. Slice out the file **before** applying a range so offsets start
at the right place and a long read can't spill into the next entry.

<!-- BEGIN COMPILED: tiny-pack -->

```rust
use engine::prelude::*;

pub struct Pack {
    bytes: Vec<u8>,
    split: usize,
}

impl Pack {
    pub fn open(bytes: Vec<u8>) -> engine::Result<Self> {
        let Some(split) = bytes.iter().position(|&b| b == b'\n') else {
            anyhow::bail!("Missing line break after the map name");
        };
        Ok(Self { bytes, split })
    }

    fn file(&self, path: &str) -> engine::Result<&[u8]> {
        match path {
            "start.level" => Ok(&self.bytes[..self.split]),
            "map.bin" => Ok(&self.bytes[self.split + 1..]),
            _ => Err(AssetNotFound::new(path).into()),
        }
    }
}

impl AssetSource for Pack {
    fn read(&self, path: &str) -> engine::Result<Vec<u8>> {
        Ok(self.file(path)?.to_vec())
    }

    fn read_range(&self, path: &str, range: std::ops::Range<u64>) -> engine::Result<BinaryRange> {
        BinaryRange::from_slice(path, self.file(path)?, range)
    }

    fn probe(&self, path: &str) -> engine::Result<Option<AssetEntry>> {
        if path.is_empty() {
            return Ok(Some(AssetEntry::directory("")));
        }
        Ok(self
            .file(path)
            .ok()
            .map(|data| AssetEntry::file(path, data.len() as u64)))
    }

    fn list(&self, dir: &str) -> engine::Result<Vec<AssetEntry>> {
        if !dir.is_empty() {
            return Err(AssetNotFound::new(dir).into());
        }
        ["map.bin", "start.level"]
            .into_iter()
            .map(|name| Ok(AssetEntry::file(name, self.file(name)?.len() as u64)))
            .collect()
    }
}
```
<!-- END COMPILED: tiny-pack -->

The engine passes normalized paths with the prefix removed. This pack
uses the default exact spelling and has one directory, the root.
`list("")` returns its immediate children. If you enable
[case-insensitive paths](@/concepts/asset-paths.md), change the lookup
to match those names too.

A missing entry is an ordinary answer to `probe`. Reading it or listing
a directory that doesn't exist must report `AssetNotFound`. Here the
only possible lookup error is a missing file. If you add disk access,
pass read errors through so the player can tell a broken pack from an
absent file.

## Check the edges

Append this test to the same file.

<!-- BEGIN COMPILED: pack-test -->

```rust
#[test]
fn check_pack() -> engine::Result<()> {
    let pack = Pack::open(b"map.bin\nABCD".to_vec())?;
    assert_eq!(pack.list("")?.len(), 2);
    assert_eq!(pack.read("start.level")?, b"map.bin");
    assert_eq!(pack.probe("map.bin")?.unwrap().size, 4);
    assert!(pack.probe("lost.bin")?.is_none());
    assert!(pack.read("lost.bin").unwrap_err().is::<AssetNotFound>());
    assert!(pack.list("lost").unwrap_err().is::<AssetNotFound>());
    let tail = pack.read_range("map.bin", 2..8)?;
    assert_eq!((tail.start, tail.file_length), (2, Some(4)));
    assert_eq!(tail.bytes, b"CD");
    assert!(pack.read_range("map.bin", 4..6)?.bytes.is_empty());
    assert!(pack
        .read_range("map.bin", 5..6)
        .unwrap_err()
        .is::<AssetRangePastEnd>());
    Ok(())
}
```
<!-- END COMPILED: pack-test -->

Run `cargo test --lib check_pack` from the project folder. Look for
one passing test. Try changing `2..8` to `2..3`. The byte comparison should
now get just `C` instead of `CD`. Restore the original range.

The end of a range is excluded. An end beyond the file gets clipped.
A start exactly at the end gives zero bytes. Move the start one byte
further and you get [AssetRangePastEnd](@/reference/asset-range-past-end.md).
Without a `read_range` override the source returns the whole entry
even for a small request. See [Read a large file](@/advanced/large-files.md)
for how to reuse those bytes. The default mapped read also copies the
entry through `read`.

## Mount and remove the pack

[Write a loader](@/advanced/custom-asset-pipelines.md) adds the game
code to this file. It calls `ctx.assets.mount("hill", pack)?` once,
before requesting the level. Choose at least two characters from
lowercase letters, digits and hyphens. The engine reserves `user`,
`app`, `http`, `https`, `file`, `data` and `blob`.

For a [player file](@/concepts/player-content.md), first load the
whole pack with `load_binary`. Once ready, take the bytes, unload that
binary handle and give the bytes to `Pack::open`. The pack owns the
buffer. Each source call must finish before returning, even on the
browser's main thread. Keep packs small enough for that buffer plus
the copies returned by reads.

When switching packs under the same name:

1. Stop starting loads. Wait for the level and its map to finish.
   A loader still running could ask for another file after the switch.
2. Keep the handles you need for cleanup. Unload the level and each
   map or range you own once other users have finished with them.
3. Call `ctx.assets.unmount("hill")`. It returns `false` if the name
   was already absent. Mount the replacement and request its level.

Mounting again also replaces the source directly. Neither operation
clears cached handles. If the old map comes back, check for a cached
request. A read already queued keeps its original source alive. A
fresh uncached request after removal fails until you mount again.
