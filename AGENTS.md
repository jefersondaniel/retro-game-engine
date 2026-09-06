# AGENTS.md — Planning Workflow

This file is the workflow contract for `retro-game-engine`. Any coding assistant, automation, or human pairing with one should read it before starting work on a non-trivial change. The rules below are the source of truth. If runtime behavior contradicts them, fix the assistant instructions or this workflow deliberately rather than working around it ad hoc.

## Purpose

We split large changes into a tree of plans before writing code. Every plan is a markdown file under `spec/plans/`. Decisions that are expensive to reverse (scope, public API, dependencies, on-disk formats, cross-cutting invariants) are recorded explicitly with their rationale; reversible decisions live in the plan body and are reviewed before implementation.

## Decision Authority

The user has delegated plan decisions to the main assistant: **do not gate plan
decisions; choose wisely**. Explore alternatives, review the plan, select the
best-supported choice, and record its rationale before implementing. Do not ask
for confirmation merely because a decision is expensive to reverse. Ask only
for genuinely missing user information that cannot be established from context.

This instruction supersedes user-approval requirements in older plans, planning
templates, skills, and references to Phase 4 below. It does not remove planning,
review, verification, or the requirement to keep specifications consistent. A
change to an established decision must name the conflict and deliberately update
the relevant plan/specification; constitutional amendments remain explicit
documented amendments. This delegation concerns plan decisions, not unrelated
external publication or destructive operations.

The engine itself is a generic 2D Rust framework that compiles to four host targets — native, mobile, wasm, and libretro — with a single `Game` impl per project. Six repository-wide artifacts anchor every plan:

- **[`spec/constitution.md`](spec/constitution.md)** — the decisions every plan must respect. Read it before drafting.
- **[`spec/references/README.md`](spec/references/README.md)** — the index for long-form references and when to use each one. Read it before choosing reference anchors.
- **[`spec/references/game-engine-guide.md`](spec/references/game-engine-guide.md)** — the full API and rationale. Cite section numbers from this doc in your plans.
- **[`spec/patterns/`](spec/patterns/)** — short, recurring lessons distilled from past plans. Planning, review, and implementation work consult applicable patterns before making changes; the main assistant authors a new pattern when a lesson recurs across plans. See [`spec/patterns/README.md`](spec/patterns/README.md).
- **[`spec/roadmap.md`](spec/roadmap.md)** — current product direction and near-term sequencing. Read it before picking the next plan candidate or prioritizing backlog items.
- **[`spec/backlog.md`](spec/backlog.md)** — meaningful work intentionally deferred by approved plans. Planning and review consult it so postponed scope is discoverable instead of buried in old `Out of scope` sections.

Directory-level `README.md` files are local instructions. Before creating, editing, or implementing work in a spec subdirectory, read that directory's README first and follow its conventions. If a new long-lived spec subdirectory is added, include a `README.md` in the same change.

## Commit messages

All new commits must follow Conventional Commits. Before committing, check the
message against this format:

```text
type(scope): concise description
```

- Use a lowercase type: `feat`, `fix`, `docs`, `refactor`, `perf`, `test`, `build`,
  `ci`, `chore`, or `revert`. Use `feat` for new functionality and `fix` for bug fixes.
- Scope is optional; when useful, name the affected area, such as `renderer`,
  `audio`, `docs`, or `workflow`.
- Write a short, imperative description without a trailing period.
- Mark breaking changes with `!` before the colon (for example,
  `feat(renderer)!: replace sprite initialization`) and explain the change and
  migration in a `BREAKING CHANGE:` footer.
- Use the body when needed to explain why the change exists and relevant
  verification. Apply the same format to PR titles used as squash commit messages.
- Fix a nonconforming message before creating the commit. Do not rewrite published
  history solely to apply this convention unless the user requests it.

Examples: `docs(workflow): require conventional commits`,
`fix(audio): wait for decoder entry before shutdown`, and
`feat(renderer): add sprite batching`.

## Two paths

Use the smallest workflow that protects the project from expensive mistakes.

This is a prototype engine. Prefer clean design and fast learning over preserving early APIs or implementation structure. Big changes are acceptable when they simplify the model, improve cross-target correctness, or retire a bad abstraction. Do not add backward-compatibility layers unless there is persisted data, shipped external usage, or an explicit user requirement.

Prototype flexibility does **not** permit silent drift from established decisions. Assistants should challenge inefficient or outdated decisions when a better direction is visible, but must never go against `spec/constitution.md`, an approved locked decision, or a documented plan decision without explicit user acknowledgement. If a better direction conflicts with an established decision, stop, name the conflict, explain the trade-off, gate it with the user, and update the constitution, guide, locked-decision table, or follow-up plan so the specs continue to match the code.

### Lightweight path

Use this for small, reversible changes that do not affect public API, dependencies, on-disk or wire formats, cross-target behavior, constitutional rules, or long-lived invariants.

The assistant should:

- Read enough context to understand the change.
- Make the smallest correct edit that preserves the design direction.
- Run appropriate verification.
- Report what changed and what was verified.

If the work reveals a locked decision, unclear scope boundary, platform portability risk, or constitution conflict, stop the lightweight path and switch to the full planning workflow before implementation continues.

### Full planning path

Use this for non-trivial changes where being wrong would be expensive: engine architecture, public API, host-runner behavior, cross-platform contracts, asset formats, external dependencies, threading/lifecycle invariants, or constitutional amendments.

The full planning path uses the seven phases below and writes plan files under `spec/plans/`.

Before implementing an approved plan, re-check applicable directory READMEs for the files being changed. They may contain local conventions that are too specific for this top-level workflow.

## Decision principles

When multiple valid options exist, prefer:

- Constitution-compatible choices over amendments, unless the amendment clearly improves the prototype's direction.
- Clean architecture over preserving early APIs.
- Cross-target correctness over host-specific convenience.
- Removing weak abstractions over layering compatibility around them.
- Challenging inefficient established decisions through explicit amendments over blindly preserving them.
- Documented decisions over implicit drift; if a decision changes, update the relevant spec artifact in the same workflow.
- Existing patterns and dependencies over new ones, unless a new dependency materially reduces risk or complexity.
- Explicit user-gated decisions over hidden assumptions.
- Designs that keep one `Game` implementation working across native, mobile, wasm, and libretro.
- Developer-facing clarity over mechanically minimal APIs: prefer named math/domain types, intent-revealing methods, builder-style initialization for multi-field values, and examples that read like game code rather than engine plumbing.
- Platform-neutral examples over host-specific examples: example game code should compile through the shared `Game` API on every host; host-specific HTML, native launchers, mobile manifests, or libretro packaging live as thin wrappers around the same example.
- Cohesive source modules over oversized files: prefer splitting by responsibility before files become difficult to scan, and apply `spec/patterns/split-large-source-files.md` when touching large or mixed-responsibility Rust source.
- Plans that can be verified with concrete commands or observable behavior.
- Plans that either consume, preserve, or deliberately update relevant backlog entries rather than rediscovering deferred work implicitly.
- Existing engine implementations as consulted references, not authorities: use Godot, macroquad, miniquad, Bevy, libretro, and similar sources to improve plan inputs, but translate every lesson through this project's constitution, guide, locked decisions, and four-host `Game` contract.

## Source file organization

Code should be split by responsibility before any source file becomes difficult to scan. A file near ~800 lines, or any file that mixes multiple concepts, is a design smell; adding substantially to files over ~1,000 lines should include a plan or implementation step to extract cohesive modules instead of appending more code.

- Prefer more small, named files over monoliths, but do not split so finely that readers must chase one tiny type or helper per file.
- Start every non-trivial Rust source file with a module-level `//!` orientation comment. Use it to explain the file's purpose, main entry points or types, what belongs here, what should live elsewhere, and important target-specific constraints.
- When implementing or reviewing code, apply `spec/patterns/split-large-source-files.md`. If a change must touch an already large file without splitting it, keep the edit narrow and explain why decomposition is out of scope.

## Deferred work backlog

`spec/backlog.md` is the index for meaningful postponed work. Use it for deferred scope that future plans are likely to rediscover: host runtimes, asset kinds, renderer features, input modes, persisted formats, docs infrastructure, and similar durable gaps.

- Add an entry when a plan deliberately defers work that is larger than a local TODO and likely to matter later.
- Update an entry when a new plan takes ownership of it, supersedes it, narrows it, or implements it.
- Do not add every nice-to-have idea. If it is not tied to an approved plan, reference, or recurring need, leave it out.
- The backlog is not authoritative over the constitution, guide, locked decisions, or approved plan bodies. If an entry conflicts with those artifacts, fix the authoritative artifact through the normal workflow.

## Examples and demos

Examples are part of the public API surface. Design them to teach the engine contract, not a single host runner.

- Put shared example game logic in `examples/<name>/` with a neutral name such as `clear-color`, `sprite-basics`, or `audio-playback`; avoid names such as `html5-*`, `desktop-*`, or `libretro-*` unless the example exists specifically to document that host runner.
- Keep one `Game` implementation per example. The same example crate should compile for native, mobile, wasm, and libretro whenever the APIs it uses are available.
- Host-specific files are packaging only: prefer shared wrappers such as `examples/wasm/` over per-example boilerplate; native launch scripts, mobile manifests, and libretro metadata should call into the shared example rather than forking game logic.
- Generated example artifacts are not source: wasm-bindgen output, optimized `.wasm` blobs, screenshots, and temporary gallery bundles belong in ignored build directories or a future release artifact pipeline, not in `examples/<name>/`.
- Record example metadata near the example crate and keep `examples/README.md` in sync until a docs generator owns it.
- Before adding or changing examples, read `examples/README.md`, `examples/STYLE.md`, and any host-shell README such as `examples/wasm/README.md`.
- When planning examples or docs infrastructure, read `spec/references/README.md` first and apply `spec/references/bevy-examples.md` when relevant.

If two options are technically valid, choose the one that teaches more and is easier to evolve, not necessarily the one with the smallest diff.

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

`layer` declares which slice of the engine the plan touches. It governs which review passes run and how strict the constitution check is.

- `framework` — the game-agnostic core (`Assets`, `Renderer`, `Audio`, `Loader` trait, `Game` trait). Every change must respect the constitution and compile on all four host targets. Always include platform-portability, performance, and developer-ergonomics review passes.
- `host-runner` — one of the reference host runners (`engine::native`, `engine::mobile`, `engine::wasm`, `engine::libretro`). Changes are platform-scoped but must keep the `HostAdapter` seam and the public `Game` contract intact. Include platform-portability and performance review passes to confirm sibling host runners are not silently broken or burdened by hidden hot-path costs; include developer-ergonomics review when a host runner changes public launch APIs, examples, diagnostics, or guide snippets.
- `helper` — game-agnostic helpers built on top of the framework (asset format helpers, coordinate-system helpers, HUD primitives). Lower-stakes than `framework`; the constitution still applies because these compile against the four targets.

### Locked decisions

`locked_decisions` is the contract for Phase 4 — the main assistant asks the user once per entry. Drafts leave the *answer* blank (`Choice` as `TBD`, `Rationale` as `—`) but the *question* must already be listed.

See [`spec/plans/TEMPLATE.md`](spec/plans/TEMPLATE.md) for the full body schema.

## The seven phases

Execute these in order for the full planning path. The main assistant owns the workflow end-to-end. It may use available subagents or parallel tasks to accelerate read-only exploration and review, but missing role-specific agents are not a blocker and are not required by this repository.

0. **Shape** — the user's ask usually lands as a one-liner ("plan the bootstrap"). Before planning, the main assistant reads `AGENTS.md`, `spec/constitution.md`, `spec/roadmap.md`, `spec/backlog.md`, `spec/references/README.md`, applicable `spec/patterns/` files, and the parent plan if any, then asks only the questions needed to convert the ask into a structured brief:
   - **Scope** — what's in, what's explicitly out.
   - **Layer** — `framework | host-runner | helper`.
   - **Anticipated locked decisions** — the big questions that will need Phase 4 gating.
   - **Constraints / non-goals** — anything the plan must not do.
   - **Backlog links** — deferred items this plan consumes, preserves, supersedes, or adds.
   - **Reference anchors** — relevant guide sections, patterns, sibling plans to align with.

   Output: a short brief held in the main assistant's context (not a separate file). For child plans, Phase 0 is lighter — most context comes from the parent; only fill the unknowns.

1. **Explore** — map alternatives for each anticipated locked decision. This phase is read-only. Use fast repository discovery first; use a separate task or subagent when the search is broad enough to benefit from an isolated context. Parallelize independent research. Always check `spec/constitution.md`, `spec/roadmap.md`, `spec/backlog.md`, `spec/patterns/`, `spec/references/README.md`, and `spec/references/game-engine-guide.md` before going to the web. When the plan touches engine architecture, public API, host-runner behavior, renderer/audio/loading internals, examples infrastructure, or another area where existing engines can provide useful precedent, run an external engine reference research pass before drafting. That pass consults existing `spec/references/` first, then may clone or reuse upstream repositories such as Godot, macroquad, miniquad, quad-snd, or Bevy under `/tmp/opencode/retro-game-engine-references/`; its output must cite upstream commits and concrete source paths, include relevant naming/API ergonomics patterns, and remains advisory rather than authoritative.
2. **Draft** — write the draft to `spec/plans/` using the brief plus exploration results, including external engine reference research when it was run. `locked_decisions` is populated; the decision table is `TBD`. Use the next free id by scanning sibling plan files. If the plan consumes or supersedes a backlog item, cite it in the context or proposed approach. If the plan intentionally defers meaningful work, name the expected backlog entry in `Out of scope` or the proposed approach so review can validate it.
3. **Review** — critique the draft before gating. Always run a general review against this workflow, the constitution, the guide, the backlog, and applicable patterns. Always run a clean-code review before gating: for code-neutral plans it may explicitly return no code impact after checking scope; for plans that add or materially change Rust source, it must inspect the affected files and nearby modules for organization, readability, testability, module boundaries, and cheap refactor opportunities that should be folded into the plan. If `layer` is `framework` or `host-runner`, also run platform-portability and performance review passes: portability checks native, mobile, wasm, and libretro impact; performance checks frame-time, memory, batching, loading, audio, and GPU risks. Run developer-ergonomics review for every plan that changes public APIs, game-facing types, examples, guide snippets, or common authoring patterns; this is expected for most `framework` and `helper` plans. Run the performance review for `helper` plans too when the helper is on a hot path or affects retained resources, asset processing, rendering, audio, or examples intended for performance-sensitive teaching. Review may be done inline by the main assistant or delegated to read-only tasks; blocking fixes are applied by the main assistant. The review must validate backlog handling: relevant existing entries are cited, implemented/superseded entries are planned for update, and newly deferred meaningful work has a proposed backlog entry.
4. **Decide** — for each entry in `locked_decisions`, the main assistant selects an option supported by exploration and review, then records the choice and one-line rationale. Proceed under the user's delegated decision authority; no confirmation exchange is required.
5. **Implement** — for each leaf plan (no children), implement the approved plan directly or delegate implementation to an available coding task. For a plan with children, this phase delegates: each child runs the full workflow (phases 0-6) of its own. The parent itself is never directly implemented — its `Status` section is populated after all children merge. Before final verification, update `spec/backlog.md` for any backlog item this implementation completes, narrows, supersedes, or creates through intentional deferral.

6. **Post-implementation review** — before reporting completion for any non-trivial planned implementation, the main assistant audits the final diff against the approved plan and runs the role-specific final reviews that match the plan's layer and impact. This phase is mandatory even when implementation was delegated. It has three required outputs held in the main assistant's context and summarized to the user:
   - **Diff review** — inspect the final `git diff` plus changed files for bugs, unintended scope, formatting, generated artifacts, stale docs, and accidental changes outside the plan. Run a final clean-code review for Rust/source changes; for `framework` and `host-runner` plans, also run final portability and performance reviews; run final developer-ergonomics review when public APIs, examples, guide snippets, or authoring patterns changed. These final reviews check the implementation, not only the plan.
   - **Plan trace** — map approved locked decisions and material `Proposed Approach` / `Verification` bullets to the implementation. Mark each as implemented, preserved by existing code, intentionally deferred with a backlog/spec update, or not done. A missing or contradicted approved item is a blocker unless the user explicitly accepts a scope change and the plan/specs are updated.
   - **Verification matrix** — report commands and observable checks by target or surface: `tested`, `checked`, `not available`, `deferred`, or `not run`. Cross-target work must distinguish visible runtime verification from compile/API seam checks. If a toolchain, browser, device, or external service is unavailable, record that limitation instead of implying the target was fully verified.

   Phase 6 fixes are applied directly when they are mechanical or clearly required by the approved plan. If review finds a new locked decision, a constitution conflict, a public API change outside the approved table, or a substantial implementation strategy change, pause and return to Phase 4 or open a follow-up plan rather than deciding silently.

The main assistant may run phases 1 and 2 in parallel for sibling child plans, but Phase 0 and Phase 4 (both user-facing) are strictly serial — the user sees one shaping or gating exchange at a time.

### After implementation: pattern capture

After Phase 6, and again when a plan merges, the main assistant reviews the implementation notes. If the work surfaced a candidate pattern (a non-obvious lesson worth recording), and the lesson has now shown up **at least twice** across plans (or is genuinely likely to recur), the main assistant writes a new file in `spec/patterns/` using `spec/patterns/TEMPLATE.md`. One-off surprises stay in the plan's `Status` section; recurring lessons get promoted. Patterns that become load-bearing across many plans should be promoted further into `spec/constitution.md` via a constitutional amendment.

## What counts as a "locked decision"

A decision is **locked** (gate it with the user) if a wrong choice now would cost more than a refactor to undo a month from now. Concretely:

- **Scope boundaries** — "this plan covers X but not Y."
- **Public API shape** — function signatures, trait surfaces, CLI flags, config-file keys, anything game code or host runners depend on.
- **External dependencies** — adding a crate, choosing between crates, depending on a system tool.
- **On-disk / wire formats** — savefile layout, asset bundle format, network packet shape.
- **Cross-cutting invariants** — threading rules, refcount/destroy semantics, coordinate-system handedness, time units, draw-order tuple shape.
- **Constitutional amendments** — any change to a rule in `spec/constitution.md`. The amendment is itself the gated decision: list it in `locked_decisions` prefixed with `[amendment]`, e.g. `"[amendment] Replace anyhow with eyre"`. After Phase 4 approval, implementation Step 0 is to edit `spec/constitution.md` (and any affected sections of `spec/references/game-engine-guide.md`) to match.

A decision is **not locked** (put it in the plan body, don't gate) if it lives inside one module and can be swapped without touching callers — e.g. choice of hash function for an internal cache, name of a private helper, internal struct layout.

The rule of thumb: *if we change our mind in a month, is the cost greater than the original implementation?* If yes, lock it.

## Recursion rules

- Children may have children; depth is not capped.
- Each level must add scope clarity. A single child that just restates its parent is a smell — collapse it during review.
- Locked decisions cascade *down*, not up: a child may discover new locked decisions, which it adds to its own `locked_decisions` (not the parent's). If a child discovery invalidates a parent decision or a constitutional rule, implementation pauses and escalates rather than deciding silently.

## How to mark a plan "done"

You don't — there is no `status` field. A plan is "done" when its implementation is merged. After merge, append a `Status` section (free-form, trailing) to the plan itself with PR/commit refs. Parent plans' `Status` sections roll up the PRs of their merged children. Use `git log spec/plans/<file>` to see the history of any plan.

## Tooling model

This repository does not require Claude-specific agent files. Prefer the capabilities available in the current assistant environment:

- Use fast repository discovery before making design claims.
- Use parallel read-only work for broad exploration and independent review.
- Use external engine reference research as an advisory input before drafting plans where mature engine implementations can clarify trade-offs, including naming and API ergonomics. Clone or reuse upstream repositories only under `/tmp/opencode/retro-game-engine-references/`, pin observations to commit SHAs, and prefer existing `spec/references/` summaries when they are sufficient.
- Use a separate task or subagent when a role benefits from an isolated context.
- Use the available user-question capability for Phase 0 shaping when needed and for every Phase 4 locked decision.
- Use safe, reviewable edits for documentation and code changes.

Role names such as explorer, external engine reference researcher, author, reviewer, clean-code reviewer, portability reviewer, performance reviewer, developer ergonomics reviewer, and implementer are workflow responsibilities, not required tool identities. The main assistant may perform them inline when that is the most reliable path, but must still preserve the read-only boundary for exploration/review and the user gate for locked decisions.

## Optional project agents

Project-local OpenCode agents may live under `.opencode/agent/`. They are accelerators for the workflow roles above, not a second source of truth. If they are unavailable, stale, or too narrow for the task, the main assistant performs the role inline while following this file.

- `spec-explorer` — read-only exploration for alternatives, constraints, and likely locked decisions.
- `engine-reference-researcher` — read-only upstream engine research before plan drafting, with cited implementation and API ergonomics insights from existing references or temporary clones under `/tmp/opencode/retro-game-engine-references/`.
- `plan-author` — drafts or revises plan files under `spec/plans/` from a shaped brief.
- `plan-reviewer` — read-only review for workflow, constitution, backlog, locked-decision, and verification issues.
- `clean-code-reviewer` — read-only review of affected Rust code for organization, readability, testability, module boundaries, and refactor opportunities before user gating and after implementation when source changed.
- `portability-reviewer` — read-only review for native, mobile, wasm, and libretro impact before gating and after implementation for `framework` / `host-runner` work.
- `performance-reviewer` — read-only review for frame-time, memory, batching, loading, audio, and GPU performance risks before gating and after implementation when the change can affect hot paths or retained resources.
- `developer-ergonomics-reviewer` — read-only review for readable game-facing APIs, naming, examples, and initialization ergonomics before gating and after implementation when public APIs, examples, or guide snippets changed.
- `leaf-implementer` — implements one approved leaf plan and reports verification and follow-ups.
- `pattern-curator` — reviews completed work for recurring lessons that should become patterns.

Use these agents mainly for the full planning path. For lightweight work, direct implementation is usually cheaper than delegation unless a focused read-only review would materially reduce risk.

Keep Phase 4 gating with the main assistant. Do not delegate user-facing locked-decision approval.

## Template

The plan body schema lives in [`spec/plans/TEMPLATE.md`](spec/plans/TEMPLATE.md). Copy it when starting a new plan.
