# rge-cli

Builds and packages games made with
[`rge-engine`](https://crates.io/crates/rge-engine). It installs a Cargo
subcommand, `cargo rge`:

```sh
cargo install rge-cli --locked  # needs Rust 1.91 or newer
cargo rge web --serve          # build for the browser and open http://127.0.0.1:3000/
cargo rge asset-index site/    # write site/asset-index.txt for content you deploy yourself
```

Run it from the game's folder, or name the game with `--manifest-path` and
`-p`. Desktop and libretro builds need no tool: `cargo run --features native`
and `cargo build --features libretro --lib`.

## The game's settings

```toml
[package.metadata.rge]
# The folders the game loads from, relative to the content root (default:
# `assets`, when it exists). `--assets DIR` replaces the list.
assets = ["assets"]
# The directory asset paths are relative to, relative to this manifest's
# folder (default: this folder, where `cargo run` reads from).
# content-root = "."
# Files the game loads through `app://`, relative to this folder.
# app-dir = "app"
```

## `cargo rge web`

Builds the game's library for `wasm32-unknown-unknown`, runs `wasm-bindgen`
and writes one directory, by default `target/rge-web/<package>/`:

| Path | What |
|---|---|
| `index.html` | the page; a game's own `web/index.html` replaces it |
| `pkg/game.js` | wasm-bindgen's output, with `game_bg.wasm` and `snippets/` |
| `assets/…` | each asset folder at its content-root-relative path |
| `asset-index.txt` | the listing of those assets |
| `app/…` | the `app://` files, with their own `asset-index.txt` |
| anything else in `web/` | copied as it is, dotfiles too: the page's styles, icons and scripts |

rge owns the export folder: it empties and rewrites it, so don't keep your
own files in it. A folder that holds other files is refused the first time.
The next export is assembled in `.rge-stage/` inside it and replaces the
current contents only when the whole build succeeded, so a failed build
leaves the last good export in place. Concurrent runs take turns: one
build at a time per target directory (Cargo writes the `.wasm` to one
path) and one export at a time per folder.

The directory works at any URL path. A game's own page must import
`./pkg/game.js` and set `<meta name="rge-asset-base" content="./">` and
`<meta name="rge-app-base" content="./app/">`.

`wasm-bindgen` must be exactly the version the game links (from its
`Cargo.lock`). If it is not, the command stops before building and prints the
`cargo install wasm-bindgen-cli --version '=X' --locked` line to run; it never
downloads anything. `--wasm-bindgen PATH` picks another executable.

`--serve` serves the directory on 127.0.0.1 (`--host`, `--port`), with the
byte ranges the engine's browser host reads.

The [documentation](https://jefersondaniel.com/retro-game-engine) covers the
engine. The source is on
[GitHub](https://github.com/jefersondaniel/retro-game-engine).

Licensed under either of the [Apache License, Version 2.0](LICENSE-APACHE) or
the [MIT license](LICENSE-MIT), at your option.
