---
id: 0004
title: Audio Runtime Wasm Slice
layer: framework
locked_decisions:
  - "Runtime target scope: wasm-audible audio while native, mobile, and libretro remain compile seams"
  - "Public audio API slice: direct-call Sound playback with PlayParams, PlaybackHandle, and groups"
  - "Wasm decode path: browser-native encoded decode through WebAudio without leaking backend handles"
  - "Browser unlock policy: suppress pre-unlock playback and make alternate non-queue policies possible later"
  - "Example strategy: extend the existing bouncing-sprite example with sfx_jump.ogg on bounce"
---

# Audio Runtime Wasm Slice

## Context

The engine guide already defines the direct-call audio contract: games load `Sound` handles through `ctx.assets.load_audio(path)`, call `ctx.audio.play(&sound, params)?` inside `frame`, and never import backend types. Plan `0002-bouncing-sprite` intentionally deferred audio while proving asset-backed sprite rendering, and `spec/backlog.md` now points audio examples and sound loading at the open Audio Runtime and Playback API item.

This slice implements the first audible proof of that contract without expanding all host runners at once. The existing platform-neutral `examples/bouncing-sprite` crate will load the committed Kenney `sfx_jump.ogg` asset and play it whenever the sprite changes direction by bouncing. The same example remains portable Rust that imports only `engine::prelude::*`; the audible runtime proof is wasm because native, mobile, and libretro runners are still compile seams. Relevant anchors are guide §1 "Loading: Submit-and-Forget", guide §6 "Assets", guide §6 "Audio", guide §Audio Contract, `spec/references/macroquad.md` §7, `spec/references/libretro.md` §8, and `spec/patterns/platform-neutral-examples.md`.

## Locked Decisions

| # | Decision | Choice | Rationale |
|---|---|---|---|
| 1 | Runtime target scope: wasm-audible audio while native, mobile, and libretro remain compile seams | Wasm audible, others compile | Produces an end-to-end sound demo now without pretending the still-placeholder sibling host runners have real runtime output. |
| 2 | Public audio API slice: direct-call Sound playback with PlayParams, PlaybackHandle, and groups | Guide-aligned direct calls | Matches the constitution and gives examples the API they will keep using for SFX and fully loaded looped music. |
| 3 | Wasm decode path: browser-native encoded decode through WebAudio without leaking backend handles | Encoded WebAudio decode | Uses the browser's native decode path on wasm while preserving pure Rust payloads and backend-private JS handles. |
| 4 | Browser unlock policy: suppress pre-unlock playback and make alternate non-queue policies possible later | Suppress before unlock | Avoids delayed sound bursts after the first gesture while keeping unlock behavior host-owned and game-code-free. |
| 5 | Example strategy: extend the existing bouncing-sprite example with sfx_jump.ogg on bounce | Update bouncing-sprite | Keeps the visible proof in the platform-neutral example that already exercises assets, rendering, and input. |

## Proposed Approach

In `crates/engine-core`:

- Replace the inert `Audio` placeholder with the first guide-aligned public API: `Sound`, `SoundData`, `SoundPayload`, `DecodedPcm`, `PlayParams`, `PlaybackHandle`, `AudioGroupId`, `AudioBackend`, and `AudioUnlockPolicy` if needed to keep pre-unlock handling backend-configurable without changing game code.
- Add `Assets::load_audio(path) -> Sound`, `AssetKind::Sound`, and `LoadedAsset::Sound(SoundData)` through the same load-channel path that images use. Deduplicate by `(path, asset type)`, not by path alone.
- Keep loader payloads pure Rust. `SoundPayload::Encoded { bytes, mime }` may flow through `LoadedAsset` and asset state; WebAudio `AudioBuffer`, nodes, promises, and contexts must stay inside `engine-wasm`.
- Implement OGG loading for this slice by preserving encoded OGG bytes as `SoundPayload::Encoded { mime: "audio/ogg" }`. Leave WAV/default-loader completion discoverable in the backlog unless implemented in the same diff.
- Make `audio.play(&sound, PlayParams { looping, volume, pan, pitch, group })?` allocate a `PlaybackHandle`, fail only for stale `AudioGroupId`, queue while a sound is still loading/installing, no-op for failed sounds, and suppress rather than queue when the active backend reports audio locked by host policy.
- Implement `Audio::prepare()` so loaded sounds move from installing to backend-installed readiness, asynchronous backend installs can complete on later frames, and queued voices start once readiness flips.
- Implement `Audio::fill(&mut [i16])` as the software-mixer seam. A full native/mobile/libretro device integration is out of scope, but the API should remain testable and compatible with a later `CpuMixerBackend`.
- Add tests for audio load deduplication by sound asset type, play-on-loading queue behavior, failed sound no-op behavior, group stale-handle behavior, looping flag retention, and pre-unlock suppression if the policy is represented in core.

In `crates/engine-wasm`:

- Construct `Audio` with a `WebAudioBackend` instead of `Audio::new(AudioConfig)` placeholder behavior.
- Create and own a browser `AudioContext`, decode encoded OGG via `AudioContext.decodeAudioData`, and store resulting `AudioBuffer` values only inside the wasm backend.
- Resume the `AudioContext` on the first canvas-scoped pointer or mapped-key gesture. Before unlock, playback calls are suppressed and must not be queued for later burst playback. The backend should make this policy explicit enough that future non-queue policies can be added without changing the game-facing `Audio` API.
- Drain asynchronous decode completions from `Audio::prepare()`/backend polling. Decode failure marks the `Sound` failed and any queued voices finish silently.
- Start one-shot and looping WebAudio buffer sources from `play`, with initial support for volume and looping. Pan and pitch may be stored and accepted even if the first backend implements them minimally, as long as behavior is documented and tests cover state handling.

In `examples/`:

- Update `examples/bouncing-sprite` to load `examples/assets/kenney-new-platformer-pack/sounds/sfx_jump.ogg` once in `new` and store the `Sound` in game state.
- Play `sfx_jump.ogg` exactly once for each real wall bounce/direction change. Avoid per-frame retriggers while clamped at an edge.
- Keep the example platform-neutral: no `cfg`, no `web_sys`, no backend imports, and only `engine::prelude::*`.
- Update the source `//!` summary, `[package.metadata.example]` description, `examples/README.md`, and `examples/wasm/README.md` to mention audio and browser unlock.

For fully loaded music:

- `Sound` is not SFX-only. A music track can be loaded as a full `Sound` and repeated with `PlayParams { looping: true, ..Default::default() }` when the memory cost is acceptable.
- Streaming-from-disk/network audio is out of scope. Do not add `MusicStream`, chunked decode, seek, refill buffers, or underrun policy in this slice.

Out of scope:

- Native, mobile, and libretro audible runtime host implementations.
- Streaming-from-disk/network audio. Fully loaded looped music remains in scope through `Sound` plus `PlayParams::looping`.
- Spatial audio, effect buses, filters, voice priority/caps, and streaming-specific seek/fade policy.
- A separate audio example crate; the visible proof is the existing bouncing sprite example.
- Queueing pre-unlock browser audio for later playback.

## Child Plans

None. This is a leaf plan.

## Verification

- `cargo fmt --all --check`
- `cargo test --workspace`
- `cargo check --workspace`
- `cargo check -p engine-native`
- `cargo check -p engine-mobile`
- `cargo check -p engine-libretro`
- `cargo check --target wasm32-unknown-unknown -p engine-wasm`
- `cargo check --target wasm32-unknown-unknown -p bouncing-sprite`
- `cargo check --workspace --features libretro`
- Unit tests for sound load deduplication by `(path, asset type)`, one-shot `load_channels()`, queued play on loading sounds, failed sound no-op behavior, stale group errors, looping parameter propagation, and pre-unlock suppression if represented in core.
- Build the platform-neutral example into the shared wasm shell:
  - `cargo build --target wasm32-unknown-unknown -p bouncing-sprite`
  - `wasm-bindgen --target web --out-dir examples/wasm/target --out-name wasm_example target/wasm32-unknown-unknown/debug/bouncing_sprite.wasm`
  - `python3 -m http.server 3000 --bind 0.0.0.0 --directory .`
- Open `http://localhost:3000/examples/wasm/`, click or press a mapped key to unlock browser audio, and confirm `sfx_jump.ogg` is fetched, decoded by WebAudio, and heard once per wall bounce with no console errors.
- Before the first gesture, let the sprite bounce, then unlock audio and confirm there is no delayed burst of queued pre-unlock sounds.
- Inspect code to confirm no browser/WebAudio types appear outside `engine-wasm`.
