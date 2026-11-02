# 0047. Missing assets fail with `AssetNotFound`; `take_binary` returns the bytes

- Status: Accepted
- Date: 2026-11-01

## Context

A failed load only said that it failed. Every host formatted "not found"
into a message, and `AssetLoadFailed` wrapped it, so a game looking for a
file in several folders (player mods first, then its own files) could not
tell a missing file from a broken one without probing first, which costs a
`HEAD` request per miss on the web without an `asset-index.txt` (issue #25
item 5).

`take_binary` returned a `StreamPayload` over a `Vec<u8>` the engine already
held, and games read it into a second `Vec`, holding every whole file twice
for a moment (item 6).

Precedent: Bevy (ae61521) reports `AssetReaderError::NotFound(PathBuf)`
apart from I/O errors, maps HTTP 404 to it, and leaves other statuses and
network failures as errors (`crates/bevy_asset/src/io/mod.rs`). Godot
(95c0fa5) returns `ERR_FILE_NOT_FOUND` from `ResourceLoader`
(`core/io/resource_loader.cpp`). LÖVE (ef388d4) raises a string error.

## Decision

- **`AssetNotFound { path }`** (public, in the prelude) is the error of a
  load whose file does not exist. A failed handle holds it in place of
  `AssetLoadFailed`, with the path as the game wrote it, including a
  `user://` or `name://` prefix; games test `error.is::<AssetNotFound>()`.
- **What is missing**, on every host: an I/O `NotFound` or `NotADirectory`
  and a case-insensitive lookup with no match (desktop, iOS, libretro and
  `user://` directories); a directory an `asset-index.txt` lacks; an APK
  asset that does not open; an HTTP 404 or 410 on the web; a browser
  `user://` file or folder that is not there; `user://` on a host without
  player content. Everything else stays a failure: permission errors,
  network errors, other HTTP statuses, decode errors.
- **Only the requested path.** `CompletedLoad::failed_error` keeps an
  `AssetNotFound` unwrapped only when it names the requested path. A
  loader's missing dependency is wrapped in `AssetLoadFailed`, because the
  asset that failed exists.
- **Sources.** `AssetSource::read`, `read_range` and `list` return
  `AssetNotFound` for a path the source does not have; games' own sources
  follow the same contract. `probe` still answers `Ok(None)`.
- **`take_binary` returns `Vec<u8>`**: the loader's buffer, moved out
  without a copy. `Arc<[u8]>` was rejected because building it from a `Vec`
  always copies. Games wrap the bytes in `std::io::Cursor` to stream them.

## Consequences

- Folder searches load directly and move on when a load fails with
  `AssetNotFound`; each miss still logs a warning, which is how mistyped
  paths show up.
- A whole binary file is in memory once on native hosts, and once in wasm
  memory (plus the browser's own buffer until it is collected) on the web.
- A static web server that answers missing files with `200` and an HTML
  page (a single-page-app fallback) cannot be detected.
- Pictures, sounds and fonts still report errors as strings, so they cannot
  report `AssetNotFound` yet (backlog: Typed Errors For Pictures, Sounds And
  Fonts).
