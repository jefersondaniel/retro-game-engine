# 0102. Crates on crates.io as `rge-*`, docs on GitHub Pages, CI on every pull request

- Status: Accepted
- Date: 2026-11-29
- Amends: [0029](0029-releases-and-docs-deploys.md) (a release also publishes the crates; the docs deploy to GitHub Pages; CI runs on every pull request) and [0003](0003-workspace-crate-boundaries.md) (published package names)
- Amended by: [0103](0103-rge-cli-builds-and-packages-games.md) (the `rge-cli` tool is published too)

## Context

The repository goes public, and games outside it need the engine from
crates.io. crates.io refuses a crate whose dependencies are only paths, so
publishing the facade means publishing every crate it pulls in. `engine` and
`engine-core` are taken there, and the other `engine-*` names are too generic
to claim. ADR 0029 deployed the docs to a Cloudflare Worker with a stored API
token, and ran CI only when a label was added, to save private Actions
minutes.

## Decision

- **Names.** The packages are `rge-engine` (the facade) and `rge-core`,
  `rge-gl`, `rge-glow`, `rge-audio`, `rge-files`, `rge-soft`, `rge-native`,
  `rge-wasm`, `rge-libretro` and `rge-sunxi`. Each keeps its library name
  (`[lib] name`): code says `engine::` and `engine_core::`, and a game adds
  `rge-engine` and nothing else. Folders and dependency keys stay `engine-*`.
  Examples, docs snippets and tools are `publish = false`.
- **Versions.** One workspace version (ADR 0029). Internal dependencies are
  `[workspace.dependencies]` entries with a version, bumped with it by
  release-please, as are the version lines in the READMEs.
- **Publishing.** The Release workflow publishes, after release-please tags a
  release, with crates.io trusted publishing: every crate trusts
  `release.yml` in this repository, and the job trades its GitHub identity for
  a 30-minute token. `scripts/publish_crates.py` publishes the crates whose
  version is not on crates.io yet, in one `cargo publish -p …`, so a run by
  hand with the tag finishes a release that stopped halfway. A crate's first
  publish needs an API token: crates.io sets up trusted publishing only for a
  crate that exists.
- **Docs.** The site is served by GitHub Pages under the project's subpath
  (`base_url` in `docs/config.toml`; the owner's Pages custom domain, which
  project sites share), deployed from the release tag after the
  crates by `docs-pages.yml` (`upload-pages-artifact`, `deploy-pages`). It
  still shows only releases. The Worker, `wrangler.jsonc` and its secrets
  are gone.
- **Licence.** `LICENSE-MIT` and `LICENSE-APACHE` carry the texts of the
  licence the crates declare (`MIT OR Apache-2.0`), and every package ships
  them.
- **CI.** The Docs workflow runs on every pull request, and Engine
  regressions on every pull request that changes more than prose (`docs/`
  outside `docs/snippets/`, `spec/`, Markdown files, licences). Docs tests
  the snippets and runs the production verifier's source checks, which read
  that prose.
  Public repositories run standard runners at no cost; the `run-ci` label is
  gone.

## Consequences

- A game depends on one crate and keeps writing `engine::`; docs.rs shows the
  facade's library as `engine`.
- A project depending on the engine by path names the package
  (`engine = { package = "rge-engine", path = "…" }`).
- Releases need no stored secret. Adding a crate means publishing it once
  with a token and adding its trusted publisher before the next release.
- Pull requests that release-please opens start CI only with a
  `RELEASE_PLEASE_TOKEN` secret; without one, CI on the release PR is
  started by hand.
- Wiring `rge-sunxi` into `engine::run!` as a facade feature is separate
  work (issue #119); until then a stick game depends on `rge-sunxi` too.
