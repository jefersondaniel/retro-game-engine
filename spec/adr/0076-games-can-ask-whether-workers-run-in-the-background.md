# 0076. Games can ask whether workers run in the background

- Status: Accepted
- Date: 2026-11-12

## Context

Workers ([0022](0022-threading-and-workers.md)) run on a thread or in a Web
Worker, and in a browser that cannot start Web Workers they run on the main
thread inside `Workers::pump`, with a console warning. A game could not tell
which: every call behaves the same, only slower. That is right for a worker
whose messages are short. A game whose worker takes seconds over one message
would stall its frames for as long, and would rather stop that work and tell
the player that the browser is not supported.

Other engines let a game ask. Godot answers `OS.has_feature("threads")` with
whether the build has threads (`core/os/os.cpp` at `b251066`), and games
written for both kinds of web export branch on it. Bevy's single-threaded
task pool, the one used on wasm, answers `thread_num()` with 1
(`bevy_tasks/src/single_threaded_task_pool.rs` at `ae61521`).

## Decision

- `Workers::run_in_background()` answers whether workers run off the game
  thread. The executor answers it (`WorkerExecutor::runs_in_background`):
  threads always do, `Workers::inline` never does, and the Web Worker executor
  does until it falls back, at startup or when a worker fails to boot.
- It can turn `false` during a run and never turns back. A game that depends
  on background work asks every frame. When the answer is `false` it drops its
  handles, which also stops the workers that moved to the main thread, and
  tells the player.
- The fallback itself is unchanged, and stays the default: a game that does
  not ask runs as before.

## Consequences

- A game can require background work without the engine taking the inline
  executor from the games and tests that rely on it.
- The answer is one for all of a game's workers. After one Web Worker fails to
  boot, the workers that did boot keep running in the background while the
  answer is already `false`; a game that wants them keeps them.
- A worker that failed to boot is found out when its link is polled, in
  `pump`. A game that asks in the same frame and drops its handles has run
  none of that worker's messages on the main thread: the inline executor runs
  them in the next `pump`.
