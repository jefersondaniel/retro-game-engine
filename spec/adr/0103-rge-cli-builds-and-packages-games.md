# 0103. `rge-cli` builds and packages games, from the game's own folder

- Status: Accepted
- Date: 2026-11-29
- Amends: [0102](0102-crates-io-and-github-pages.md) (one tool is published) and [0039](0039-asset-sources-and-queries.md) (the index writer)

## Context

Games now depend on `rge-engine` from crates.io instead of living in a clone
of this repository. Browser builds were three commands against
`examples/wasm/`, and Android and iOS packaging are bash scripts that `cd` to
the repository root, take the content root to be that root, and guess build
outputs from the package name ([0027](0027-ios-app-host.md)). A game in its
own folder has neither. bevy_cli (`64f04b5`) builds and serves web bundles
from the package's `assets/` and `web/` folders and checks wasm-bindgen's
exact version; trunk and wasm-pack download wasm-bindgen; cargo-apk and
cargo-quad-apk read `[package.metadata.*]` and resolve assets against the
manifest's folder; Godot's and LÖVE's content root is the project folder.

## Decision

- **The tool.** `tools/rge-cli`, published as `rge-cli` with the workspace
  version (same release train as the engine), installs the Cargo subcommand
  `cargo-rge` (`cargo rge <command>`, or `cargo-rge <command>`). It depends
  on no engine crate: it runs Cargo and wasm-bindgen as programs. Inside this
  repository `.cargo/config.toml` aliases `cargo rge` to the workspace's copy,
  built for the host (`--target host-tuple`) whatever `build.target` says.
- **The game.** `cargo metadata` with `--manifest-path` and `-p`: `-p`, else
  the member whose manifest `--manifest-path` names; for a virtual manifest
  or none, the member whose folder holds the current directory, else the only
  member depending on `rge-engine`; several are an error that lists them.
  Every later Cargo run names that manifest and package.
- **Content root.** The selected package's folder, where `cargo run
  --features native` reads from when started there. `[package.metadata.rge]
  content-root = "<path from the manifest's folder>"` moves it; this
  repository's examples set it to the repository root, so their
  `examples/assets/...` paths keep working.
- **Metadata.** `[package.metadata.rge]`: `assets` (content-root-relative
  folders to bundle, default `assets` when it exists; `--assets DIR`
  replaces the list), `content-root`, `app-dir` (the `app://` folder,
  relative to the manifest's folder, [0074](0074-program-files-app-source.md)).
  Asset paths may not be absolute, contain `..`, or start with `app/`. Unknown
  keys are warned about, not refused.
- **Built files** come from Cargo's `compiler-artifact` messages
  (`--message-format=json-render-diagnostics`), so `[lib] name`, `[[bin]]`
  names and target directories need no guessing.
- **wasm-bindgen.** Before compiling, the version the game links is read from
  `cargo metadata --filter-platform wasm32-unknown-unknown` with the build's
  `--features`; the executable
  (`--wasm-bindgen PATH`, else the `PATH`) must report exactly that version,
  or the command stops with both versions and `cargo install
  wasm-bindgen-cli --version X --locked`. The tool never downloads or
  installs anything.
- **`cargo rge web`** writes `<target dir>/rge-web/<package>/` (`--out`
  replaces it). The tool deletes only a path it created in this run or
  recorded in the destination's journal (`<out>.rge-journal`, written
  before the path is created), and only after checking at that moment that
  it is empty or holds its marker; nothing is found by name patterns, so
  look-alike folders of other exports are never touched. A run holds a lock
  on `<out>.rge-lock` while it builds (released before `--serve`), builds
  the whole export in its own `<out>.rge-staging-<id>` (marked
  `.rge-web-staging`), and only when every step succeeded moves the old
  export aside intact (after checking again that it is one), moves the new
  one in and deletes the old one, moving the old one back if the new one
  cannot move in. Under the lock, a run acts on its journal: it deletes the
  staging folders listed there and, when `<out>` is missing, restores the
  last backup listed. `<out>` is resolved following symbolic links before
  each `..` and used as resolved for every write; it may not overlap the
  asset, `app-dir` or `web/` folders (existing or not) or lie in Cargo's
  target directory outside `<target>/rge-web/`, where Cargo writes its own
  files. The export holds:
  `index.html`, wasm-bindgen's complete `--target web` output in `pkg/`
  (`game.js`, `game_bg.wasm`, `snippets/`), the asset folders at their
  content-root-relative paths, an `asset-index.txt` of those assets only, and
  `app/` with its own index when `app-dir` is set. A game's `web/` folder
  is copied into the export root with its dotfiles (styles, icons,
  `.well-known/`; a name the export holds or generates, `app` included, is
  refused without regard to case, as a case-insensitive volume would merge
  them), and its `web/index.html` replaces the default
  page; that page must import `./pkg/game.js`
  and set `<meta name="rge-asset-base" content="./">` and `<meta
  name="rge-app-base" content="./app/">`, so the export works under any URL
  path. Without `app-dir` the base still points at the missing `app/`, so
  `app://` loads fail as missing instead of reading the content.
- **`--serve`** serves the export on 127.0.0.1:3000 (`--host`, `--port`)
  with tower-http's `ServeDir` on axum and tokio, the server bevy_cli uses:
  `HEAD`, `application/wasm`, `206` with `Content-Range`, and `416` with
  `bytes */<size>`, which ranged reads need ([0048](0048-honest-ranged-reads.md)).
  A hand-written server would need the same range rules kept correct by us.
- **`cargo rge asset-index <dir>`** replaces `scripts/asset_index.sh`: the
  same lines, sorted by bytes, hidden entries skipped, but symbolic links
  followed (a link back to a folder it is inside is an error).

## Consequences

- A game needs `cargo install rge-cli` and wasm-bindgen for the browser, and
  nothing from this repository. A wasm-bindgen upgrade in a game's lockfile
  asks for a matching install before the next build.
- Bundles contain only the declared folders: two members with an
  `assets/player.png` each bundle their own.
- The first publish of `rge-cli` needs an API token and then a trusted
  publisher, like any new crate (0102); `publish_crates.py` picks it up.
- The docs gallery keeps its own build (`build_wasm_gallery.sh`): its pages
  load `wasm/<example>/wasm_example.js` and share one asset tree, which an
  export per game would duplicate. Its wasm-bindgen version now comes from
  `Cargo.lock`.
- Android and iOS packaging move into `cargo rge` next, reusing the package
  selection, metadata, staging and artifact resolution; until then the
  scripts of 0027 stay, and `build_apk.sh` writes its index with this tool.
  The docs still teach the repository clone until those land (backlog:
  Packaging Commands In `rge-cli`).
