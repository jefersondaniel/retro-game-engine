# AGENTS.md — Planning Workflow

This file is the workflow contract for `retro-game-engine`. Any agent (Claude Code, Codex, Aider, or a human pairing with one) should read it before starting work on a non-trivial change. The rules below are the source of truth — if runtime behavior contradicts them, fix the agent prompt, not this file.

## Purpose

We split large changes into a tree of plans before writing code. Every plan is a markdown file under `spec/plans/`. Decisions that are expensive to reverse (scope, public API, dependencies, on-disk formats, cross-cutting invariants) are gated through the user with `AskUserQuestion`; reversible decisions live in the plan body and are reviewed asynchronously.

The engine itself is a generic 2D Rust framework that compiles to four host targets — native, mobile, wasm, and libretro — with a single `Game` impl per project. Two repository-wide reference docs anchor every plan:

- **[`spec/constitution.md`](spec/constitution.md)** — the decisions every plan must respect. Read it before drafting.
- **[`spec/references/game-engine-guide.md`](spec/references/game-engine-guide.md)** — the full API and rationale. Cite section numbers from this doc in your plans.

## Where plans live

- Path: `spec/plans/`, **flat** layout.
- Naming: zero-padded ids, kebab-case slug.
  - Top-level: `0001-engine-bootstrap.md`
  - Child: `0001.01-window-loop.md`
  - Grandchild: `0001.01.01-event-queue.md`
- Parent/child link lives in YAML frontmatter (`parent: 0001`), not in the filename only — the filename is for humans, the frontmatter is for tooling.
- Pick the next free id by scanning siblings; never reuse an id even if a plan is abandoned.

## Plan frontmatter schema

Every plan starts with this block:

```yaml
---
id: 0001.01
parent: 0001                      # omit for top-level plans
title: Window & event loop
layer: framework                  # framework | host-runner | helper
locked_decisions:                 # ordered list, each entry is gated with the user
  - "Windowing surface: GL context owned by the host runner"
  - "Frame pacing: host-runner-owned, no fixed-tick split"
---
```

### Layer

`layer` declares which slice of the engine the plan touches. It governs which reviewers run and how strict the constitution check is.

- `framework` — the game-agnostic core (`Assets`, `Renderer`, `Audio`, `Loader` trait, `Game` trait). Every change must respect the constitution and compile on all four host targets. `platform-portability-reviewer` always runs.
- `host-runner` — one of the reference host runners (`engine::native`, `engine::mobile`, `engine::wasm`, `engine::libretro`). Changes are platform-scoped but must keep the `HostAdapter` seam and the public `Game` contract intact. `platform-portability-reviewer` runs to confirm sibling host runners are not silently broken.
- `helper` — game-agnostic helpers built on top of the framework (asset format helpers, coordinate-system helpers, HUD primitives). Lower-stakes than `framework`; the constitution still applies because these compile against the four targets.

### Locked decisions

`locked_decisions` is the contract for Phase 4 — the main agent will call `AskUserQuestion` once per entry. Drafts leave the *answer* blank (table marked `TBD`) but the *question* must already be listed.

See [`spec/plans/TEMPLATE.md`](spec/plans/TEMPLATE.md) for the full body schema.

## The five phases

Execute these in order. Each phase has a designated subagent; the main agent orchestrates and never does the role itself.

1. **Explore** — launch [`design-explorer`](.claude/agents/design-explorer.md) (or the built-in `Explore` for pure code-location lookups) to map alternatives for each anticipated locked decision. Read-only. Parallelize when decisions are independent. The explorer always checks `spec/constitution.md` and `spec/references/game-engine-guide.md` before going to the web.
2. **Draft** — launch [`plan-author`](.claude/agents/plan-author.md) with the brief plus exploration results. It writes the draft to `spec/plans/`. `locked_decisions` is populated; the decision table is `TBD`.
3. **Review** — launch reviewers in **parallel**:
   - [`plan-reviewer`](.claude/agents/plan-reviewer.md) for general critique (always).
   - [`platform-portability-reviewer`](.claude/agents/platform-portability-reviewer.md) if `layer` is `framework` or `host-runner` (almost always).
   Both return critiques only; neither edits. The main agent applies blocking fixes (use `Edit` directly or re-launch `plan-author`).
4. **Gate** — for each entry in `locked_decisions`, the main agent calls `AskUserQuestion` with concrete options drawn from the explorer's comparison. Update the plan's decision table with the user's pick + one-line rationale.
5. **Implement** — for each leaf plan (no children), launch [`child-plan-implementer`](.claude/agents/child-plan-implementer.md). For a plan with children, recurse: each child goes through phases 1–5 of its own before its implementer fires.

The main agent may run phases 1 and 2 in parallel for sibling child plans, but Phase 4 (gating) is strictly serial across decisions inside a single plan — the user sees one decision at a time.

## What counts as a "locked decision"

A decision is **locked** (gate it with the user) if a wrong choice now would cost more than a refactor to undo a month from now. Concretely:

- **Scope boundaries** — "this plan covers X but not Y."
- **Public API shape** — function signatures, trait surfaces, CLI flags, config-file keys, anything game code or host runners depend on.
- **External dependencies** — adding a crate, choosing between crates, depending on a system tool.
- **On-disk / wire formats** — savefile layout, asset bundle format, network packet shape.
- **Cross-cutting invariants** — threading rules, refcount/destroy semantics, coordinate-system handedness, time units, draw-order tuple shape.
- **Constitutional amendments** — any change to a rule in `spec/constitution.md`. The amendment is itself the gated decision; only after approval does the implementer update the constitution and proceed.

A decision is **not locked** (put it in the plan body, don't gate) if it lives inside one module and can be swapped without touching callers — e.g. choice of hash function for an internal cache, name of a private helper, internal struct layout.

The rule of thumb: *if we change our mind in a month, is the cost greater than the original implementation?* If yes, lock it.

## Recursion rules

- Children may have children; depth is not capped.
- Each level must add scope clarity. A single child that just restates its parent is a smell — collapse it. The reviewer enforces this.
- Locked decisions cascade *down*, not up: a child may discover new locked decisions, which it adds to its own `locked_decisions` (not the parent's). If a child discovery invalidates a parent decision or a constitutional rule, the implementer escalates rather than deciding silently.

## How to mark a plan "done"

You don't — there is no `status` field. A plan is "done" when its implementation is merged. After merge, append a `Status` section (free-form, trailing) to the parent plan with PR/commit refs. Use `git log spec/plans/<file>` to see the history of any plan.

## Subagents

All five are defined under `.claude/agents/`. Each has a narrow tool allowlist by design — do not bypass them by doing the role inline as the main agent.

- [`plan-author`](.claude/agents/plan-author.md) — drafts plans. Read + Write to `spec/plans/`.
- [`plan-reviewer`](.claude/agents/plan-reviewer.md) — critiques drafts against the workflow contract and the constitution. Read-only.
- [`platform-portability-reviewer`](.claude/agents/platform-portability-reviewer.md) — audits per-target impact (native / mobile / wasm / libretro). Read-only.
- [`child-plan-implementer`](.claude/agents/child-plan-implementer.md) — implements one leaf plan. Cannot edit `spec/plans/**` or `spec/constitution.md`.
- [`design-explorer`](.claude/agents/design-explorer.md) — researches alternatives for one locked decision. Read-only (Bash for read-only checks like `cargo --version`).

## Template

The plan body schema lives in [`spec/plans/TEMPLATE.md`](spec/plans/TEMPLATE.md). Copy it when starting a new plan.
