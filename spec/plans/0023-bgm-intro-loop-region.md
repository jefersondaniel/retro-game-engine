---
id: 0023
title: BGM intro->loop region for music playback
layer: framework
locked_decisions:
  - "Loop-point units and constructor: seconds (f32) with LoopRegion::seconds(start..end) -> anyhow::Result<LoopRegion>"
  - "API placement and mutation semantics: optional LoopRegion on PlayParams; loop regions are captured at play time and not changed by set_params"
  - "Support matrix and teaching surface: wasm resident audio honors regions; streamed wasm media loops whole-file; native/mobile/libretro remain compile seams; add one resident fixture example"
---

# BGM intro->loop region for music playback

## Context

Background music in retro games commonly has a one-shot intro followed by a repeating loop region. The engine currently supports only whole-clip looping through `PlayParams::looping` in `crates/engine-core/src/audio.rs`; no loop-point concept exists in framework API, wasm backend code, examples, or guide snippets.

This is a generic audio capability motivated by BGM, including M.U.G.E.N-style tracks, not a new music subsystem. Plan `0012` established the single `Sound` handle for resident and streamed audio and explicitly deferred loop-point metadata/cue points. This plan adds playback-side loop regions only: asset-embedded tags such as WAV `smpl`, OGG loop comments, cue points, seeking, pause/resume, crossfades, and a dedicated `Music` handle stay out of scope.

Guide anchors: `spec/references/game-engine-guide.md` §Audio Contract / `PlayParams`, §Play-on-loading semantics, §Readiness invariant, §Resident vs streamed audio, and Appendix A audio API declarations. Constitution anchors: §3 single-threaded game thread, §5 submit-and-forget loading, §7 direct-call audio/backend seam, and §8 platform independence. Patterns: `spec/patterns/readable-game-facing-api.md`, `spec/patterns/platform-neutral-examples.md`, and `spec/patterns/split-large-source-files.md`.

Backlog: this narrows `spec/backlog.md` item **Audio Runtime and Playback API** by adding first-slice intro->loop playback for resident audio, while preserving broader streamed transport controls, asset-embedded metadata, browser automation, and native/mobile/libretro audible runtime work as open follow-up scope.

Advisory reference research supports the shape. Web Audio exposes `AudioBufferSourceNode.loopStart` and `loopEnd` as seconds and has no equivalent region API for `HTMLMediaElement` streaming. Godot commit `c96e11965f1568343c65d783833250a6a9411cb2` stores WAV loop begin/end in frame units (`scene/resources/audio_stream_wav.h:107-123`, `scene/resources/audio_stream_wav.cpp:448-461`) and MP3 loop offset in seconds (`modules/mp3/audio_stream_mp3.cpp:247-260`). Bevy commit `564eb4fc3383b7b61d871ce1c28318f79459c56c` applies `PlaybackSettings` once at play start and documents that later settings changes do not affect already-playing audio (`crates/bevy_audio/src/audio.rs:28-32`, `:61-70`, `:246-247`; `crates/bevy_audio/src/audio_output.rs:144-166`). `quad-snd` commit `0311e41ba6a27d13491a9a8c93d855dc4969070c` is a downscope reference: `PlaySoundParams` supports whole-file `looped` only (`src/lib.rs:34-46`; `src/mixer.rs:227-229`; `src/web_snd.rs:65-67`).

## Locked Decisions

| # | Decision | Choice | Rationale |
|---|---|---|---|
| 1 | Loop-point units and constructor: seconds (`f32`) with `LoopRegion::seconds(start..end) -> anyhow::Result<LoopRegion>` | Seconds via fallible range constructor | Seconds match Web Audio and music-facing precedent; the range constructor keeps units visible, avoids two-argument order traps, and enforces invariants before `PlayParams` can store a region. |
| 2 | API placement and mutation semantics: optional `LoopRegion` on `PlayParams`; loop regions are captured at play time and not changed by `set_params` | `Option<LoopRegion>` on `PlayParams`; `loop_region(region)` implies looping; `Audio::play` captures the region for queued and active voices; `set_params` never changes or clears that captured region | Keeps the direct-call `Sound`/`PlayParams` API from plan `0012` while making loop-region behavior misuse-resistant for play-on-loading voices and active playback. |
| 3 | Support matrix and teaching surface: wasm resident audio honors regions; streamed wasm media loops whole-file; native/mobile/libretro remain compile seams; add one resident fixture example | Implement wasm resident intro->loop, document streamed whole-file limitation, keep sibling hosts compile-only, and update a platform-neutral example with one short resident fixture | Honest about the current wasm-first runtime while giving authors a real portable example that does not imply streamed MP3 regions work. |

Revised gate 2026-06-05: user accepted the range constructor, play-time freeze semantics, and resident fixture example after review found constructor, queued `set_params`, and example-scope issues in the original gated draft.

## Proposed Approach

Implement this as one framework leaf plan. Preserve the public `ctx.audio.play(sound, params)?` shape, one `Sound` handle, direct-call audio model, backend-private native handle rule, and submit-and-forget loading model. Do not add `Music`, `load_music`, asset-embedded loop metadata, or host-specific game code.

In `engine-core` public API:

- Add `LoopRegion` in `crates/engine-core/src/audio.rs` as a small `Copy + Clone + Debug + PartialEq` value with private `start_seconds` and `end_seconds` fields.
- Provide `pub fn seconds(range: std::ops::Range<f32>) -> anyhow::Result<LoopRegion>` and accessors `start_seconds(self) -> f32`, `end_seconds(self) -> f32`, and `duration_seconds(self) -> f32`.
- Enforce construction invariants inside `LoopRegion::seconds`: both bounds finite, `start >= 0.0`, and `start < end`. Invalid regions return `anyhow::Err` and never panic. There is no public constructor that can create an invalid `LoopRegion`.
- Add `pub loop_region: Option<LoopRegion>` to `PlayParams`. `PlayParams` remains `Copy` and heap-free.
- Add `PlayParams::loop_region(region: LoopRegion) -> Self`, which stores the region and sets `looping = true`.
- Define builder precedence exactly: `PlayParams::default()` is one-shot; `.looped()` loops the whole clip by setting `looping = true` and clearing any region; `.loop_region(region)` enables intro->loop by storing the region and setting `looping = true`; `.one_shot()` clears the region and sets `looping = false`; last builder call wins before `play`.
- Re-export `LoopRegion` from `crates/engine-core/src/lib.rs` and from `crates/engine/src/lib.rs` prelude so examples can use only `engine::prelude::*`.

In `engine-core` playback state:

- Treat loop region selection as play-time state. `Audio::play` captures the `Option<LoopRegion>` chosen by the submitted `PlayParams` into private playback state before the voice can queue.
- `Audio::set_params` must not change or clear the captured loop region for queued or active voices. It updates only live-adjustable fields and supported whole-file loop behavior for voices that started without a loop region.
- For voices started with a loop region, `set_params` ignores later `loop_region` and `looping` changes for loop-mode purposes while still applying supported volume, pan, pitch, and group semantics. This prevents common volume updates such as `PlayParams::default().volume(0.5)` from accidentally erasing BGM loop boundaries.
- Do not store invalid loop-region data through `set_params`. Because `LoopRegion` is construction-valid, `set_params` does not need numeric loop validation, but tests must prove it does not smuggle a changed region into queued backend playback.
- When a queued voice becomes ready in `Audio::prepare`, pass the originally captured play-time region to `AudioBackend::play`. Do not validate or convert loop regions on every `prepare()` tick; there should be no loop-region-specific allocation or repeated traversal beyond the existing queued playback scan.
- Reword any implementation notes that say loop regions survive `prepare` “for free” to the precise invariant above: no additional per-prepare loop work beyond existing queued voice start.

In the backend seam:

- Keep the backend trait signature unchanged: `AudioBackend::play(&mut self, sound: BackendSoundId, params: &PlayParams) -> Result<BackendPlay>`. Do not claim zero compile impact. Struct literals, tests, guide snippets, prelude exports, and backend playback records must be updated for the new field/state.
- Add or adjust backend-facing state so a voice knows whether it started with a loop region. Backends must not infer active loop-mode only from later `PlayParams` replacement.
- Duration-relative validation is backend responsibility, not core responsibility. Core validates only numeric shape because queued sounds may not be installed yet and decoded duration lives behind backend/private install state.
- Resident backends that know decoded duration at voice start must apply a single start-time policy before audible playback: reject the voice when `start >= duration` or `end > duration`. For ready sounds, that rejection surfaces through the existing `Audio::play` result. For queued play-on-loading voices, the failed backend start surfaces through `Audio::prepare`/host diagnostics once, marks the playback finished, and must not retry on every later `prepare` tick. Do not silently clamp and do not push duration correction into `Audio::fill`, callbacks, or repeated `prepare` work.
- Future software mixers must convert seconds to sample-frame indices once in `AudioBackend::play` or equivalent voice-start code, store those indices in voice state, and do only bounded cursor compare/wrap work in `fill`. No allocation, locks, decoding, metadata lookup, or float math belongs in platform audio callbacks or `Audio::fill` for loop-region handling.

In `engine-wasm`:

- Resident path (`play_buffer` in `crates/engine-wasm/src/audio.rs`) honors captured loop regions by first checking the region against `AudioBuffer::duration()`, then calling `AudioBufferSourceNode::set_loop(true)`, `set_loop_start(start as f64)`, and `set_loop_end(end as f64)` before `start()`. The first playback pass covers the intro before Web Audio repeats the region.
- Extract the WebAudio loop setup into a small helper such as `configure_source_looping(source, params_or_region)` rather than adding more policy branching inline to `play_buffer`.
- Active resident voices that started with a loop region must not have loop mode or boundaries changed by later `set_params`. Whole-file loop toggling remains supported only for voices that started without a loop region, consistent with the v1 play-time-only contract.
- Streamed media path (`HTMLMediaElement`) remains whole-file loop only. If `PlayParams` contains a loop region for a streamed wasm sound, playback loops the whole file when looping is enabled and the region is ignored with documented diagnostics/guide wording. Do not implement a `timeupdate` seek-back hack in this slice.
- Off-wasm MP3 decode from plan `0012` can yield resident PCM in future software mixers, but native/mobile/libretro are compile seams for this plan. Their future audible backends must honor resident PCM loop regions by the backend contract above.

In specs, docs, and backlog:

- Update both `PlayParams` definitions in `spec/references/game-engine-guide.md` §Audio Contract and Appendix A audio declarations to include `LoopRegion` and `loop_region` builder docs.
- Add a guide snippet titled or framed as “Intro->loop requires resident audio” showing `let region = LoopRegion::seconds(4.2..38.6)?;` and `PlayParams::default().volume(0.7).loop_region(region)` through `engine::prelude::*`.
- Place the streamed limitation directly below the snippet: wasm path-backed MP3 streams through browser media and ignores loop regions, falling back to whole-file loop; use a short resident WAV/OGG under the resident cap for precise intro->loop on the current wasm runtime.
- Update `spec/backlog.md` item **Audio Runtime and Playback API** during implementation to say plan `0023` narrows loop-region playback while preserving streamed transport controls, asset-embedded tags/cue points, browser automation, and non-wasm audible runtime work. Preserve **Browser Audio Automation Coverage** and **Native, Mobile, and Libretro Runtime Host Implementations** as open unless a later plan implements them.

In examples and fixtures:

- Update one platform-neutral example, preferably `examples/platform-scene`, to demonstrate a short resident intro->loop music fixture without host-specific `cfg` branches.
- Add or reuse a license-clear resident WAV/OGG fixture that stays well below the resident cap and within this demo budget: at most 10 seconds, at most 1 MiB encoded bytes, and at most 2 MiB decoded i16-equivalent PCM. Record duration, encoded size, decoded PCM bytes, provenance/license, and resident-cap headroom near existing example asset notes.
- Keep the example teaching surface honest: use the resident fixture for `loop_region`; do not call `loop_region` on the existing streamed MP3 BGM path because that would mis-teach wasm behavior.
- Update `examples/README.md`, example metadata, and any relevant `examples/assets/README.md` entries. Before editing examples, re-read `examples/README.md`, `examples/STYLE.md`, and `examples/wasm/README.md`.

Source organization and tests:

- `crates/engine-core/src/audio.rs` and `crates/engine-wasm/src/audio.rs` are large but the runtime edits are narrow. Cite `spec/patterns/split-large-source-files.md` and keep production changes localized rather than splitting audio modules in this slice.
- Do not add playback tests to `crates/engine-core/src/audio_decode_tests.rs`; that file is for built-in audio format routing. Create a focused `crates/engine-core/src/audio_tests.rs` with a `//!` orientation comment, or otherwise extract a cohesive audio playback test module, and update the test module list.
- Use a spy/silent backend that captures `backend.play` and `backend.set_params` inputs so tests can assert captured loop-region behavior for queued and active voices.

Out of scope:

- Asset-embedded loop metadata (`smpl`, OGG loop comments), cue points, timeline seeking, pause/resume, fades/crossfades, synchronized rhythm/fighting-game timing guarantees, and browser automation.
- Streamed media loop-region precision on wasm, including `timeupdate` seek hacks.
- Native/mobile/libretro audible playback or software-mixer implementation beyond compile-seam compatibility and future backend contract wording.
- A separate `Music` handle, `load_music`, or platform-specific playback API.

## Verification

- `cargo fmt --all --check`
- `cargo test -p engine-core`
- `cargo test --workspace`
- `cargo check --workspace`
- `cargo check -p engine-native`
- `cargo check -p engine-mobile`
- `cargo check -p engine-libretro`
- `cargo check --workspace --features libretro`
- `cargo check -p engine-core --target wasm32-unknown-unknown`
- `cargo check -p engine-wasm --target wasm32-unknown-unknown`
- `cargo check -p platform-scene --target wasm32-unknown-unknown`
- Constructor/unit tests: `LoopRegion::seconds(4.2..38.6)` succeeds; negative, non-finite, equal, and reversed ranges fail without panicking; accessors report start/end/duration seconds; `LoopRegion` and `PlayParams` remain `Copy` and heap-free.
- Builder tests: `PlayParams::default()` is one-shot; `.looped()` loops whole clip; `.loop_region(region)` stores the region and implies looping; `.one_shot()` clears the region; last-call-wins ordering is covered.
- Queued playback tests: `Audio::play(sound, params_with_region)` captures the region before the sound is ready; `set_params` before readiness cannot clear or replace it; backend `play` receives the original region exactly once when readiness flips.
- Active playback tests: after a loop-region voice starts, `set_params(handle, PlayParams::default().volume(...))` applies volume without disabling or changing loop boundaries; whole-file loop toggles remain effective only for voices started without a region.
- Backend/error tests: invalid regions cannot be constructed; duration-relative out-of-range regions are rejected at wasm resident backend start; queued playback reports the start failure once and finishes rather than retrying every `prepare`; no loop-region correction occurs in repeated `prepare` or callback/fill paths.
- Wasm resident smoke: build the shared wasm example shell, unlock audio, and confirm the resident fixture plays its intro once then loops the chosen region. Record the fixture’s duration, encoded size, decoded PCM bytes, resident-cap headroom, and that it is fetched as an external asset rather than embedded into wasm/native binaries.
- Streamed limitation check: confirm the existing streamed MP3 path does not claim or demonstrate region looping; guide/example text states streamed wasm media is whole-file-loop only for this slice.
- Cross-target verification matrix must label native/mobile/libretro as compile seams, not audible runtime checks. Future software-mixer frame-index conversion and allocation-free fill behavior are contract/inspection items, not implemented runtime proof in this plan.
- Search `spec/references/game-engine-guide.md`, `spec/constitution.md`, `spec/backlog.md`, and examples docs for stale wording that implies all targets already have audible precise loop regions, that streamed MP3 supports regions, or that `PlayParams::default()` loops by default.

## Status

Revised 2026-06-05 after plan, clean-code, portability, performance, developer-ergonomics, external reference, and consistency review. Phase 4 was reopened for the changed public constructor, `set_params` loop-region semantics, and example scope; user accepted the revised choices. Implementation-ready.
