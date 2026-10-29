# 0004. `anyhow` at API boundaries, `thiserror` for typed errors

- Status: Accepted
- Date: 2026-10-29
- Origin: guide §1 "Error Handling", [0011](../archive/plans/0011-centralized-resource-stores.md), [0032.02](../archive/plans/0032.02-owner-scoped-resource-handles.md)

## Context

Game authors need errors that are easy to propagate with `?`. Tests and
helpers sometimes need to tell specific failures apart, such as a stale handle.

## Decision

- Fallible public APIs return `anyhow::Result`.
- Concrete error types use `thiserror` and are downcastable from
  `anyhow::Error`.
- Operations on stale or foreign handles return a contextual `StaleHandle`
  error and never panic. Destroy and unload are idempotent and succeed on
  handles that are already gone.
- Invalid configuration (input bindings, viewport sizes, loader registration)
  fails at startup or at the call with a clear message, rather than being
  silently ignored.

## Consequences

- One error type at call sites, with typed inspection still available.
- Library code must not `unwrap` on data that comes from games or assets.
