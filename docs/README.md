# Documentation Site

The public documentation is a Zola site. Public content lives under the approved
roots: `/quick-start`, `/concepts`, `/examples`, `/advanced`, `/tutorials`, and
`/reference`. See [ADR 0029](../spec/adr/0029-releases-and-docs-deploys.md).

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

## Deployment

The public site is deployed as the Cloudflare Worker `retro-game-engine`.
`wrangler.jsonc` points the Worker static assets binding at `docs/public`.

The site only ever shows a release, never `main`. When a release-please PR is
merged, the `Release` workflow tags the version and calls the
`Docs Worker Deploy` workflow with that tag; it builds the site, reference,
and full gallery from the tag and runs `wrangler deploy`. Changes merged
between releases reach the web with the next release.

To republish a release (for example after a failed deploy), run the workflow
from `main` with the release tag; it builds that tag's docs with the current
deploy steps and refuses anything but an existing `v*` tag:

```bash
gh workflow run docs-wasm-gallery.yml -f tag=v0.1.0
```

It needs two repository secrets; until both exist it skips with a warning:

- `CLOUDFLARE_API_TOKEN`: a Cloudflare API token created from the
  "Edit Cloudflare Workers" template, scoped to the account that hosts the
  site;
- `CLOUDFLARE_ACCOUNT_ID`: that account's ID (shown on the Workers overview
  page, or by `npx wrangler whoami`).

```bash
gh secret set CLOUDFLARE_API_TOKEN
gh secret set CLOUDFLARE_ACCOUNT_ID
```

The first deploy creates the Worker. The site is then served at
`https://retro-game-engine.<account subdomain>.workers.dev`; the account needs
a `workers.dev` subdomain, which Cloudflare offers the first time Workers is
opened in the dashboard. A custom domain is added to the Worker in the
dashboard or as a `routes` entry in `wrangler.jsonc`.

`./scripts/publish_docs_worker.sh` does the same from a local checkout with
your own `wrangler login`. It also refuses unless HEAD is exactly a release
tag with no local changes.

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
context compatibility, lifecycle, input/audio and ARM build requirements. Keep
these aligned with `examples/libretro/README.md`; generated example support
metadata is maintained through the ordinary generator workflow. Runtime reports
must distinguish actual frontend/context evidence from cross-target checks.
