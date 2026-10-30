# 0019. Documentation site on Zola and Cloudflare Workers

- Status: Superseded by 0029
- Date: 2026-10-29
- Origin: [0031](../archive/plans/0031-online-documentation-site.md), [0035](../archive/plans/0035-learning-paths-and-construct-reference.md), [0035.01](../archive/plans/0035.01-reference-generation.md)

## Context

Game authors need tutorials, concepts, runnable examples, and a complete
reference that stays in sync with the API.

## Decision

- The site in `docs/` is built with Zola and deployed as the
  `retro-game-engine` Cloudflare Worker (`wrangler.jsonc`).
- Sections: `/quick-start`, `/concepts`, `/tutorials`, `/examples`,
  `/advanced`, `/reference`.
- Reference tables come from pinned docs-only rustdoc JSON
  (`tools/docs-generator`, `scripts/extract_reference.sh`). Engine builds
  stay on stable Rust.
- Doc snippets are compiled workspace crates under `docs/snippets/`.
- Freshness and coverage are blocking checks (`scripts/check_docs.sh` in CI).
  The wasm gallery artifacts are built manually through
  `docs-wasm-gallery.yml` and are never committed.

## Consequences

- Public API changes must update the docs in the same change, or CI fails.
- Docs tools are native-only workspace members, excluded from wasm and
  libretro target checks.
