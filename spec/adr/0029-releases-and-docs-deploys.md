# 0029. Releases with release-please, and docs deployed per release

- Status: Accepted
- Date: 2026-10-30
- Supersedes: [0019](0019-documentation-site.md)
- Amended by: [0102](0102-crates-io-and-github-pages.md) (crates.io publishing, GitHub Pages instead of the Worker, CI on every pull request)

## Context

ADR 0019 put the documentation site on Zola and a Cloudflare Worker, deployed
by hand. The project had no releases: every crate stayed at 0.1.0, and nothing
tied the published docs to a version of the code. Commits already follow
Conventional Commits (`AGENTS.md`), which is enough to derive versions and a
changelog.

## Decision

- The workspace has one version, `[workspace.package] version` in
  `Cargo.toml`, inherited by every crate. Crates are not versioned or tagged
  separately.
- release-please (`.github/workflows/release.yml`) keeps a release PR open
  with the next version, a `CHANGELOG.md` entry, and the version bumped in
  `Cargo.toml` and in `Cargo.lock` for the workspace members. Merging it tags
  `vX.Y.Z` and publishes a GitHub release.
- Versions follow the commit types: `feat` bumps the minor version; `fix`,
  `perf`, `revert`, and `docs` the patch version, so a docs-only change can be
  released (and so published) on its own; breaking changes (`!` or
  `BREAKING CHANGE:`) bump the minor version while the version is below 1.0.
  `refactor`, `test`, `build`, `ci`, and `chore` start a release only when
  marked breaking.
- The public docs site only ever shows a release. When release-please
  creates one, the release workflow calls the `Docs Worker Deploy` workflow
  with the new tag; it builds the site, reference, and wasm gallery from that
  tag and runs `wrangler deploy`. Manual runs take a `v*` tag to republish,
  and the local publish script runs only on a checkout of one; nothing
  deploys the docs of `main` or a branch. Until the Cloudflare secrets
  exist, the deploy skips with a warning.
- The rest of 0019 is unchanged: Zola in `docs/`, the `retro-game-engine`
  Worker (`wrangler.jsonc`), the six sections, compiler-derived reference from
  pinned nightly rustdoc JSON, compiled snippets, blocking freshness checks,
  and gallery artifacts that are never committed.

## Consequences

- Commit messages and PR titles decide versions and the changelog; a wrong
  type releases the wrong version.
- The published docs describe the latest release, not `main`; docs fixes
  reach the web with the next release.
- No crates.io publishing yet; that is a separate decision.
- Release PRs run CI like any other PR: only when the `run-ci` label is
  added.
