# 0005. Single-threaded game thread with host-owned load pumps

- Status: Superseded by [0022](0022-threading-and-workers.md)
- Date: 2026-10-29
- Origin: guide §1 "Threading", [0028](../archive/plans/0028-native-desktop-runtime.md), [0029](../archive/plans/0029-native-desktop-audio-output.md), [0036](../archive/plans/0036-libretro-platform.md), [0036.03](../archive/plans/0036.03-libretro-host.md)

## Context

wasm has no general shared-memory threads, libretro calls the core from the
frontend's thread, and native audio callbacks run on OS threads. One threading
model has to work on all three.

## Decision

- The game thread is single-threaded. `Renderer` and `Audio` are neither
  `Send` nor `Sync`. `Game::frame(ctx)` is the only per-frame callback and
  never blocks on I/O or parsing.
- There is no fixed-tick split. The host owns frame cadence. Libretro runs one
  `Game` frame per `retro_run` at 60 Hz.
- Each host owns its load pump: a `std::thread` worker pool on native, async
  tasks on wasm, and a bounded synchronous pump between frames on libretro.
  The load pipeline has `Send + 'static` bounds, and only pure Rust data
  crosses it.
- Native audio crosses to the `cpal` callback through a bounded lock-free SPSC
  ring. The callback never locks, allocates, decodes, or touches game state.
- Libretro keeps the runtime in thread-local storage behind a `Send` metadata
  proxy that validates the owning thread.

## Consequences

- Game code needs no synchronization.
- Heavy work (decoding, parsing) goes in a `Loader`
  ([0008](0008-custom-loaders-and-asset-paths.md)). The host's load pump runs
  it off the game thread where the platform allows. Audio decoding that
  continues after a load finishes runs on the bounded `engine-audio` workers
  ([0015](0015-audio-formats-and-budgets.md)). The engine gives game code no
  other portable way to run background work.
- Deterministic simulation is the game's job (see principles: non-goals).
