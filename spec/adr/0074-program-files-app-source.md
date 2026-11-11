# 0074. `app://`: files shipped beside the program

- Status: Accepted
- Date: 2026-11-11

## Context

A path names a source ([0039](0039-asset-sources-and-queries.md)): the
game's content, `user://` for player content, or a source the game mounts.
A program can also have files of its own that aren't its content: a
Japanese font that only Japanese text needs, a sound bank for one mode. Such
a file can be several megabytes. Compiled into the program, every player
downloads it, though in a browser most never use it; put in the content,
it mixes with files the game didn't write, as when the content is the
player's own game data.

Other engines keep the program's files apart and load them on demand. Unity
ships `StreamingAssets` beside the player and fetches them over HTTP in
WebGL builds. Bevy names asset sources (`embedded://`, sources a game
registers) under one asset server. Godot separates `res://` from `user://`;
its web export fetches the pack once at start-up. The engine already
fetches content on demand in a browser, so a source served the same way
needs no new loading model.

## Decision

- `app://` is a reserved source, like `user://`: a game can't mount one by
  that name. Paths, case and relative dependencies follow 0039.
- Each host serves it from where a program keeps files beside itself:
  - desktop: `--app-dir <dir>`, else `RGE_APP_DIR`, else the executable's
    directory;
  - iOS: `app/` in the bundle; Android: `assets/app/` in the APK. Both are a
    folder of the package that already holds the content
    (`SubfolderSource`);
  - web: `<meta name="rge-app-base" content="...">`, else the page's own
    directory, fetched like the content, with an `asset-index.txt` of its
    own for listings and case-insensitive lookups;
  - libretro: none. A core is one library that a frontend installs alone.
- A load from a source the host lacks fails with
  `AssetSourceUnavailable { path, source_name }`, not `AssetNotFound`, so a
  game can tell "this host can't have the file" from "the build forgot it".
  `user://` on a host without player content keeps its `AssetNotFound`, as
  games already expect.

## Consequences

- A game can ship a large, rarely needed file once per platform: compiled in
  where the program is already one download (libretro, or wherever it
  chooses), fetched on demand in a browser.
- On iOS and Android the content's listing of its root shows the `app`
  folder, since both share a package.
- A game that reads `app://` on libretro must have a fallback; the error
  says so rather than naming a missing file.
