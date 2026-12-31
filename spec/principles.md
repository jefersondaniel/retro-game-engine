# Engine Principles

These are the rules every change must respect. Each one links to the ADR that
records why. To change a principle, write an ADR that supersedes the relevant
one, update this file in the same change, and get the user's acknowledgement
before merging (see `AGENTS.md`). Code workarounds that quietly break a
principle are not allowed.

## Hosts and the `Game` contract

- One `Game` implementation runs unchanged on native desktop, Android apps,
  iOS apps, web (wasm), and libretro, launched with `engine::run!(MyGame)`.
  [ADR 0027](adr/0027-ios-app-host.md)
- Game code has no platform `cfg`s and never implements or imports host
  types. The host owns the graphics context, I/O, input sampling, audio
  output, and frame cadence. [ADR 0027](adr/0027-ios-app-host.md),
  [ADR 0003](adr/0003-workspace-crate-boundaries.md)
- Every framework or host change must compile and behave correctly on all
  five hosts. Each host must stay usable on the WebGL1/GLES2 baseline.
  [ADR 0026](adr/0026-gl-family-baseline-with-core-profile.md)
- No hard dependency on macroquad or miniquad.
  [ADR 0050](adr/0050-keep-the-screen-on.md)

## Threading and frames

- The game thread is single-threaded. `Renderer` and `Audio` are neither
  `Send` nor `Sync`. `Game::frame(ctx)` is the only per-frame callback and
  never blocks on I/O or parsing.
  [ADR 0022](adr/0022-threading-and-workers.md)
- Background work runs in workers that share no state with the game: they
  exchange only `WorkerMessage` (serde) data, replies arrive between frames,
  and every worker is registered in `Game::workers` so each host, including a
  Web Worker's separate wasm instance, can create it.
  [ADR 0022](adr/0022-threading-and-workers.md)
- A thread of the engine's own may do blocking work that a worker cannot, such as
  a network link's sockets. It runs no game code and shares only bounded queues.
  [ADR 0107](adr/0107-a-webrtc-link-between-two-players.md)
- Sound is mixed on a thread of its own wherever the platform has threads and the
  host owns the output, so a long frame does not silence it.
  [ADR 0108](adr/0108-sound-is-mixed-on-its-own-thread.md)
- Only pure Rust data crosses the load pipeline or thread boundaries.
  Backend-native handles stay inside the crate that created them.
  [ADR 0003](adr/0003-workspace-crate-boundaries.md)

## Resources and loading

- Assets are owner-scoped, generation-checked `Copy` handles. Runtime items
  are IDs. Lifetime is explicit, destroy and unload are idempotent, and stale
  or foreign handles return `StaleHandle` instead of panicking.
  [ADR 0004](adr/0004-error-handling.md),
  [ADR 0006](adr/0006-store-backed-asset-handles.md)
- Loading is submit-and-forget: handles come back synchronously and are usable
  while still pending. Loads are deduplicated by `(path, type)`, completions
  arrive out of order, and loaders produce pure data without access to
  `Renderer`, `Audio`, or the filesystem.
  [ADR 0007](adr/0007-submit-and-forget-loading.md),
  [ADR 0008](adr/0008-custom-loaders-and-asset-paths.md)

## Rendering

- The renderer is retained-mode, with typed per-item mutation. Draw order is
  `(layer.priority, item.z, insertion_order)`, and batching never reorders.
  GPU state is rebuilt automatically after a graphics reset.
  [ADR 0009](adr/0009-retained-mode-renderer.md)
- Game coordinates are logical, y-down pixels on one renderer-owned logical
  viewport. Physical output is private to each host.
  [ADR 0011](adr/0011-logical-viewport-and-coordinates.md)
- Indexed images are stored as indices and given their colours as they are
  drawn, from 8-bit indices and renderer-owned palette rows, by the GPU or by
  the CPU renderer; no host keeps an RGBA copy of one.
  [ADR 0030](adr/0030-gpu-palettes-atlases-and-large-images.md),
  [ADR 0096](adr/0096-an-indexed-image-takes-its-palette-where-it-is-drawn.md)

## Audio

- Audio is direct-call (`play` / `stop` / `set_params` / `pause` / `resume`)
  with no event queue. `AudioBackend` is a host seam that game code never
  sees. [ADR 0034](adr/0034-loop-regions-in-frames-on-every-sound.md),
  [ADR 0035](adr/0035-audio-formats-streaming-and-pcm-streams.md)

## API style

- `anyhow::Result` at fallible API boundaries, with `thiserror` types that can
  be downcast. [ADR 0004](adr/0004-error-handling.md)
- Game-facing APIs read like game intent: `glam` math types, builders,
  intent-named constructors, and no compatibility shims while the engine is a
  prototype. [ADR 0017](adr/0017-game-facing-api-style.md)

## Non-goals

- **No save-state support in the framework.** Games serialize their own
  gameplay state. There is no `SaveStateGame` and no restore protocol.
- **No framework-owned fixed tick or determinism.** Deterministic gameplay
  for netplay, replays, or rollback is the game's responsibility.
