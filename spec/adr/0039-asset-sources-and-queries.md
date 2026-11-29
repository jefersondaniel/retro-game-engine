# 0039. Asset sources, path policy, metadata queries, and ranged reads

- Status: Accepted
- Date: 2026-10-31
- Amended by: [0103](0103-rge-cli-builds-and-packages-games.md) (`cargo rge asset-index` writes the index)

## Context

[ADR 0008](0008-custom-loaders-and-asset-paths.md) gave every game one
read-only, host-owned asset root with exact-case paths and no `..`. Games
that read content authored elsewhere (on case-insensitive filesystems, in
search lists, in large packed files, or supplied by the player) could not
ask whether a file exists, list a directory, read part of a file, or load
anything from outside that root. Packed and compressed formats vary by
game, so the engine should not pick one.

## Decision

- An asset path is `[source "://"] path`. No prefix names the game's own
  content. `user://` names content the player supplies. Any other prefix
  names a source the game mounts with `Assets::mount(name, source)`, where
  `source` implements the public `AssetSource` trait (read, ranged read,
  probe, list). Archives, compression, and other containers are game-side
  `AssetSource`s or loaders; the engine reads no archive format.
- Paths use `/`. `..` is allowed while it stays inside its source; a parent
  loader's relative dependencies stay in the parent's source.
- `GameConfig::asset_path_case` is `AssetPathCase::Exact` (default) or
  `Insensitive`. Insensitive folds deduplication keys to lowercase, and hosts
  resolve each path component case-insensitively: an exact match wins, a
  single folded match is used, and several folded matches are an error.
- `Assets::probe(path)` and `Assets::list(dir)` return handles to
  `AssetProbe` and `AssetListing`. They are fresh queries, never
  deduplicated. `Assets::load_binary_range(path, start..end)` reads part of a
  file, deduplicated by path and range; a range past the end is shortened.
- Hosts answer queries from the filesystem (desktop, iOS, libretro, user
  directories), the browser's origin private file system (web `user://`),
  game sources, or an asset index where the source cannot list itself (web
  origin, Android APK). The index is a UTF-8 file `asset-index.txt` at the
  source root, one `<size in bytes> <path>` line per file, `#` comments;
  `scripts/asset_index.sh` writes it. Without one, web probes use `HEAD`
  and listing fails with an error naming the missing index.
- Web reads ranges with HTTP `Range` (a `200` reply is sliced); other hosts
  seek.
- `user://` per host: desktop `--user-content <dir>` or
  `RGE_USER_CONTENT`, else `user-content/` in the working directory; iOS
  the app's `Documents`; Android the app's external files directory;
  libretro `<system dir>/<storage id>/`; web an origin-private directory
  that `HostEffect::ImportUserContent` (a file or folder picker opened on
  the next user gesture) and files dropped on the canvas fill.
  `Assets::user_content_revision()` changes after each import.
- Overrides for the game's own content: desktop `--content <dir>` or
  `RGE_CONTENT_DIR`; web `<meta name="rge-asset-base" content="...">`.
- `app://`, files shipped beside the program, came later
  ([0074](0074-program-files-app-source.md)).
- Libretro reads and decodes on two load threads, joined on unload, like
  native; the frame thread no longer blocks on loads.

## Consequences

- Games keep one loading model for bundled, player-supplied, and packed
  content; a zip or pak reader is a few lines of `AssetSource` around a
  crate the game chooses.
- `AssetSource`s run on load threads (and on the browser main thread), so
  they must be `Send + Sync` and fast; in-memory archives fit, slow
  decompression should happen once, up front.
- The web needs a deploy step (`asset_index.sh`) for listing and
  case-insensitive lookup of bundled content.
- Hot reload, labels, writable sources, and IndexedDB fallback for
  browsers without the origin private file system stay deferred.
