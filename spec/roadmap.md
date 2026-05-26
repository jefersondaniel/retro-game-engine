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
   Add enough text rendering or bitmap-font support for score, debug state, loading/error messages, and prompts such as "click to enable audio." Keep this focused on wasm-visible HUD needs before adding a full UI system.

4. **Wasm Gamepad Input**
   Add browser Gamepad API polling into the existing portable input model. Resolve host device state into portable controls before action lookup, matching the input direction from plan `0003`.

5. **Wasm Example Gallery and Runner UX**
   Improve `examples/wasm/` so examples are easy to run and compare: example selector, metadata display, docs for build commands, and eventually a small generated index once manual README updates become noisy.

## Recommended Next Plan

The next full plan should probably be **Text and HUD Wasm Slice**.

Reasons:

- Text is the next wasm-visible primitive needed for loading state, error messages, score/debug readouts, and prompts.
- It builds on the retained renderer and the wasm MVP polish needs without adding a full UI system.
- It can consume another focused part of the `Advanced 2D Renderer Features` backlog while preserving host-neutral game code.
- It can remain wasm-visible while native, mobile, and libretro stay compile seams.

Likely locked decisions:

- Text source: bitmap-font over atlas regions vs TTF rasterization first.
- Public text API scope: retained text items only vs font asset loading plus layout helpers.
- Example strategy: add a neutral text/HUD example vs update an existing demo.
- Runtime target scope: wasm visible while native, mobile, and libretro compile-only.

Recommended first slice: enough text rendering for a small HUD or browser-visible prompt. Avoid committing to a full UI system until basic text assets, retained text items, and wasm rendering behavior are proven.

## Relationship To Backlog

Use `spec/backlog.md` to track deferred work; use this roadmap to decide ordering. If a plan implements, narrows, supersedes, or newly defers a roadmap item, update this file and the backlog together so future agents do not rediscover stale priorities.

Known backlog links:

- `Advanced 2D Renderer Features` — partly consumed by plan `0005`; text/HUD can consume the next focused renderer slice.
- `Text Input and IME`, `Gamepad and Libretro Controller Mapping`, and `Advanced Pointer, Touch, and Cursor Input` — input work remains scoped to wasm MVP needs before host parity.
- `Docs Gallery and Example Metadata Generator` — revisit after enough examples exist that manual wasm runner use becomes friction.
- `Native, Mobile, and Libretro Runtime Host Implementations` — intentionally deferred until the wasm MVP proves the framework surface.
