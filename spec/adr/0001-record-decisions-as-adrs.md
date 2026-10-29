# 0001. Record decisions as ADRs instead of plans

- Status: Accepted
- Date: 2026-10-29

## Context

Until now, every non-trivial change went through a seven-phase plan under
`spec/plans/` with locked-decision tables, child-plan trees, and several review
passes before any code was written. About 80 plans and 9,000 lines of planning
prose built up. Most of it described implementation steps that the code now
records better, and the process made progress depend on reviewing each decision.

## Decision

- Durable decisions live in short ADRs under `spec/adr/`. Repository-wide rules
  live in `spec/principles.md`.
- Implementation detail and local rationale live in code: `//!` module
  comments, comments on invariants, and tests.
- Sequencing for a large change lives in the PR description or the working
  session, not in the repository.
- The assistant makes and records decisions autonomously. It asks the user
  only for principle changes, destructive or outward-facing operations, and
  missing product intent (see `AGENTS.md`).
- The old plans move to `spec/archive/plans/` as read-only history.

## Consequences

- Much less prose to keep in sync. ADRs are never rewritten, only superseded.
- Review moves from plan documents to diffs and to tests on all three hosts.
- Implementation steps for future work are no longer kept in the repository.
  Git history and PR descriptions are the record.
- The archived plans may contradict current code. ADRs and the code win.
