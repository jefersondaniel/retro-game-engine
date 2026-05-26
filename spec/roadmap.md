# Roadmap

This roadmap records the current product direction. It is not an approved implementation plan and does not override `spec/constitution.md`, approved locked decisions, or `spec/backlog.md`. Use it during Phase 0 shaping and Phase 1 exploration to choose the next plan candidate and to understand why some backlog items remain deferred.

## Current Goal

Build a useful wasm-first MVP of the engine before broadening runtime work to native, mobile, and libretro.

The MVP should make `engine-wasm` feel like a real reference host runner while keeping game code platform-neutral and preserving the single `Game` implementation contract for all targets. Native, mobile, and libretro crates should continue to compile honestly as seams until the wasm MVP proves enough framework surface.

## Near-Term Order

1. **Wasm MVP Polish**
   Make the browser host feel like an engine runtime, not only a demo shell. Candidate scope: canvas scaling, resize policy, focused/unfocused state, visible panic/error reporting, asset-load diagnostics, WebAudio unlock messaging, and documented smoke commands.

2. **Sprite Atlas and Animation**
   Covered by plan `0005`: image-backed atlas regions, retained sprite sources backed by regions, and a simple manual frame-animation example using existing Kenney spritesheets. External spritesheet metadata parsing remains deferred unless a later plan deliberately chooses a format.

3. **Text and HUD**
   Covered by plan `0006`: Kenney TTF loading, retained text items, basic alignment/wrapping helpers, shared glyph atlas pages, and a wasm-visible HUD example. Bitmap fonts, shaping, rich text, and UI widgets remain deferred.

4. **Wasm Gamepad Input**
   Add browser Gamepad API polling into the existing portable input model. Resolve host device state into portable controls before action lookup, matching the input direction from plan `0003`.

5. **Wasm Example Gallery and Runner UX**
   Improve `examples/wasm/` so examples are easy to run and compare: example selector, metadata display, docs for build commands, and eventually a small generated index once manual README updates become noisy.

## Recommended Next Plan

The next full plan should probably be **Wasm Gamepad Input**.

Reasons:

- Browser gamepad support is the next roadmap item after the TTF HUD slice.
- It can extend the portable input model from plan `0003` without adding raw browser APIs to game code.
- It keeps the wasm MVP focused on real runtime UX while native, mobile, and libretro remain compile seams.

Likely locked decisions:

- Browser Gamepad API polling strategy and frame timing.
- Portable player-control mapping for gamepads without raw host device leakage.
- Example strategy: update an existing interactive demo vs add a focused gamepad demo.
- Runtime target scope: wasm visible while native, mobile, and libretro compile-only.

Recommended first slice: enough browser gamepad polling for one player through the existing portable action map. Avoid committing to rebinding UI, persisted profiles, haptics, or libretro controller parity in the same slice.

## Relationship To Backlog

Use `spec/backlog.md` to track deferred work; use this roadmap to decide ordering. If a plan implements, narrows, supersedes, or newly defers a roadmap item, update this file and the backlog together so future agents do not rediscover stale priorities.

Known backlog links:

- `Advanced 2D Renderer Features` — partly consumed by plans `0005` and `0006`; bitmap fonts, cameras, clipping, meshes, palette variants, and advanced batching remain deferred.
- `Text Input and IME`, `Gamepad and Libretro Controller Mapping`, and `Advanced Pointer, Touch, and Cursor Input` — gamepad input can consume the next focused wasm input slice before host parity.
- `Docs Gallery and Example Metadata Generator` — revisit after enough examples exist that manual wasm runner use becomes friction.
- `Native, Mobile, and Libretro Runtime Host Implementations` — intentionally deferred until the wasm MVP proves the framework surface.
