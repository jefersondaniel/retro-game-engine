+++
title = "Browser games"
weight = 85
+++

In a browser, your game runs as WebAssembly inside a web page. The game code
is the same as on the desktop; `cargo rge web`, from
[`rge-cli`](https://crates.io/crates/rge-cli), builds it into a folder that
any web server can serve. This page covers what that folder holds, how to
use your own page, and how to put the game online. The
[Quick Start](@/quick-start/_index.md#3-run-your-game-in-a-browser) covers
the first build. [Share your game](@/tutorials/share-your-game.md#try-a-copy)
walks through testing a release outside the game folder and under
a subfolder of a site.

## What `cargo rge web` Makes

Run it in your game's folder. It compiles the game's library for the
`wasm32-unknown-unknown` target, runs `wasm-bindgen`, and writes one folder,
`target/rge-web/<package>/`:

| Path | What |
|---|---|
| `index.html` | The page. Your own `web/index.html` replaces it |
| `pkg/game.js` | The JavaScript that loads the game, with `game_bg.wasm` (the game) and `snippets/` beside it |
| `assets/…` | Your asset folders, at the same paths as in your game's folder |
| `asset-index.txt` | The list of those files, which the game reads to list folders and to match names without regard to case |
| `app/…` | Your `app://` files, when `app-dir` names their folder ([Program files](@/concepts/assets-loading.md#program-files-app)) |
| anything else in `web/` | Copied as it is: your page's styles, icons and scripts |

`cargo rge` owns this folder: each build empties and rewrites it, so keep
nothing of your own there. A failed build leaves the last good one in place.
`--out DIR` writes somewhere else, and `--release` makes the smaller, faster
build you publish.

By default the folder called `assets` is bundled. A game that loads from
other folders lists them in its `Cargo.toml`, and `app/` is only made when
the game names its `app://` folder:

```toml
[package.metadata.rge]
assets = ["assets", "levels"]
app-dir = "app"   # the folder of app:// files, copied to app/
```

## Trying It Locally

```bash
cargo rge web --serve
```

builds the game and serves the folder at <http://127.0.0.1:3000/> until you
press Ctrl+C. `--port` picks another port. `--host 0.0.0.0` lets other
devices on your network open it, such as a phone at
`http://<your computer's address>:3000/`. Browsers refuse to run WebAssembly
from a page opened as a file, so always open it through a server.

The server answers the partial reads (HTTP `Range`) that the engine uses for
[reading part of a big file](@/concepts/assets-loading.md#reading-part-of-a-big-file),
as production servers do.

`wasm-bindgen` must be exactly the version your game links, which Cargo
wrote into your `Cargo.lock`. When it is missing or another version, the
command stops before building and prints the `cargo install` line to run.

## Your Own Page

The default page shows the game in the middle of a dark page. To change it,
create a `web/` folder next to `Cargo.toml` with your own `index.html`. The
page must do three things:

```html
<!doctype html>
<html lang="en">
  <head>
    <meta charset="utf-8" />
    <!-- Where the game's files and app:// files are: beside this page. -->
    <meta name="rge-asset-base" content="./" />
    <meta name="rge-app-base" content="./app/" />
    <title>My Game</title>
  </head>
  <body>
    <!-- Optional: the engine draws here, or adds a canvas of its own. -->
    <canvas id="engine-canvas"></canvas>
    <script type="module">
      import("./pkg/game.js").then(({ default: init }) => init());
    </script>
  </body>
</html>
```

- **Import `./pkg/game.js`** and call its default export, which starts the
  game.
- **Set `rge-asset-base` to `./`**, so the game loads `assets/…` from beside
  the page, and **`rge-app-base` to `./app/`**. Without them the game looks
  for its content at the root of the web site, which only works when the page
  is at the root, and for `app://` files in the page's own folder.
  `cargo rge web` warns when your page lacks one.
- **Optionally** give a `<canvas id="engine-canvas">` for the engine to draw
  in, so your CSS can place and size it. Without one, the engine adds a canvas
  at the end of the page.

Everything else in `web/` (a stylesheet, a favicon, a `.well-known/` folder)
is copied next to the page. Keep the names the export uses for itself, such
as `pkg` and `assets`, free.

## Putting It Online

Upload the contents of `target/rge-web/<package>/` (built with `--release`)
to any static web host. The folder works at any address, at the root of a
site or in a subfolder such as `https://example.com/games/my-game/`, because
every path in it is relative to the page. Hosts that take a zip file, such as
game portals, want the folder's contents zipped with `index.html` at the top.

What the web server should do:

- **Send `.wasm` files as `application/wasm`.** Most servers do. With another
  type the game still starts, a little slower, and the console shows a
  warning.
- **Answer `Range` requests**, if your game reads parts of big files. Most
  production servers do; without it each partial read downloads the whole
  file ([What it really costs](@/concepts/assets-loading.md#what-it-really-costs)).
- **Allow two headers across domains** if your files are served from another
  domain than the page
  ([Hosting on another domain](@/concepts/assets-loading.md#hosting-on-another-domain)).

To serve the game's files from somewhere else, such as a CDN, point
`rge-asset-base` in your page at that address instead of `./`, and upload the
asset folders there. That location needs its own `asset-index.txt`:
`cargo rge asset-index <folder>` writes one for the files in a folder.

## What Is Different In A Browser

Browsers start sound only after the player clicks, taps or presses a key,
allow fullscreen only in answer to one, and lose `println!` output.
[Platforms](@/concepts/host-targets.md#what-behaves-differently) lists these
and what a game does about each. [Logging](@/concepts/errors-logging.md#where-to-look)
shows how to print messages to the browser's developer console.
