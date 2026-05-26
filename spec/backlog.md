# Backlog

This file indexes meaningful work that was intentionally deferred by an approved plan. It is not a task tracker for every nice-to-have idea; it is a discoverability aid for future planning agents so postponed scope does not get buried in old `Out of scope` sections.

## How To Use

- Add or update an entry when a plan deliberately defers work that future plans are likely to rediscover.
- Keep entries short and link the source plan.
- Mark an entry `Done` only when the implementation is merged and the source plan's `Status` section references that merge.
- Do not use this file to override the constitution, guide, locked decisions, or an approved plan. If an entry conflicts with those artifacts, fix the authoritative artifact through the normal planning workflow.

## Entry Schema

```markdown
### Short Deferred Item

- Status: Open | Planned in <plan id> | Done | Superseded
- Source: [`NNNN-plan.md`](plans/NNNN-plan.md)
- Deferred because: One sentence explaining why it was not in that plan.
- Revisit when: Concrete trigger that should make future planning consider it.
- Notes: Optional constraints or likely reference anchors.
```

## Open Items

### Native, Mobile, and Libretro Runtime Host Implementations

- Status: Open
- Source: [`0002-bouncing-sprite.md`](plans/0002-bouncing-sprite.md), [`0003-portable-input-wasm.md`](plans/0003-portable-input-wasm.md)
- Deferred because: Early bootstrap plans prioritized wasm-visible proof while keeping sibling host crates as compile seams.
- Revisit when: A feature needs runtime behavior beyond wasm, or before treating examples as cross-host runnable.
- Notes: Preserve the single `Game` contract and host-owned seams for loading, rendering, audio, and input.

### Full Default Loader Coverage

- Status: Open
- Source: [`0002-bouncing-sprite.md`](plans/0002-bouncing-sprite.md), [`0004-audio-runtime-wasm.md`](plans/0004-audio-runtime-wasm.md)
- Deferred because: The first asset slice exercised PNG only, and the first audio slice exercises OGG through WebAudio without implementing every promised asset/font/binary/default decode path.
- Revisit when: Examples or tests need audio, fonts, binary assets, JPEG, WAV, OGG, or custom loader registration.
- Notes: The constitution still describes the intended broader loading model; after plan 0004, narrow this entry to the remaining unimplemented defaults.

### Advanced 2D Renderer Features

- Status: Planned in 0005
- Source: [`0002-bouncing-sprite.md`](plans/0002-bouncing-sprite.md), [`0005-sprite-atlas-animation-wasm.md`](plans/0005-sprite-atlas-animation-wasm.md)
- Deferred because: The sprite slice implemented retained images, layers, and sprites only; plan `0005` takes the first atlas-region and manual-animation slice.
- Revisit when: A demo or helper requires indexed images, palette variants, meshes, text, clipping, cameras, runtime atlas packing, or batching beyond shared spritesheet texture reuse.
- Notes: Keep browser/WebGL backend details out of `engine-core` and preserve CPU mirrors for reset safety.

### Audio Runtime and Playback API

- Status: Planned in 0004
- Source: [`0002-bouncing-sprite.md`](plans/0002-bouncing-sprite.md), [`0004-audio-runtime-wasm.md`](plans/0004-audio-runtime-wasm.md)
- Deferred because: The asset-backed sprite plan intentionally avoided audio while proving image loading and rendering.
- Revisit when: Adding an audio playback example, software mixer backend, WebAudio backend, or asset-backed sound loading.
- Notes: Follow the direct-call audio model in the constitution and guide.

### Text Input and IME

- Status: Open
- Source: [`0003-portable-input-wasm.md`](plans/0003-portable-input-wasm.md)
- Deferred because: The first input slice separated physical controls from text entry and kept `TextInputSnapshot` empty.
- Revisit when: UI widgets, name entry, console input, chat, or editor tooling needs text.
- Notes: Do not conflate text input with keyboard control mappings.

### Gamepad and Libretro Controller Mapping

- Status: Open
- Source: [`0003-portable-input-wasm.md`](plans/0003-portable-input-wasm.md)
- Deferred because: The first input slice focused on wasm keyboard and primary pointer while preserving a compatible player-control shape.
- Revisit when: Browser Gamepad API, native gamepad, or libretro controller support becomes a runtime goal.
- Notes: Resolve host device data into portable controls before game action lookup.

### Advanced Pointer, Touch, and Cursor Input

- Status: Open
- Source: [`0003-portable-input-wasm.md`](plans/0003-portable-input-wasm.md)
- Deferred because: The first input slice modeled only one primary pointer with inside-only logical coordinates.
- Revisit when: A feature requires multi-touch gestures, pointer capture policy, wheel scrolling, raw mouse lock, custom cursor, or mobile virtual controls.
- Notes: Keep platform-specific event details inside host runners.

### User-Rebindable Input Configuration

- Status: Open
- Source: [`0003-portable-input-wasm.md`](plans/0003-portable-input-wasm.md)
- Deferred because: The first action-map slice used static `GameConfig.input` bindings and excluded raw-key bindings, profiles, persisted settings, and rebinding UI.
- Revisit when: A game or editor needs user-configurable controls.
- Notes: Preserve portable-control actions as the host-neutral layer; persisted formats require locked decisions.

### Fixed-Tick Input Buffering, Replay, and Netplay Semantics

- Status: Open
- Source: [`0003-portable-input-wasm.md`](plans/0003-portable-input-wasm.md)
- Deferred because: The engine constitution leaves fixed-tick determinism and replay/rollback semantics to games/helpers, not the framework core.
- Revisit when: A helper crate targets fighting-game compatibility, deterministic replay, rollback, or libretro netplay.
- Notes: Any framework-level change here may require a constitutional amendment.

### Docs Gallery and Example Metadata Generator

- Status: Open
- Source: [`0002-bouncing-sprite.md`](plans/0002-bouncing-sprite.md)
- Deferred because: Early examples are maintained manually while the wasm shell and example metadata shape are still stabilizing.
- Revisit when: Example count grows enough that manual `examples/README.md` updates become error-prone.
- Notes: Use `spec/references/bevy-examples.md` before planning docs/example infrastructure.
