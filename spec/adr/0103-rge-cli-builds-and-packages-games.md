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
  replaces it). The tool owns the export folder, as trunk owns `dist/`
  and Cargo `target/`: rge empties and rewrites it, and nothing beside it
  is created, renamed or deleted. First use is unambiguous: the folder must
  be missing, empty, or hold the marker `.rge-web-export` as a regular
  file; a folder with other files is refused before anything is written.
  Cargo writes a package's `.wasm` to one path for every build, so two
  runs could export each other's code: a run holds the build lock
  `<target>/rge-web/.build-lock` from before `cargo build` until
  wasm-bindgen has read the artifact. It then locks `<out>/.rge-lock`,
  always after the build lock, so runs never wait on each other in a
  cycle; both are released before `--serve`, and commands packaging other
  artifacts (an APK) are to take the same build lock. A run assembles
  the next export in `<out>/.rge-stage/`, and only
  when every step succeeded removes the folder's other entries and moves
  the stage's in. A failure before that leaves the current export as it
  was; a failure while replacing names the path and the next run finishes
  the job. Removal never follows links (a link or Windows junction is
  removed as a link; folders go to std's `remove_dir_all`, which does not
  follow links even when one is swapped in mid-walk) and refuses a
  top-level entry on another filesystem; a mount deeper inside, or a bind
  mount of the same filesystem, is outside the guarantee. All checks on
  `<out>` run before the wasm-bindgen preflight and write nothing.
  `<out>` is resolved following symbolic links before each `..` and used as
  resolved for every write; it may not overlap the asset, `app-dir` or
  `web/` folders, or the default `assets/` when discovery applies
  (existing or not), or lie in Cargo's target directory
  outside a folder under `<target>/rge-web/`, where Cargo writes its own
  files. Paths are compared component by component without regard to
  case, since on a case-insensitive volume `Assets/dist` is inside a
  missing `assets/`; on a case-sensitive filesystem that only also refuses
  a name differing from an input's in case. The export
  holds:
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
- An export can be replaced partially, not atomically: a failure while
  swapping contents leaves a mixed folder until the next run. Replacing the
  whole folder in one rename was tried and dropped: every review round
  found a rarer case (concurrent runs, look-alike names, crashes mid-swap)
  needing more machinery beside the folder, where the tool does not own
  the files. Owning one folder, as trunk and bevy_cli do, keeps the rules
  checkable.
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
