# 0021. Persistent game storage with pluggable backends

- Status: Accepted
- Date: 2026-10-29

## Context

No host let a game keep data after it closed, so settings, progress, and high
scores were lost on exit, and user-rebindable input had nowhere to live. The
three hosts store data in different places (files on desktop and libretro,
browser storage on the web), and browser storage only completes through
callbacks. Game makers also want to choose where data goes, for example
memory only for a kiosk build or a sync service. `Game::frame` must never
block on I/O ([ADR 0005](0005-single-threaded-game-thread.md)).

## Decision

- Saved data is a key-value store of byte values, `Storage`, exposed as
  `ctx.storage` on `FrameContext`. `get`, `contains_key`, and `keys` read an
  in-memory copy. `set` and `remove` return `Result<(), StorageError>` and
  update memory immediately; `flush` asks for an early write and `status`
  returns `StorageStatus::{Saved, Saving, Failed(String)}`.
- Data is identified by `GameConfig::storage_id: StorageId`. The default is
  unset, which disables storage (`StorageError::Disabled`). Ids and keys use
  `[A-Za-z0-9._-]`, start with a letter or digit, and are not Windows device
  names, so file backends can use them as file names on every OS. Ids are at
  most 128 bytes; an invalid id fails startup.
- Limits: `MAX_STORAGE_KEY_LEN` (64 bytes), `MAX_STORAGE_VALUE_BYTES`
  (1 MiB), and `MAX_STORAGE_TOTAL_BYTES` (16 MiB) per game. A `set` that
  breaks a limit fails and changes nothing.
- `Game::storage() -> Option<Box<dyn StorageBackend>>` chooses the backend;
  `None` uses the host default. `StorageBackend` is a non-blocking, poll-based
  trait (`start_load`/`poll_load`, `start_write`/`poll_write`) that lives on
  the game thread, so it needs no async runtime and fits callback APIs.
  Backends only move bytes: validation, limits, write coalescing, and retries
  live in `engine-core`, so every backend behaves the same.
- Hosts load everything before `Game::new`, waiting at most 10 seconds. On
  timeout native and libretro fail startup; wasm, which cannot block, starts
  the game with empty storage, a `Failed` status, and no backend, so it never
  overwrites data it did not load.
- After each frame, the host-side `StorageDriver` writes pending changes
  with at most one write in flight; later changes to a key coalesce. A failed
  write keeps the data in memory, sets `Failed`, and is retried after 2
  seconds or on `flush`. Native and libretro write everything pending before
  exit or soft reset, waiting at most 5 seconds.
- Host defaults:
  - native: `FileStorage` in the OS user-data directory (`$XDG_DATA_HOME` or
    `~/.local/share`, `~/Library/Application Support`, `%APPDATA%`);
  - libretro: `FileStorage` in the frontend save directory, falling back to
    the content directory;
  - wasm: IndexedDB, database `retro-game-engine/<id>`, store `entries`. The
    host requests persistent storage as a best effort.
- `FileStorage` layout: `<root>/<id>/<key>.bin`, written through
  `<key>.bin.tmp`, `sync_all`, and rename, so a crash leaves the old or the new
  value. `MemoryStorage` is the in-memory backend for tests and builds that
  must not write anything.

## Consequences

- Games persist small data on every host with the same code and no
  platform branches. Rebindable input can save bindings through `Storage`.
- This is user data, not the framework save states that
  [principles](../principles.md) exclude: games still serialize their own
  gameplay state into the bytes they store.
- The whole store is held in memory and loaded at startup, which is why the
  total is capped. Large or streamed saves need a custom backend design.
- There is no versioning or migration of stored values; games own their value
  formats. Changing `storage_id` abandons old data.
- The web host cannot flush on tab close: browsers do not wait for IndexedDB
  during `pagehide`. Writes start at the end of the frame that made the
  change, so the loss window is small, but games that need certainty can
  watch `status()`.
- Browsers may evict IndexedDB data under storage pressure despite the
  persistence request.
