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

4. **Wasm Runtime Basics**
   Keep browser-host fundamentals ahead of peripheral input: focus/unfocus behavior, console-first panic/error reporting, asset-load diagnostics, WebAudio unlock messaging, documented smoke commands, and the high-DPI output quality path approved by parent plan `0026`. Plan `0026.01` owns the diagnostics/lifecycle/audio-unlock slice; `0026.02` and `0026.03` own DPR backing-store and output-scale text/snapping follow-ups.

5. **Wasm Example Gallery and Runner UX**
   Improve `examples/wasm/` so examples are easy to run and compare: example selector, metadata display, docs for build commands, and eventually a small generated index once manual README updates become noisy.

## Recommended Next Plan

The next full plan should probably be **Wasm Runtime Basics**.

Reasons:

- Browser gamepad support is useful, but it is a peripheral detail compared with making the wasm host feel reliable as a runtime.
- Canvas sizing, focus handling, visible errors, load diagnostics, audio unlock feedback, and smoke documentation affect every example and make later feature work easier to verify.
- It keeps the wasm MVP focused on core host behavior while native, mobile, and libretro remain compile seams.

Likely locked decisions:

- Remaining canvas/backing-store polish after plan `0021`, especially DPR/high-DPI oversampling and any output-scale-driven cache policy.
- Focus/unfocus policy for input clearing, frame continuation, and audio behavior.
- Error-reporting surface for startup, frame, asset-load, and audio-unlock failures.
- Example/smoke documentation strategy: manual README commands vs a small helper script.
- Runtime target scope: wasm visible while native, mobile, and libretro compile-only.

Recommended first slice: fix wasm runtime basics that affect every example before adding new input devices. High-DPI oversampling is now approved by parent plan `0026` but delegated to `0026.02` / `0026.03`; keep user settings persistence, additional peripheral input, and a full example gallery out of the current runtime-diagnostics slice.

## Relationship To Backlog

Use `spec/backlog.md` to track deferred work; use this roadmap to decide ordering. If a plan implements, narrows, supersedes, or newly defers a roadmap item, update this file and the backlog together so future agents do not rediscover stale priorities.

Known backlog links:

- `Advanced 2D Renderer Features` — partly consumed by plans `0005`, `0006`, `0013`, and `0014`; guide blend modes, rectangular clipping, meshes, and palette variants have first-slice implementations, while bitmap fonts, public materials/custom shaders, render targets, cameras/helpers, native/mobile/libretro runtime polish, and advanced batching remain deferred.
- `Text Input and IME`, `Gamepad and Libretro Controller Mapping`, and `Advanced Pointer, Touch, and Cursor Input` — keep these deferred until wasm host basics are solid enough that peripheral input behavior is easy to test.
- `Docs Gallery and Example Metadata Generator` — revisit after enough examples exist that manual wasm runner use becomes friction.
- `Native, Mobile, and Libretro Runtime Host Implementations` — intentionally deferred until the wasm MVP proves the framework surface.
