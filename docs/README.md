# Documentation Site

The public documentation is a Zola site. Public content lives under the approved
roots: `/quick-start`, `/concepts`, `/examples`, `/advanced`, `/tutorials`, and
`/reference`. Plan `0035` adds the last two while preserving existing routes.

Run commands from the repository root with `CARGO_BUILD_JOBS=2`. For initial
setup and API extraction, follow the compiler reference instructions below.

Useful commands:

```bash
cargo run -p docs-generator -- generate
cargo run -p docs-generator -- check
zola --root docs build
cargo run -p docs-generator -- reference-stage
python3 -m http.server --directory docs/public 8000
./scripts/check_docs.sh
./scripts/publish_docs_worker.sh
```

Runnable wasm gallery artifacts are deployment output, not source. Build them
with:

```bash
./scripts/build_wasm_gallery.sh
```

The script writes generated wasm-bindgen files under `docs/public/wasm/` after a
Zola build and mirrors committed `examples/assets/` into
`docs/public/examples/assets/` so root-relative example asset paths keep working.

The public site is deployed as the Cloudflare Worker `retro-game-engine`.
`wrangler.jsonc` points the Worker static assets binding at `docs/public`; the
manual `Docs Worker Deploy` GitHub Actions workflow builds the full gallery and
runs `wrangler deploy`.

## Compiler-derived construct reference

Authored introductions, usage and owner mappings live under `docs/reference/`;
read its README before editing. Compiler signatures and the normalized inventory
are generated from schema 61 with docs-only `nightly-2026-09-01`. Install that
minimal toolchain and its `wasm32-unknown-unknown` and `aarch64-linux-android`
targets. Linux extraction with the native feature also needs the development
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

Extraction covers native, wasm, libretro and Android configurations. This
compiler pass establishes API compatibility; libretro frontend runtime evidence
is recorded separately, and mobile remains a compile seam. Its ignored cache compares exact source,
manifest, lockfile, toolchain and configuration inputs; prose-only changes reuse
the compiler output. A stale cache reports the extraction command rather than
publishing outdated signatures. Stable remains the ordinary engine/tool compiler.
`list-wasm` does not load or extract the reference inventory.

Generated reference Markdown uses a source-revision placeholder so committing a
regeneration does not immediately make it stale. `reference-stage` binds these
links to the built Git revision in ignored `docs/public` HTML after Zola; both
normal checks and gallery builds perform this step. A direct Zola preview alone
has not staged those source links. Publication still requires the existing
explicit deployment flow.

Reference Markdown is limited to 512 KiB per construct and 256 KiB for the index;
rendered reference pages are limited to 2 MiB. Standard/blanket trait listings
are collapsed after game operations. The generator fails oversized output with
the affected path; do not hide API members to fit a budget.

## Libretro authoring pages

`content/tutorials/create-a-libretro-core.md` teaches the shared-game cdylib
packaging workflow. `content/advanced/libretro.md` documents content roots,
context compatibility, lifecycle, input/audio and ARM build requirements. Keep
these aligned with `examples/libretro/README.md`; generated example support
metadata is maintained through the ordinary generator workflow. Runtime reports
must distinguish actual frontend/context evidence from cross-target checks.
