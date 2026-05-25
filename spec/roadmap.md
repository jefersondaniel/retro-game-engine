# Roadmap

This roadmap records the current product direction. It is not an approved implementation plan and does not override `spec/constitution.md`, approved locked decisions, or `spec/backlog.md`. Use it during Phase 0 shaping and Phase 1 exploration to choose the next plan candidate and to understand why some backlog items remain deferred.

## Current Goal

Build a useful wasm-first MVP of the engine before broadening runtime work to native, mobile, and libretro.

The MVP should make `engine-wasm` feel like a real reference host runner while keeping game code platform-neutral and preserving the single `Game` implementation contract for all targets. Native, mobile, and libretro crates should continue to compile honestly as seams until the wasm MVP proves enough framework surface.

## Near-Term Order

1. **Wasm MVP Polish**
   Make the browser host feel like an engine runtime, not only a demo shell. Candidate scope: canvas scaling, resize policy, focused/unfocused state, visible panic/error reporting, asset-load diagnostics, WebAudio unlock messaging, and documented smoke commands.

2. **Sprite Atlas and Animation**
   Add the next core retro rendering primitive after single-image sprites. Candidate scope: `Atlas`, `AtlasRegion`, retained sprite sources backed by regions, and a simple frame-animation example using existing Kenney spritesheets. Prefer atlas regions plus manual frame animation first; defer full external spritesheet metadata parsing unless a plan deliberately chooses a format.

3. **Text and HUD**
   Add enough text rendering or bitmap-font support for score, debug state, loading/error messages, and prompts such as "click to enable audio." Keep this focused on wasm-visible HUD needs before adding a full UI system.

4. **Wasm Gamepad Input**
   Add browser Gamepad API polling into the existing portable input model. Resolve host device state into portable controls before action lookup, matching the input direction from plan `0003`.

5. **Wasm Example Gallery and Runner UX**
   Improve `examples/wasm/` so examples are easy to run and compare: example selector, metadata display, docs for build commands, and eventually a small generated index once manual README updates become noisy.

## Recommended Next Plan

The next full plan should probably be **Sprite Atlas and Animation Wasm Slice**.

Reasons:

- It is the largest missing retro-engine primitive after image loading, input, and audio.
- It builds directly on the retained sprite renderer from plan `0002`.
- It can make the MVP example feel game-like without widening host runtime scope.
- It consumes a focused part of the `Advanced 2D Renderer Features` backlog.
- It can remain wasm-visible while native, mobile, and libretro stay compile seams.

Likely locked decisions:

- Atlas source: runtime `Atlas` from an image plus explicit regions vs loading external metadata.
- First metadata format: no external format yet vs Kenney XML vs JSON/RON.
- Animation API location: framework core vs helper.
- Example strategy: update `bouncing-sprite` vs add a neutral `sprite-animation` example.
- Runtime target scope: wasm visible while native, mobile, and libretro compile-only.

Recommended first slice: atlas regions plus manual frame animation. Avoid committing to a long-lived spritesheet metadata format until the engine has at least one more example proving what metadata game authors need.

## Relationship To Backlog

Use `spec/backlog.md` to track deferred work; use this roadmap to decide ordering. If a plan implements, narrows, supersedes, or newly defers a roadmap item, update this file and the backlog together so future agents do not rediscover stale priorities.

Known backlog links:

- `Advanced 2D Renderer Features` — partly consumed by the recommended sprite atlas and animation plan.
- `Text Input and IME`, `Gamepad and Libretro Controller Mapping`, and `Advanced Pointer, Touch, and Cursor Input` — input work remains scoped to wasm MVP needs before host parity.
- `Docs Gallery and Example Metadata Generator` — revisit after enough examples exist that manual wasm runner use becomes friction.
- `Native, Mobile, and Libretro Runtime Host Implementations` — intentionally deferred until the wasm MVP proves the framework surface.
