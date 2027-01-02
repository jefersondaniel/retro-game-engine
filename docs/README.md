# Documentation Site

The public documentation is a Zola site. Public content lives under the approved
roots: `/quick-start`, `/concepts`, `/examples`, `/advanced`, `/tutorials`, and
`/reference`. See [ADR 0029](../spec/adr/0029-releases-and-docs-deploys.md).

Run commands from the repository root with `CARGO_BUILD_JOBS=2`. For initial
setup and API extraction, follow the compiler reference instructions below.

Useful commands (the build is for a local preview: without `--base-url`, links
point at the deployed site):

```bash
cargo run -p docs-generator -- generate
cargo run -p docs-generator -- check
zola --root docs build --base-url http://127.0.0.1:8000
cargo run -p docs-generator -- reference-stage
python3 scripts/pack_tutorial_assets.py
python3 -m http.server --directory docs/public 8000
./scripts/check_docs.sh
```

Runnable wasm gallery artifacts are deployment output, not source. Build them
with:

```bash
./scripts/build_wasm_gallery.sh
```

The script writes generated wasm-bindgen files under `docs/public/wasm/` after a
Zola build and mirrors committed `examples/assets/` into
`docs/public/examples/assets/`, where the gallery's games find their content:
each gallery page sets `rge-asset-base` to the site's base URL.

## Reader pages and the tutorial asset pack

The quick start and tutorials teach a game in its own folder, built on the
published crates (`rge-engine`, and `rge-cli` for `cargo rge`); reader pages
never assume a clone of this repository. Only the gallery's example pages
show commands for a clone, for running the repository's own examples.
Maintainer steps belong in this README, `CONTRIBUTING.md` and
`examples/README.md`; the generated [coverage matrix](coverage-matrix.md),
which maps guide sections to pages and evidence, is a repository file for
the same reason, not a site page.

Their pictures, sounds and font come from the tutorial asset pack,
[`tutorial-assets/`](tutorial-assets/README.md), which readers download as
`downloads/rge-tutorial-assets.zip` from the built site.
`scripts/pack_tutorial_assets.py` writes that file after the Zola build, so
run it before `site-check`. The snippet crates load the pack's paths
(`assets/...`) with the pack as their content root.

`snippets/course/00` to `07` hold the beginner course's game, one complete,
independent package per lesson: `00` is the quick start's game and each next
one is the lesson before it plus that lesson's change. The last lesson ships
`07` unchanged. A correction goes into the first package that has the code and
into every later one. Run one from the repository root with:

```bash
cargo run -p course-03 --features native -- --content docs/tutorial-assets
```

Two lessons have an intermediate game in the test build.

- `course/03/src/silent.rs` lets the reader collect coins and see the
  score before adding sound.
- `course/06/src/clock.rs` lets the reader win, lose and start another
  round before adding saved records.

When changing a shared rule, screen or level, check both the intermediate
stop and the finished checkpoint. Also assemble the reader's file at
each stop and try it with the normal desktop launcher.

Lesson 08 exports the finished game from 07. Keep its release tree in
step with the actual output of `cargo rge web --release`.

The optional counter in the performance guide comes from the
`scrolling-frame-cost` anchor in `snippets/reference-core/src/lib.rs`.
Try the experiment against the complete listing from 05.

The course's pictures are in `static/course/`, named by step: PNG captures of
those packages running, 640 x 360 or the page around it, and SVG drawings
made from the asset pack's art. They need retaking when the code they show
changes. A page links them relative to its own address, so they work under a
subpath: `../../course/01-walk.png` from a tutorial, `../course/00-window.png`
from the quick start.

The quick start's `Cargo.toml` names the engine's current version between
release-please's `x-release-please-start-version` and `x-release-please-end`
comments, which `release-please-config.json` lists, so each release updates
it; keep any other version number out of that block.

## Links and the base URL

The site may be served under a subpath (`base_url` in `config.toml`), so no
source links from the domain root:

- Markdown links to another page are Zola internal links to its file:
  `[Audio](@/concepts/audio.md#streaming)`, or `@/concepts/_index.md` for a
  section. Zola writes them under the base URL and fails the build when the
  page or the anchor is missing. The generator writes the same form.
- Templates use `get_url(path='@/…')` for pages and `get_url(path='site.css')`
  for files; `search.js` finds the search index beside itself.
- `cargo run -p docs-generator -- site-check`, run by `check_docs.sh` after the
  build, checks every `href`, `src` and `import()` in the built site: each
  must stay under the base URL and name a file that exists.

To preview a build under a subpath, build for that address and serve the
parent of a folder named like the subpath:

```bash
DOCS_BASE_URL=http://127.0.0.1:8000/retro-game-engine ./scripts/build_wasm_gallery.sh
mkdir -p target/docs-preview && ln -sfn "$PWD/docs/public" target/docs-preview/retro-game-engine
python3 -m http.server --directory target/docs-preview 8000
```

## Deployment

The public site is served by GitHub Pages at
<https://jefersondaniel.com/retro-game-engine/>, the `base_url` in
`config.toml` ([ADR 0102](../spec/adr/0102-crates-io-and-github-pages.md)):
the owner's GitHub Pages site has a custom domain, which project sites share,
so `jefersondaniel.github.io/retro-game-engine/` redirects there. The
repository's Pages source is "GitHub Actions" (Settings > Pages).

The site only ever shows a release, never `main`. When a release-please PR is
merged, the `Release` workflow tags the version, publishes the crates, and
calls the `Docs Pages Deploy` workflow with that tag; it builds the site,
reference, and full gallery from the tag, checks the built site's links, and
deploys it. Changes merged between releases reach the web with the next
release.

To republish a release (for example after a failed deploy), run the workflow
from `main` with the release tag; it builds that tag's docs with the current
deploy steps and refuses anything but an existing `v*` tag:

```bash
gh workflow run docs-pages.yml -f tag=v0.10.0
```

## Compiler-derived construct reference

Authored introductions, usage and owner mappings live under `docs/reference/`;
read its README before editing. Compiler signatures and the normalized inventory
are generated from schema 61 with docs-only `nightly-2026-09-01`. Install that
minimal toolchain and its `wasm32-unknown-unknown` target. Linux extraction with the native feature also needs the development
packages installed by the Docs workflow. All Cargo commands run sequentially
with `CARGO_BUILD_JOBS=2`.

```bash
./scripts/extract_reference.sh
cargo run -p docs-generator -- reference-fixture
cargo run -p docs-generator -- generate
cargo run -p docs-generator -- check
zola --root docs build
cargo run -p docs-generator -- reference-stage
```

Extraction covers native, wasm and libretro configurations. This
compiler pass establishes API compatibility; libretro frontend runtime evidence
is recorded separately. Its ignored cache compares exact source,
manifest, lockfile, toolchain and configuration inputs; prose-only changes reuse
the compiler output. A stale cache reports the extraction command rather than
publishing outdated signatures. Stable remains the ordinary engine/tool compiler.
`list-wasm` does not load or extract the reference inventory.

Generated reference Markdown uses a source-revision placeholder so committing a
regeneration does not immediately make it stale. `reference-stage` binds these
links to the built Git revision in ignored `docs/public` HTML after Zola; both
normal checks and gallery builds perform this step. A direct Zola preview alone
has not staged those source links. Publication goes through the deployment
flow above.

Reference Markdown is limited to 512 KiB per construct and 256 KiB for the index;
rendered reference pages are limited to 2 MiB. Standard/blanket trait listings
are collapsed after game operations. The generator fails oversized output with
the affected path; do not hide API members to fit a budget.

## Libretro authoring pages

`content/tutorials/create-a-libretro-core.md` teaches the shared-game cdylib
packaging workflow. `content/advanced/libretro.md` documents content roots,
context compatibility, lifecycle, input and audio.
`content/advanced/libretro-targets.md` covers ARM Linux and Android builds. Keep
these aligned with `examples/libretro/README.md`; generated example support
metadata is maintained through the ordinary generator workflow. Runtime reports
must distinguish actual frontend/context evidence from cross-target checks.
