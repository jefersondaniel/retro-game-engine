# 0098. Whole files can load mapped, as `FileBytes`

- Status: Accepted
- Date: 2026-11-25

## Context

`load_binary` reads a file into the heap and `take_binary` moves that
`Vec<u8>` to the game (ADR 0047). A game with large content decodes
sprites and plays sounds from whole files it keeps for a scene: 120 to
180 MB of them, measured on desktop with a heap profiler. On a 1 GB ARMv7
phone running the libretro core, its process held 320 to 425 MB where
about 200 MB fits. Ranged reads (ADR 0048) avoid holding a file, but only
for formats read by offset, and each read is a request. A read-only
mapping costs no heap: the system reads pages in when touched and drops
them under pressure, since the file still has them.

Precedent: no engine we read maps asset files. Godot (25d0522,
`core/io/file_access.cpp` `get_file_as_bytes`), Bevy (93af76a,
`bevy_asset/src/io/file/file_asset.rs`, `io/android.rs`), LÖVE (def2451,
`modules/filesystem/File.cpp`, through PhysFS, which reads too), SDL
(eec85ef, `SDL_LoadFile_IO`) and miniquad (39c928f, `fs.rs`) read whole
files into a buffer, and on Android read assets with `AAsset_read` or
`AAsset_getBuffer`; none calls `AAsset_openFileDescriptor`. Godot stores
already-compressed types uncompressed in its APKs, noting Android can then
map them (`platform/android/export/export_plugin.cpp`,
`_should_compress_asset`). libretro-common (ae22deb,
`vfs/vfs_implementation.c`) maps a file read-only when a core opens it
with `RETRO_VFS_FILE_ACCESS_HINT_FREQUENT_ACCESS`, and reads it when the
size doesn't fit or the mapping fails. This decision follows that shape:
mapping is asked for, read-only, and falls back to reading.

## Decision

- `Assets::load_binary_mapped(path)` and `load_optional_binary_mapped`
  return a `BinaryAsset`; `Assets::take_binary_mapped(asset) ->
  Result<FileBytes>` takes it. `binary_status`, `binary_error` and
  `unload_binary` work as for other binary loads. Mapped loads of a path
  share a handle under their own key, apart from `load_binary` and
  `load_binary_range`, and run no loader, as ranged reads don't.
- `FileBytes` derefs to `[u8]`, is `Clone` (shared) and `Send + Sync`,
  and `is_mapped()` says whether it is a mapping or the heap buffer the
  read produced, moved without a copy. The mapping goes with the last
  clone. `engine-core` holds a host's mapping behind the doc-hidden
  `MappedFile` trait, as it holds a browser's `HeldFile`.
- What each take hands over:

  | Loaded with | `take_binary` | `take_binary_range` | `take_binary_mapped` |
  |---|---|---|---|
  | `load_binary` | the bytes | the whole file | the bytes, on the heap |
  | `load_binary_range` | the range | what was fetched | the range, on the heap |
  | `load_binary_mapped` | `BinaryAssetMapped` | `BinaryAssetMapped` | the bytes |

  A mapped load refuses the first two on every host, mapped or not, and
  stays to be taken: nothing copies a mapping to the heap, and a game
  behaves the same where nothing maps.
- `AssetSource::read_mapped(path) -> Result<FileBytes>` answers it; the
  default calls `read`. `SubfolderSource` passes it to its inner source.
  `DirectorySource` maps with a function its host gives
  (`mapping_files_with`, ADR 0099).
- What a mapped load returns, by host:

  | Host and source | `FileBytes` |
  |---|---|
  | Desktop content, `app://`, `user://` | mapped |
  | iOS content, `app://` (a folder of it), `Documents` | mapped |
  | Android `user://` (external files directory) | mapped |
  | Android APK asset stored uncompressed (`app://` too) | mapped, through the APK's descriptor |
  | Android APK asset compressed | heap, read once at its size |
  | libretro content and `user://` | mapped |
  | The GPU-less stick host's content (ADR 0092) | mapped |
  | Web: origin, `app://`, `user://` | heap, the fetched response |
  | A source the game mounted, unless it overrides `read_mapped` | heap |

- An APK asset maps from the descriptor, offset and length
  `AAsset_openFileDescriptor64` gives (`ndk` 0.9 `open_file_descriptor`);
  the descriptor and the asset close once mapped, so `FileBytes` holds no
  `AAsset`. A compressed asset has no descriptor. `build_apk.sh
  --no-compress EXT` stores files with that extension.
- When mapping fails (`host::map_or_read`): an empty file is empty bytes,
  never mapped; a file larger than the address space fails; a mapping
  refused for want of memory (`OutOfMemory`, on a 32-bit host mostly
  address space) fails the load, since reading the file would need the
  same space; any other failure reads the file and logs a warning.

## Consequences

- Measured: on desktop Linux a 48 MiB file loaded mapped and read raised
  `RssFile` by 48.1 MiB and `RssAnon` by 0.0 (`load_binary`: `RssAnon`
  +48.0); on a Galaxy J2 Core a 32 MiB stored asset at an offset 1,880
  bytes past a page mapped as 32,772 kB of `base.apk`, private clean.
- In a browser a mapped load saves nothing: games read large files in
  ranges where `is_mapped()` is false.
- A page not in memory is read from the disk when the game first reads it,
  in whatever frame that is. So the host asks the system to read a mapped
  file ahead as soon as it is mapped (`MADV_WILLNEED` on Unix): the pages
  arrive without the game waiting, as a whole read left them, but as cache
  the system can drop. The load worker that maps the file may wait while
  the system queues the reads, and a file larger than the memory left is
  read all the same, pushing other cache out: on a host with little memory
  that is the price of the first read not waiting in a frame. Once it has dropped them under pressure, reading
  them again waits for the disk; a game that decodes from a mapped file
  during play should do it ahead of the frame that shows the result. Seen:
  single frames of 37 to 80 ms decoding from a mapped file whose pages had
  been dropped, against 7 ms with them in memory (desktop, an SSD).
- A mapped file must stay as it is. Another program truncating it makes a
  read crash the game (`SIGBUS` on Unix); Windows refuses to delete or
  replace a file while any clone lives. Files the game rewrites, such as
  its own `user://` files, load with `load_binary`.
- Mapped bytes are address space: on a 32-bit host 180 MB of 3 GB, and a
  scene's files mapped before the last scene's drop can run out.
- A loader's dependencies (`LoadDeps`) have no mapped load yet; a game
  loads such files from game code.
