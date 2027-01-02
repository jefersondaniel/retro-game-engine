+++
title = "Put a game on the web"
description = "Export a release, add your own HTML page and serve it under /play/ with its assets and indexes."
weight = 85
+++

Give players a link like `https://example.com/play/`. They need a
browser with WebAssembly and WebGL. You need a static web server that
sends files when asked. The course game needs no server running Rust.

| Evidence | Scope |
| --- | --- |
| Artifact checked | Course release with the custom page below, its scripts, WebAssembly, pictures and content index |
| Feature observed | In a local browser test under `/play/`, the custom page showed the instructions, canvas and credits link. A player finished a round and every game file loaded under `/play/`. |
| Run on hardware | Earlier web builds ran on 32-bit ARM with Mali-G52 and on Mali-450 with WebGL 1. |
| Untested | This custom page on a public host or a physical phone |

Start with [the finished course game](@/tutorials/touch-controls.md#the-complete-game)
and its asset pack, or your own game with the
[Quick Start project layout](@/quick-start/_index.md). Run the commands
beside the game's `Cargo.toml`.

## Trying it locally

Install [the browser tools](@/quick-start/_index.md#3-run-your-game-in-a-browser)
including `cargo rge`. Add Rust's browser target once per toolchain.

```sh
rustup target add wasm32-unknown-unknown
cargo rge web --serve
```

If the command asks for `wasm-bindgen`, run the exact install line
it prints. This tool connects the compiled game to JavaScript and must
match the version your game links. Repeat the export.

Open `http://127.0.0.1:3000/`. Try starting a round. Use Ctrl+C
to stop the server. If the port is busy, add `--port 8080` and open
that port instead. The [web options](@/advanced/cli.md#web) also let
you choose which network address to listen on.

## What cargo rge web makes

The default destination is `rge-web/<package>/` inside Cargo's target
folder. Read the destination printed on success. A failed build can
leave an older game there. The exporter replaces the folder on the
next successful build, so keep all your edits in the project.

| In the export | Where it comes from |
| --- | --- |
| `index.html` | Built-in page or your own `web/index.html` |
| `pkg/game.js` and `pkg/game_bg.wasm` | The JavaScript loader and your compiled game |
| `pkg/snippets/` | JavaScript imported by the loader, including the worker bridge |
| `assets/` and `asset-index.txt` | Bundled content and a list of its files |
| `app/` with its own `asset-index.txt` | Optional files the game opens with `app://` |
| Other page files | Copied from `web/`, beside `index.html` |

The course uses the default `assets/` folder. Suppose your game also
loads levels from `levels/` and opens `app://fonts/menu.ttf`. Put the
font in `program/fonts/menu.ttf` beside the manifest and add these
settings to `Cargo.toml`. If the table exists, edit it in place.

```toml
[package.metadata.rge]
assets = ["assets", "levels"]
app-dir = "program"
```

The asset folders are relative to the
[content root](@/concepts/asset-paths.md). The program folder is
relative to the manifest. The export keeps `levels/` and puts the
font in `app/fonts/menu.ttf`. Skip these settings for the course game.

## Your own page

For a page with controls above the game and credits below it, make
a folder named `web` beside `Cargo.toml`. Save
[the complete page](../../downloads/web-index.txt) as `web/index.html`
or copy it here. The credits link uses the course asset pack.

```html
<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <meta name="rge-asset-base" content="./">
  <meta name="rge-app-base" content="./app/">
  <title>Collect coins</title>
  <style>
    body { margin: auto; max-width: 640px; background: #142236;
           color: white; font: 1rem system-ui; text-align: center }
    canvas { display: block; width: 100%; height: auto }
    a { color: #ffdd73 }
  </style>
</head>
<body>
  <p>Press Enter to start. Use the left and right arrows to move.</p>
  <canvas id="engine-canvas" width="640" height="360" tabindex="0"
          aria-label="Collect coins"></canvas>
  <p><a href="./assets/CREDITS.txt">Art and sound credits</a></p>
  <script type="module">
    import("./pkg/game.js")
      .then(({ default: init }) => init())
      .catch(error => console.error("Could not start the game", error));
  </script>
</body>
</html>
```

The browser loads the module relative to the page. Calling its default
export starts the game. The engine looks for a canvas with the ID
`engine-canvas`. If you omit it, the engine adds one at the end of
the body, which would put the credits above the game. The game sets
the tab title when it starts.

The two `meta` tags tell the engine where to look for files.
Keep both even if you only use one today. The exporter checks for
the names in the text. A typo in a value can pass without a warning.

You can add a stylesheet in `web/style.css` and link to `./style.css`.
Keep generated names like `pkg` and your asset folder names free.
Files copied from `web/` do not go into the game's asset index.

## Putting it online

First try the layout you intend to publish. Make a fresh `preview`
folder beside `Cargo.toml`. Leave it empty. With Python 3 installed,
run these commands from the game folder.

```sh
cargo rge web --release --out preview/play
python3 -m http.server 8000 --bind 127.0.0.1 --directory preview
```

On Windows you can use `py -3` in place of `python3`. The server
exposes only the preview tree. Open `http://127.0.0.1:8000/play/`.
Keep the final slash. Without it, unless the server redirects,
the browser resolves `./pkg/game.js` as `/pkg/game.js`.

Check the instructions, start a round and open the credits after
playing. [Inspect the requests and check a saved record](@/advanced/web-checks.md)
before stopping the server with Ctrl+C.

Upload the contents of `preview/play/` to the site's `play/` folder.
Include all of `pkg/`, both indexes if present, and any extra page
files. Leave the exporter's `.rge-lock` and `.rge-export` behind.
For a host that takes a zip, check that opening it shows `index.html`
immediately. A second `play/` inside the zip puts the page one level
too deep.

Serve JavaScript as JavaScript and WebAssembly as `application/wasm`.
Keep the folder layout and letter case intact. Publish the page,
code and data together so a cached loader doesn't point at missing
scripts. Repeat the checks at the published address.

### Keep the index beside the content

Open `preview/play/asset-index.txt`. Below the header, the course
coin has this entry. The number is its size in bytes.

```text
1233 assets/tiles/coin_gold.png
```

The path starts at the content base. There is no `play/` in it.
The optional program index would list `fonts/menu.ttf` without
`app/`. A normal export writes both required lists for you.

To host the course assets separately, copy the whole `assets/`
folder into a new folder named `media`. Run this from its parent.

```sh
cargo rge asset-index media
```

Upload `media/asset-index.txt` alongside `media/assets/`. Set
`rge-asset-base` to the address ending in `/media/` in the original
page and export again. A base ending in `/media/assets/` would
double the `assets` part. Update the credits link separately because
ordinary HTML links ignore the engine's tags. For another origin,
[configure cross-origin access](@/concepts/assets-loading.md#hosting-on-another-domain)
for the index and files. Rebuild the index whenever the content changes.

## What is different in a browser

The browser can hold sound until the player interacts, run worker
jobs on the page thread and keep records separately for each site.
Use [Check a web release](@/advanced/web-checks.md) to test each
before sharing the link.
