# 0064. Flush requests report their own outcome

- Status: Accepted
- Date: 2026-11-10
- Amends: [0021](0021-persistent-game-storage.md) (`flush` returns a request)

## Context

[ADR 0021](0021-persistent-game-storage.md) gives `Storage` one status for
the whole store: `Saved`, `Saving`, or `Failed(reason)` until some write
succeeds. That answers "is anything unsaved?", but not "did this save work?",
which a settings screen's "Saved" message or a checkpoint notice needs. A
failure from before the save (an entry skipped at load, an older write still
waiting for its retry) keeps the store `Failed` while the new save may still
succeed, and a save that sets unchanged bytes schedules no write at all, so
watching the store's status can show a failure that isn't one or wait for a
write that never comes.

Engines with blocking storage answer per call: SDL3's
`SDL_WriteStorageFile` and LÖVE's `love.filesystem.write` return whether that
write succeeded, and Godot's `FileAccess` reports the error of the file just
written. Our writes are asynchronous on every host, as IndexedDB's are; there
each transaction reports its own `complete` or `error` event, one outcome per
request rather than one for the database.

## Decision

- `Storage::flush` returns a `StorageFlush`, a `Copy` request id. Keeping it
  is optional; a game that only wants an early write ignores it.
- `Storage::flush_status(StorageFlush) -> StorageFlushStatus` follows that
  request alone: `Saving` until a write holding every change set before the
  request succeeds (`Saved`) or fails (`Failed`). A failed request stays
  `Failed` while the engine retries, and turns `Saved` once a retry succeeds.
  A failure from before the request doesn't count against it.
- A request with nothing new to write (unchanged bytes) is `Saved` by the
  next pump, before any later change is handed over, or, while a write is in
  flight, decided by that write alone: a change set after it waits for a
  write of its own and can't hold it back.
  Disabled storage and an abandoned startup load fail every
  request.
- `StorageFlushStatus` carries no reason, so asking every frame doesn't
  allocate; `Storage::status` keeps giving the reason.
- The rule lives in `engine-core`'s storage driver, so every host and
  backend (files on desktop, Android, iOS and libretro; IndexedDB on the web;
  custom backends) reports it the same way.

## Consequences

- A game can report one save truthfully without tracking the driver's
  internals, and never shows success before the backend confirmed it.
- `flush()` used as an expression of type `()` (a `match` arm) must now be a
  statement: a small source break.
- A request covers changes set before it, not one key: a later `set` on
  another key doesn't hold it back, but a failed write holding both fails
  both, as the store writes them together.
