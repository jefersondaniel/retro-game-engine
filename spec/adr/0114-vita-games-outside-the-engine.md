# 0114. Vita games are made outside the engine's repository

- Status: Accepted
- Date: 2026-12-31
- Amended by: [0115](0115-new-crates-are-published-in-beta.md) (`rge-vita` is published)

## Context

[0106](0106-playstation-vita-host.md) made the Vita host for the example games:
not published, packaged only by a script that knows their names, and with every file in
the package. A game of its own could not use it. A player had no word of what was
wrong either: a program that failed to start closed within a second.

## Decision

- `rge-vita` stays outside `engine::run!`, as `rge-sunxi` does: a game's Vita program
  depends on it and calls `engine_vita::run::<G>()`. The crate is not on crates.io: the
  program takes it from the engine's repository, and `rge-engine` with it.
- `engine_vita::run_from::<G>(content_root)` reads the game's files from a folder
  on the memory card in place of the package, for files the player brings. "Content
  root" is the name `cargo rge` and the libretro host use. The game names the folder in
  its code: a Vita program gets no arguments. A missing folder is an error. Everything
  the game loads comes from there, its own assets too, as the host has no `user://` yet.
- An error that ends the game, or a panic on its thread, stays on the screen until a
  button is pressed, as LÖVE does (`love.errorhandler`, love2d/love@ef388d4). The text is
  also written to `ux0:data/rge/last-error.txt`. The session has ended by then and has
  written the saved data. Drawing the screen needs neither the renderer nor the heap, so
  the text is shown before it is written. The script builds every program with
  `panic = "unwind"`, which this needs, whatever the game's profile says. A panic on another thread is only
  logged, and caught where the engine catches it, as on every host.
- `scripts/vita/build.sh --game <folder> [-p <package>]` packages a game, in the way it
  packages the examples. Its settings are in the program's Cargo.toml, under
  the names `cargo rge` uses: `title-id` (no default), `label` and `icon` in
  `[package.metadata.rge.vita]`; `assets` and `content-root` in
  `[package.metadata.rge]`. There is no `cargo rge vita` while the host is
  experimental.
- A package asks for 365 MiB of main memory in place of the usual 256: `ATTRIBUTE2` is
  written as 12, whatever VitaSDK's `vita-mksfoex` writes by itself. cargo-vita and the
  [Godot port](https://github.com/WolffsRoom/godot4-psvita) ask for the same. Images go
  to main memory when the 112 MiB of video memory are full, and that is what the other
  109 MiB are for.
- The changed copies of the network libraries are used only for a game that links them.
  They replace the originals through Cargo's path overrides. A changed lock file also
  changed the versions of the standard library's own crates, which then did not build.
  Cargo does not mean overrides for a copy with other dependencies, and `rtc-shared`'s
  has one less: it works with the nightly the script names. The lasting way is to make
  that change in `rtc-shared` itself.

## Consequences

- The crate's version and the scripts' go together: a game takes the script from the
  engine's tag of the version it depends on. The linker script is there, not in
  the crate.
- Two games with one title id replace each other on a console, and nothing here can
  tell. That is why there is no default.
- A failed allocation still closes the program without a word. Rust's hook for it is not
  stable.
- With the larger memory no other application runs beside the game, and the web browser
  and the store cannot open over it, as Unity documents for the same setting. Nobody here
  has seen either amount on a console.
- A game that needs more than the 160 MiB heap cannot ask for it. Nothing has shown a
  need.
