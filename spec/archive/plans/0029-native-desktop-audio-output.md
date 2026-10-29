---
id: 0029
title: Native desktop audio output
layer: host-runner
locked_decisions:
  - "Native audio output backend: add desktop OS audio output through cpal, with callback isolation kept inside engine-native"
  - "Software-mixer scope: make native desktop audibly support all current built-in audio asset routes used by examples, including WAV/short-MP3 resident PCM, OGG decoded by the native backend install worker, and long-MP3 streamed bytes"
  - "Callback bridge model: keep Audio on the game thread and feed the OS callback through a bounded lock-free ring drained by cpal"
  - "Verification contract: add automated native audio smoke coverage that proves generated non-silent samples reach the desktop output callback path"
---

# Native desktop audio output

## Context

Plan `0028` makes the native desktop runtime visible, but it intentionally preserves `Audio::new(config.audio)`, which selects the silent backend. That is useful only as a first window/render/input/load proof. It is not a production desktop game engine: audio-bearing examples appear to run but produce no sound, and the guide says native software-mixer backends must consume resident `SoundPayload::Pcm` and drive output through `Audio::fill` before native becomes an audible runtime (guide §1, §6 Audio, Appendix B).

This plan turns native desktop audio from a placeholder into a real host-runner output path while keeping game code platform-neutral. It consumes the native portion of the backlog item **Audio Runtime and Playback API** and narrows **Native, Mobile, and Libretro Runtime Host Implementations** without claiming mobile or libretro audio is done. Reference input: `spec/references/macroquad.md` §7 shows a shared mixer feeding per-OS callback backends without exposing audio handles to game code; guide §6 describes the existing `AudioBackend` seam, resident/streamed sound contract, and `Audio::fill` callback bridge.

## Locked Decisions

| # | Decision | Choice | Rationale |
|---|---|---|---|
| 1 | Native audio output backend: add desktop OS audio output through cpal, with callback isolation kept inside engine-native | Use cpal in `engine-native` desktop cfgs | `cpal` matches the guide's standalone callback model, covers Windows/macOS/Linux behind one host-local dependency, and keeps OS handles out of `engine-core` and examples. |
| 2 | Software-mixer scope: make native desktop audibly support all current built-in audio asset routes used by examples, including WAV/short-MP3 resident PCM, OGG decoded by the native backend install worker, and long-MP3 streamed bytes | Support current built-in asset routes on native | The production goal rejects silent or half-working demos; native examples currently load WAV, OGG, short MP3 PCM, and long MP3 streamed bytes, so unsupported asset routes would become visible runtime failures. |
| 3 | Callback bridge model: keep Audio on the game thread and feed the OS callback through a bounded lock-free ring drained by cpal | Use a bounded SPSC ring between `Audio::fill` and cpal | This preserves the constitution's `Audio` !Send model while avoiding locks, allocation, decode, or game-state access on the audio callback thread. |
| 4 | Verification contract: add automated native audio smoke coverage that proves generated non-silent samples reach the desktop output callback path | Add callback-path stats and smoke fixtures | The goal requires automated audio verification, so tests must prove the native backend generated non-silent output and that the cpal callback drained it when a device is available. |

## Proposed Approach

- Add target-gated desktop audio dependencies to `crates/engine-native/Cargo.toml`: `cpal` for OS audio output, an OGG Vorbis decoder for native encoded installs, and a small bounded SPSC ring dependency for callback transfer. Keep these out of `engine-core`, `engine`, examples, wasm, mobile, and libretro dependency trees unless a future gated plan deliberately promotes software-mixer decode to another host.
- Add `crates/engine-native/src/desktop/audio/` rather than expanding `runtime.rs`. Apply `spec/patterns/split-large-source-files.md`: keep modules separated into backend lifecycle, mixer voices, payload decode/install, ring/output stream, and smoke diagnostics. Each non-trivial new Rust source starts with a `//!` orientation comment.
- Replace native runtime construction of `Audio::new(config.audio)` with `Audio::with_backend(config.audio, Box::new(NativeAudioBackend::new(config.audio)?))`. Negotiate a cpal stream config at startup, prefer the requested `AudioConfig` when the device supports it, and otherwise fail with a clear native diagnostic in normal production mode rather than silently falling back to `SilentAudioBackend`.
- Implement `NativeAudioBackend` behind the existing `AudioBackend` trait. `install_sound` accepts:
  - `SoundPayload::Pcm` synchronously, resampling/remixing into the backend's output format if the source sample rate or channel count differs from `AudioConfig`.
  - `SoundPayload::Encoded { mime: "audio/ogg", .. }` by copying the bytes into a native backend install request, returning `BackendInstall::Pending`, decoding on a backend-owned worker, and completing through `poll_installs`. This keeps OGG decode off the game thread and avoids adding native-only decoder dependencies to `engine-core`.
  - `SoundPayload::Streamed { source: StreamedAudioSource::Bytes(_), mime: "audio/mpeg" }` for long MP3 music through a backend-owned decoder worker or equivalent bounded refill path that supports whole-file loop, volume, pause, resume, stop, unload, and group behavior. The cpal callback never decodes; `fill` only consumes already-decoded chunks within a bounded budget. Streamed URL remains unsupported on native unless a prior load path produces it; unsupported sources fail loudly instead of pretending to play.
- Implement a software mixer that owns backend-private `SoundId` and `PlaybackId` state, active voice cursors, pause bits, volume, pan, pitch, whole-clip looping, captured `LoopRegion`, unload/stop behavior, and finished playback events. Mixing produces interleaved i16 matching the negotiated backend output format; no allocations, I/O, parsing, or compressed decode happen in `fill`, and `fill` returns silence only when there are no active audible voices, voices are paused, or a streamed decoder underruns.
- Add a `NativeAudioOutput`/stream owner kept alive by the backend. The cpal callback drains a bounded ring into the device buffer, converts to the device sample type as needed, writes silence on underrun, and records bounded atomic diagnostics such as callbacks, drained frames, underrun frames, and observed non-zero samples. The game thread calls `Audio::fill` from `NativeRuntime::tick` after `Game::frame` and before or near rendering to keep the ring filled, following guide Appendix B.
- Keep callback ownership strictly host-local. Do not add public audio backend types to `engine`, do not expose device handles, and do not let examples branch on desktop audio. `engine-core` changes should be limited to pure helpers or visibility adjustments that are useful to all software-mixer hosts; otherwise keep the implementation in `engine-native`.
- Update docs and specs that currently say native audio is intentionally silent. `examples/README.md` should describe native audio as enabled for desktop runs and list any honest remaining limits, such as native streamed URL absence or unsupported host/device cases. Update `spec/backlog.md` to say native desktop audible output is handled by `0029` while mobile/libretro software mixers, broader streaming formats, advanced transport controls, and browser automation remain open.

## Child Plans

None. This is a leaf plan.

## Verification

- `cargo test --workspace`
- `cargo check --workspace`
- `cargo check --target wasm32-unknown-unknown --workspace`
- `cargo check -p clear-color --features libretro`
- `cargo check -p platform-scene --features native` and at least one short-SFX example such as `cargo check -p bouncing-sprite --features native`.
- Unit tests for mixer behavior: PCM install readiness, mono/stereo conversion, sample-rate conversion, volume, pan, pitch, stop, pause/resume cursor preservation, whole-clip looping, loop-region looping, unload behavior, finished playback events, streamed underrun recovery, and no allocation-prone work inside the steady-state mix path where practical.
- Loader/backend tests for native payload coverage: WAV/PCM is audible through the mixer, OGG encoded assets complete through the native backend install worker, short MP3 PCM installs successfully, long MP3 streamed bytes play/loop/pause/resume without requiring full decoded residency, and unsupported streamed URL sources fail with a clear diagnostic.
- Automated native audio smoke: run a private native fixture that creates a generated PCM tone, starts playback, pumps enough frames to fill the ring, and asserts callback diagnostics report drained frames and non-zero samples. If the current machine has no usable default output device, record `not available` for the real-device callback smoke and still run a deterministic fake-output/ring-drain smoke so CI covers the mixer and callback bridge.
- Automated visual smoke from `0028` still passes after audio is enabled; no audio plumbing may regress native window startup or GL rendering.
- Dependency isolation checks: inspect `cargo tree -p clear-color --features libretro` and wasm workspace checks to confirm `cpal` and desktop-only audio dependencies do not leak into libretro or wasm builds.
- Source inspection confirms `engine-native` owns cpal streams, callback diagnostics, and any OS/device handles; `engine-core` remains backend-agnostic; examples import only `engine::prelude::*`; and native runtime startup fails loudly rather than silently selecting the old silent backend when production audio cannot be initialized.
