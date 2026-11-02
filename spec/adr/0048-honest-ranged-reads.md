# 0048. Ranged reads report what they fetched; the end of a file behaves the same everywhere

- Status: Accepted
- Date: 2026-11-02

## Context

`load_binary_range` (ADR 0039, whose ranged reads this refines) promised part
of a file but hid what that cost.
A web server that ignores `Range` sends the whole file for every range: on
Firefox each one is a new whole transfer (issue #32 measured 4 of 32 MiB for 4
ranges; Chrome reuses its cache unless the reply says `no-store`). Each reply
was also copied whole into wasm memory, which never shrinks. The APK source
read the whole asset for every range. A `206` from the wrong offset gave the
game wrong bytes with no error, and a range at the end of a file was empty on
native but failed on the web.

Precedent: Godot (95c0fa5, `platform/android/file_access_android.cpp`) and LÖVE
(ef388d4, `src/common/android.cpp`) seek APK assets with `AAsset_seek`. Bevy
(ae61521) has no ranged reads, but `Reader::seekable` lets a reader refuse, so a
game can learn what a reader can do. None of them reports that a server ignored
`Range`, so that part is this engine's own decision.

## Decision

- **`Assets::take_binary_range` returns a `BinaryRange { start, bytes,
  file_length: Option<u64> }`**: everything the read fetched, at least the
  range and up to the whole file. `get(range)` answers for any part it holds,
  and `is_whole_file()` says whether it is everything. `take_binary` still
  returns exactly the range. Rejected: a query saying the range was ignored,
  since acting on it takes another whole read, which on Firefox is another
  whole transfer.
- **The choice is made at take time, so a plain slice costs no wasm memory.**
  The browser keeps a whole reply in its own memory as a `HeldFile` until the
  asset is taken or unloaded. `take_binary` releases it, having copied only the
  range; `take_binary_range` copies it once.
- **`AssetSource::read_range` returns a `BinaryRange`.** The default answers with
  the whole file it had to read. The engine checks every answer: one that does
  not cover the range, or falls short of a known file length, fails the load. A
  short answer of unknown length means the end of the file, and sets the length.
  `BinaryRange::from_slice` replaces `slice_range` for sources holding files in
  memory.
- **The end of a file:** a range past the end is shortened, one starting exactly
  at the end is empty, and one starting past it fails with `AssetRangePastEnd {
  path, range, file_length }`, on every host and in place of `AssetLoadFailed`,
  as `AssetNotFound` does (ADR 0047). On the web a `416` is told apart using
  `Content-Range`, then `asset-index.txt`, then `HEAD`. If none gives a length,
  the range counts as past the end, with `file_length: None`.
- **`206` replies are checked.** A readable `Content-Range` starting elsewhere
  fails the load. A `206` or `416` marked with a `Content-Encoding` cannot be
  used, since its offsets count compressed bytes, so the read fetches the whole
  file without `Range`, and it arrives like an ignored `Range`.
- **`ApkSource` seeks**, with `AAsset_seek64` through the `ndk` crate.
  `build_apk.sh --no-compress EXT` stores chosen extensions uncompressed. aapt2
  compresses most assets by default, and seeking a compressed asset inflates
  from its start: reading 64 KiB at offset 31 MiB of a 32 MiB asset that
  compresses to 57% took 650 ms on a moto e5 play and 900 ms on an API 22 device,
  against one frame when stored. A whole read took 800 ms and 1000 ms.
  Which files to store is up to each game, as it trades APK size for time.

## Consequences

- A game reading many small ranges finishes in one transfer on any server, by
  keeping what `take_binary_range` returned, and reads the file's length when
  it is known.
- The trait change means game sources overriding `read_range` wrap their bytes
  in `BinaryRange::new`. Ranged reads skip loaders, since part of a file is raw
  bytes.
- A whole reply held for a game that has not taken its asset yet stays in memory:
  in the browser's on the web, the game's on hosts where a source had to read the
  whole file. Games should take or unload ranged reads promptly.
- A cross-origin server must send `Access-Control-Expose-Headers: Content-Range,
  Content-Encoding` for these checks and for `file_length`. Without it a wrong
  offset goes unnoticed, and a compressed `206` fails to decode, failing the load.
- A server that answers a `416` with the compressed length and no
  `Content-Encoding` can report a false `AssetRangePastEnd`.
- Aborting a reply once it turns out to be whole, and keeping files open between
  reads, are deferred (backlog: Ranged Read Refinements).
