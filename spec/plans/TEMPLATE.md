---
id: 0000
parent:               # omit or delete the key for top-level plans
title: Short imperative title
layer: framework      # framework | host-runner | helper
locked_decisions:
  - "Restate each locked decision as a short question or assertion"
  - "One entry per consequential choice the main assistant records in Phase 4"
---

# {{title}}

## Context

Why this plan exists. The problem or need it addresses, what prompted it, the intended outcome. One or two paragraphs. Avoid restating things obvious from the code — focus on motivation a reader two months from now would not be able to reconstruct. Cite relevant sections of `spec/references/game-engine-guide.md` (e.g. "guide §3.5") where the design background already lives.

## Locked Decisions

| # | Decision | Choice | Rationale |
|---|---|---|---|
| 1 | (mirror first entry from frontmatter `locked_decisions`) | TBD | — |
| 2 | (mirror second entry) | TBD | — |

Draft plans leave `Choice` as `TBD` and `Rationale` as `—`. Phase 4 (Decide) fills them in with the main assistant's selected option and one-line reason under the user's delegated decision authority in `AGENTS.md`.

For amendments to `spec/constitution.md`, prefix the Decision text with `[amendment]` (e.g. `[amendment] Replace anyhow with eyre`). The tag is what authorizes implementation to edit the constitution as Step 0.

## Proposed Approach

The recommended path. Name the files to touch, the functions to add or modify, and the existing utilities being reused (with paths). Keep it concrete — a reader should be able to predict the diff. Reversible design choices live here, not in the locked-decisions table. If the work touches large or mixed-responsibility Rust source, cite `spec/patterns/split-large-source-files.md` and state whether the plan splits the file or keeps the edit narrow with decomposition out of scope.

## Child Plans

Optional. Bulleted list, one line each:

- [`0000.01-foo.md`](0000.01-foo.md) — one-line scope.
- [`0000.02-bar.md`](0000.02-bar.md) — one-line scope.

If listed, children together must cover this plan's scope without gaps. Review checks this.

## Verification

How to confirm the implementation works end-to-end. Concrete and runnable:

- Commands to run (`cargo test --package foo`, `./target/debug/engine --headless --frames 60`).
- Behavior to observe (window opens, golden image matches, no panics in stderr).
- Negative tests where relevant (running with an invalid config exits non-zero).

## Status

Free-form, trailing. Populated after merge:

- **Leaf plans**: list the PR/commit that implemented this plan.
  - Example: `Implemented in PR #123 (commit abc1234), merged YYYY-MM-DD.`
- **Parent plans**: roll up the PRs of all merged children once they are done.
  - Example: `All children merged. 0001.01 → PR #123; 0001.02 → PR #124.`
- Follow-ups: link to any spillover plans.
