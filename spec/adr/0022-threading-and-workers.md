# 0022. Single-threaded game thread with message-passing workers

- Status: Accepted
- Date: 2026-10-29
- Amended by: [0108](0108-sound-is-mixed-on-its-own-thread.md) (hosts that own their output mix on a sound thread)
- Supersedes: [0005](0005-single-threaded-game-thread.md)

## Context

[ADR 0005](0005-single-threaded-game-thread.md) kept the game thread
single-threaded and gave game code no portable way to run background work.
Games and the engine need one for physics servers, pathfinding, and
processing large binary files, and wasm decoded every asset on the browser
main thread. wasm has no shared-memory threads without cross-origin isolation
headers and a nightly `build-std`, so a Web Worker is a separate wasm instance
with its own memory, reachable only by `postMessage`.

## Decision

- The game thread stays single-threaded. `Renderer` and `Audio` are neither
  `Send` nor `Sync`; `Game::frame` is the only per-frame callback and never
  blocks. Host load pumps, the native audio ring, and libretro's thread-local
  runtime stay as 0005 decided.
- Background logic is a `Worker` actor: private state, one message at a time,
  `start`/`receive` with an `Outbox`, and no access to engine services or the
  filesystem. `Job` is stateless one-in, one-out work run by a `JobPool`.
  Only `WorkerMessage` values (`serde` + `Send + 'static`) cross.
- Games register workers by name in `Game::workers(&mut WorkerRegistry)`;
  every host creates workers from that registry, and unregistered spawns fail
  on every host. Names follow the storage-name characters; `engine.` is
  reserved.
- `ctx.workers` (`Workers`) spawns them. Hosts call `Workers::pump` once
  before each frame, so replies arrive only between frames, FIFO per worker.
  Limits: `MAX_WORKERS` (8) per game, `WORKER_MAILBOX_CAPACITY` (64) unhandled
  messages per worker; engine-owned workers do not count.
- Errors and panics stop the worker with `WorkerStatus::Failed(reason)`;
  dropping a handle stops it after its current message.
- Executors (host seam `WorkerExecutor`): native and libretro run one OS
  thread per worker and move values; exit waits for current messages
  (libretro joins, because the frontend may unload the core's code). wasm
  runs a module Web Worker per worker on the page's compiled module and moves
  postcard bytes in transferred buffers, falling back to the inline executor
  on the main thread when Web Workers cannot start. The inline executor, also
  behind `Workers::inline` for tests, always encodes.
- The web host decodes built-in PNG/JPEG images on its own `ImageDecodeJob`
  pool. Custom loader outputs are arbitrary Rust types, so they still decode
  on the main thread.

## Consequences

- Game code still needs no synchronization, and one worker runs on every
  host. Encoding bugs show up in native tests through `Workers::inline`.
- Every browser worker holds its own copy of the game's memory and costs one
  copy per message direction; large shared state is not possible.
- Reply timing depends on the machine; games that need lockstep wait for
  replies themselves (determinism stays a non-goal).
- Deferred: worker-to-worker channels, shared memory, and off-main-thread
  custom loaders (backlog: Wasm Off-Main-Thread Decoding).
