---
id: 0025
title: Per-handle audio pause and resume
layer: framework
locked_decisions:
  - "Public pause API shape: per-PlaybackHandle Audio::pause(handle) -> anyhow::Result<()> and Audio::resume(handle) -> anyhow::Result<()>"
  - "Playback-handle state semantics: queued pause gates backend start; absent and framework-terminal handles are no-op; natural completion tracking remains out of scope"
  - "Backend seam and runtime support: required AudioBackend pause/resume hooks, start-gate checks, and async resume event polling; wasm audible implementation for resident and streamed playbacks; native/mobile/libretro compile seams"
  - "Resident resume position policy: preserve approximate logical playback offset, including whole-clip loops and loop regions"
  - "Streamed resume promise policy: HtmlAudioElement resume enters ResumePending and resolves through backend playback events"
  - "Teaching surface: guide/tests plus a platform-scene pause/resume smoke control"
---

# Per-handle audio pause and resume

## Context

The engine currently exposes direct-call audio playback through `Audio::play(sound, params)?`, `Audio::stop(handle)`, `Audio::set_params(handle, params)?`, groups, whole-file looping, streamed wasm MP3 playback, and resident loop regions. It does not expose a way to pause a `PlaybackHandle` and later resume from the same position. Games can only mute a voice with volume or stop and replay from the beginning, which is not enough for pausing BGM during menus or temporarily pausing an in-progress sound effect.

This plan adds the smallest useful transport control: per-`PlaybackHandle` pause/resume. It is a framework-layer public API change because the same game code must compile on native, mobile, wasm, and libretro. Runtime behavior remains wasm-first: `WebAudioBackend` gets audible resident and streamed pause/resume, while native/mobile/libretro remain compile seams with a future software-mixer contract. Scope selected in Phase 0: per-handle pause/resume, wasm audible only.

Guide anchors: `spec/references/game-engine-guide.md` §Audio Contract / `PlaybackHandle`, §Play-on-loading semantics, §Resident vs streamed audio, and Appendix A audio API declarations. Constitution anchors: §3 single-threaded game thread, §5 submit-and-forget loading, §7 direct-call audio/backend seam, and §8 platform independence. Backlog anchor: `spec/backlog.md` item **Audio Runtime and Playback API**. Related plans: `0004-audio-runtime-wasm` for pre-unlock suppression, `0012-mp3-wav-audio-loaders` for resident vs streamed `Sound`, and `0023-bgm-intro-loop-region` for play-time loop-region capture. Patterns: `spec/patterns/readable-game-facing-api.md`, `spec/patterns/platform-neutral-examples.md`, and `spec/patterns/split-large-source-files.md`.

Advisory reference research supports the shape. MDN documents `HTMLMediaElement.pause()` as preserving `currentTime`, while `HTMLMediaElement.play()` returns a Promise that may reject under browser policy; streamed wasm pause/resume can use those primitives. MDN also documents `AudioBufferSourceNode` as a one-shot source: once `start()` has been called, the node cannot be started again, so resident WebAudio pause/resume must record elapsed offset, stop the current node, and create a new source on resume rather than using `AudioContext.suspend()`, which pauses the entire context. Bevy commit `564eb4fc3383b7b61d871ce1c28318f79459c56c` separates initial playback settings from runtime sink control (`crates/bevy_audio/src/sinks.rs:40-99` exposes `pause` / `play` / `toggle_playback`; `crates/bevy_audio/src/audio_output.rs:256-267` applies initially paused settings). Godot commit `c96e11965f1568343c65d783833250a6a9411cb2` exposes stream playback `start`, `stop`, `is_playing`, `get_playback_position`, and `seek` (`servers/audio/audio_stream.cpp:36-60`, `:123-143`) and WAV playback tracks cursor/offset (`scene/resources/audio_stream_wav.cpp:40-79`). `quad-snd` commit `0311e41ba6a27d13491a9a8c93d855dc4969070c` is a downscope reference: it tracks sample cursors in mixer state but exposes play/stop/volume only (`src/mixer.rs:8-26`, `:152-240`; `src/web_snd.rs:3-13`, `:36-77`).

## Locked Decisions

| # | Decision | Choice | Rationale |
|---|---|---|---|
| 1 | Public pause API shape: per-`PlaybackHandle` `Audio::pause(handle) -> anyhow::Result<()>` and `Audio::resume(handle) -> anyhow::Result<()>` | `Audio::pause(handle) -> anyhow::Result<()>` and `Audio::resume(handle) -> anyhow::Result<()>` | Direct verbs are readable at game call sites and the `Result` leaves room for backend transport failures without overloading `stop` semantics. |
| 2 | Playback-handle state semantics: queued pause gates backend start; absent and framework-terminal handles are no-op; natural completion tracking remains out of scope | Queued pause gates start; absent/stopped/failed/suppressed handles no-op; no natural-completion tracking | Works with submit-and-forget loading while preserving current idempotent playback-handle behavior and avoiding a larger completion-state feature. |
| 3 | Backend seam and runtime support: required `AudioBackend` pause/resume hooks, start-gate checks, and async resume event polling; wasm audible implementation for resident and streamed playbacks; native/mobile/libretro compile seams | Required hooks + start gate + playback events; wasm audible; sibling hosts compile seams | Keeps the public API portable and honest while giving wasm enough backend state to handle browser unlock and async media resume correctly. |
| 4 | Resident resume position policy: preserve approximate logical playback offset, including whole-clip loops and loop regions | Preserve resident offsets across one-shot, whole-loop, loop-region, and pitch-rate segments | Matches normal pause expectations and keeps plan `0023` loop-region behavior coherent for resident WebAudio buffers. |
| 5 | Streamed resume promise policy: `HtmlAudioElement` resume enters `ResumePending` and resolves through backend playback events | `ResumePending` with backend events for fulfillment/rejection | Browser media resume is asynchronous; pending events keep core state resumable and avoid pretending `resume()?` guarantees immediate audible output. |
| 6 | Teaching surface: guide/tests plus a `platform-scene` pause/resume smoke control | Guide/tests plus `platform-scene` pause/resume smoke | Gives authors docs and gives us a browser-visible way to verify streamed/resident pause behavior without adding a separate example crate. |

Gate 2026-06-05: user accepted the recommended per-handle `Result` API, queued/no-op semantics, required backend hooks/events, resident offset preservation, streamed `ResumePending`, and `platform-scene` teaching surface.

## Proposed Approach

Implement this as one framework leaf plan. Preserve the direct-call audio model, one `Sound` handle for resident and streamed audio, submit-and-forget loading, backend-private native handles, and wasm-first runtime posture. Do not add seeking, fade helpers, crossfades, group pause/resume, global audio pause, `Music`, `load_music`, completion callbacks, or fixed-tick synchronization in this slice.

In `engine-core` public API:

- Add `pub fn pause(&mut self, handle: PlaybackHandle) -> anyhow::Result<()>` and `pub fn resume(&mut self, handle: PlaybackHandle) -> anyhow::Result<()>` on `Audio`.
- Keep `PlayParams` transport-neutral. Do not add `paused: bool` or `PlayParams::paused()` in this slice unless Phase 4 changes the API decision; pause/resume is runtime state on a `PlaybackHandle`, not a playback parameter.
- Add rustdoc and guide wording that `pause` preserves the playback position, `resume` continues from that position, `stop` remains destructive, and calling `play` again creates a new voice from the beginning.
- Use no-op `Ok(())` semantics for handles that are not present in `Audio::playback_instances` if Decision 2 is approved. This matches current `stop` behavior and current `set_params` code behavior for absent `PlaybackHandle`s; update stale guide wording that says unknown `set_params` returns `StaleHandle` so playback-handle idempotence is consistent.
- Document `pause` and `resume` as idempotent transport requests. `Ok(())` means the request was accepted or was an approved no-op, not a cross-browser guarantee that audible output is already playing; streamed wasm resume completion can be asynchronous.

In `engine-core` playback state:

- Replace the current private lifecycle flags with a small private `PlaybackState` enum rather than adding another independent boolean. The enum should make invalid combinations unrepresentable, for example `Queued { paused: bool }`, `Active { backend_playback: BackendPlaybackId, paused: bool }`, and `Finished` or equivalent.
- Avoid the current per-prepare allocation and all-playback scan as pause/resume introduces intentionally long-lived active and paused voices. Add private queued/start-candidate indexes with named helpers rather than ad hoc scans, for example `queued_by_sound: HashMap<u64, Vec<PlaybackHandle>>`, `start_candidates: Vec<PlaybackHandle>`, and a duplicate-prevention set for candidates. Helpers such as `queue_waiting_playback`, `mark_sound_ready_candidates`, and `try_start_candidate` should make transitions auditable.
- `Audio::prepare` work must be proportional to backend install completions plus queued/start-candidate handles, not total active/paused voices. Each `PlaybackHandle` may appear at most once in the start-candidate worklist; repeated queued `resume`, readiness transitions, stop/unload/stop_group/destroy_group, and terminal failures must not accumulate duplicate or stale backend start attempts. Stopped/terminal/unloaded handles can be removed eagerly or skipped and compacted in bounded in-place passes.
- Add a backend start-gate check so `Audio::play` can honor host playback policy even when a sound is not ready yet. On wasm before browser unlock, the gate suppresses the playback at submit time; a `play(loading) -> pause -> unlock -> resume` sequence must not make the originally pre-unlock handle audible. Authors still issue a fresh `play` after unlock through normal game code.
- `Audio::pause(handle)` on a queued voice marks it paused. A paused queued voice must not call `AudioBackend::play` when readiness flips in `Audio::prepare`.
- `Audio::resume(handle)` on a queued voice clears `paused`; if the sound is already ready, it calls the existing start path exactly once, otherwise it remains queued until readiness flips.
- `Audio::pause(handle)` on an active voice calls `AudioBackend::pause(backend_playback)?` once and marks the instance paused only if the backend call succeeds. Failed backend pause leaves the core lifecycle unchanged.
- `Audio::resume(handle)` on an active paused voice calls `AudioBackend::resume(backend_playback, &playback.params)?` or an equivalent backend hook, then transitions according to the returned backend resume result. Pass current effective params so a `set_params` call made while paused is honored on resume.
- `Audio::set_params(handle, params)` while paused updates stored effective params and should still call backend `set_params` when the backend playback exists, so volume/looping state is ready before resume. Preserve plan `0023`: loop regions remain captured at play time and cannot be added, replaced, or cleared by `set_params`.
- `Audio::stop(handle)`, `Audio::stop_group(group)`, `Audio::destroy_group(group)`, and `Audio::unload_sound(sound)` stop paused voices the same way they stop active voices.
- Preserve pre-unlock suppression from plan `0004`: if the backend start gate suppresses a submitted playback or `AudioBackend::play` returns `BackendPlay::Suppressed`, the playback reaches a framework-terminal state and is removed. `resume` must not resurrect a suppressed pre-unlock handle; authors still trigger playback after browser unlock through normal game code.
- Do not promise general natural playback-completion detection in this slice. A one-shot sound that naturally ends may remain represented until stop/unload/backend cleanup if no completion mechanism exists. Pause/resume no-op semantics apply to absent handles and framework-terminal handles (`stop`, failed sound, suppressed playback, backend start failure), not to undetected natural endings. Completion tracking remains a follow-up transport feature.
- If a backend can determine during `resume` that a resident one-shot offset is terminal, the backend must report that synchronously through the resume result so core can transition the playback to a terminal/removed state instead of retaining an active handle with no live source.

In the backend seam:

- Extend the backend seam with these exact framework-side shapes unless review during implementation finds a compile blocker that requires returning to Phase 4:

  ```rust
  pub enum BackendStartGate {
      Open,
      Suppress,
  }

  pub enum BackendResume {
      Resumed,
      Pending,
      Finished,
  }

  pub enum BackendPlaybackEvent {
      ResumeCompleted,
      ResumeFailed(String),
      Finished,
  }

  pub trait AudioBackend: 'static {
      fn playback_start_gate(&self) -> BackendStartGate;
      fn pause(&mut self, playback: BackendPlaybackId) -> Result<()>;
      fn resume(
          &mut self,
          playback: BackendPlaybackId,
          params: &PlayParams,
      ) -> Result<BackendResume>;
      fn poll_playback_events(&mut self) -> Vec<(BackendPlaybackId, BackendPlaybackEvent)>;
  }
  ```

- `BackendStartGate::Suppress` is for host policy such as wasm audio unlock and applies at `Audio::play` submission time before a queued voice can be retained for later start. `BackendPlay::Suppressed` remains the backend-start result for cases discovered only when `play` reaches the backend.
- `BackendResume::Resumed` transitions core to active/unpaused immediately. `BackendResume::Pending` transitions core to a private resume-pending state until a playback event resolves it. `BackendResume::Finished` transitions core to terminal/removed for cases such as one-shot resident resume at or beyond the sound duration.
- `BackendPlaybackEvent::ResumeCompleted` resolves pending resume to active/unpaused. `ResumeFailed(error)` logs or reports one diagnostic and transitions back to paused/resumable. `Finished` is available for terminal outcomes discovered by backend transport state in this slice, but does not imply broad natural completion tracking.
- `Audio::prepare` drains playback events before or alongside start candidates and updates private playback state through a reverse `BackendPlaybackId -> PlaybackHandle` map. Event handling must be proportional to the number of backend playback events, not `events * total_playbacks`; stale events for stopped/unloaded/replaced playback ids or stale backend generations are ignored.
- Implement explicit no-op pause/resume methods in the current silent/compile-seam backends and test spies. Do not rely on default no-op trait methods for audible backends; every backend that claims audible runtime support must implement real pause/resume behavior.
- Specify future software-mixer behavior: pause is a per-voice state bit plus preserved sample cursor. `fill` must skip paused voices without advancing their cursor and without allocation, decoding, seeking, locks, metadata lookup, or other unbounded work. Resume flips the bit and continues from the saved cursor.

In `engine-wasm` streamed playback:

- For `WebAudioPlayback::Media`, implement pause by calling `HtmlAudioElement::pause()` without resetting `currentTime`.
- Implement resume by calling `HtmlAudioElement::play()` on the same element. Because `play()` returns a Promise, the recommended policy is non-blocking `ResumePending`: `Audio::resume` returns after requesting playback, core/backend state records pending resume, repeated `resume` while pending deduplicates, Promise fulfillment reports `BackendPlaybackEvent::ResumeCompleted`, and Promise rejection reports `BackendPlaybackEvent::ResumeFailed` so core returns the handle to paused/resumable state.
- `pause` or `stop` while a streamed resume Promise is pending must supersede the pending resume. Promise handlers must not retain the whole backend/playback map; they should use a small completion queue keyed by backend playback id/generation or equivalent. If a Promise settles after stop/unload/replacement, ignore it as stale and clear any pending flag/closure state so later resumes can retry without leaks or misleading diagnostics.
- Do not reset `currentTime`; stop continues to pause and set `currentTime = 0.0`.
- Preserve existing streamed limitations: loop regions are ignored for streamed media; whole-file looping, volume, stop, unload, and now pause/resume are the supported first-slice transport controls.

In `engine-wasm` resident playback:

- Do not use `AudioContext::suspend()` for per-handle pause because it pauses every sound in the context.
- Extract active playback transport state into a private wasm submodule such as `crates/engine-wasm/src/audio/playback.rs` with a `//!` orientation comment. Keep `audio.rs` as the backend facade for install/poll/drop resource ownership and `AudioBackend` dispatch. Move `WebAudioPlayback`, resident buffer playback control, and media pause/resume methods into the submodule.
- Put pure resume-position math in a small helper module with no `web_sys` imports, such as `crates/engine-wasm/src/audio/transport_math.rs` or `crates/engine-wasm/src/audio/playback/offset.rs`, with its own `//!` orientation comment. Browser-node recreation calls these pure helpers rather than mixing math into JS-handle code.
- Refactor resident buffer playback state so it stores enough backend-private data to recreate a one-shot source on resume: the `AudioBuffer`, current `AudioBufferSourceNode` if playing, one retained `GainNode`/output path, effective `PlayParams`, loop-region state, source start context time, current playback-rate segment, accumulated logical offset seconds, and pending/paused state.
- Pause computes logical elapsed audio time from `AudioContext::current_time() - started_at`, multiplied by the playback rate for the current segment, folds that into the accumulated offset, stops the current source, and stores no active source while paused.
- Active `set_params` pitch changes must first fold elapsed time using the old playback rate into the accumulated offset, reset `started_at`, then apply the new clamped playback rate. `set_params` while paused updates stored params without advancing offset. Future software mixers should mirror this rule by advancing sample cursors with the rate in effect for each mixed segment, not by applying the latest rate retroactively.
- Resume creates exactly one replacement `AudioBufferSourceNode`, connects it to the retained gain path where possible, reapplies volume, pitch, whole-file loop or loop-region configuration, starts at the preserved offset, and records a new start context time. Pause stops and drops/disconnects the current source; paused playback retains the buffer and one gain/output path only. Stop/unload releases paused resident playback state and backend-private handles.
- For one-shot resident sounds, if the preserved offset is at or beyond the buffer duration, resume should finish/no-op rather than restarting from the beginning.
- For whole-file loops, normalize offset modulo duration before resume.
- For loop regions, preserve the intro before the first wrap when pausing before the loop end, and normalize offsets at or past loop end into `loop_start..loop_end` before resume. This keeps plan `0023` loop-region semantics coherent without adding asset-embedded metadata or seeking APIs.
- Keep all offset math at explicit pause/resume/set-params transport calls. No pause/resume allocation or offset correction belongs in `Audio::fill`, WebAudio callbacks, or repeated `Audio::prepare` ticks.

In specs, docs, and backlog:

- Update `spec/references/game-engine-guide.md` §Audio Contract and Appendix A audio declarations with `pause` / `resume`, paused queued playback behavior, resident vs streamed wasm support, and future software-mixer contract wording.
- Fix any stale guide wording that claims unknown `PlaybackHandle` `set_params` returns `StaleHandle` if the approved semantics use idempotent no-op for absent playback handles.
- Update `spec/backlog.md` item **Audio Runtime and Playback API** to say this plan narrows pause/resume while preserving initial-paused playback constructors (`PlayParams::paused()` / `Audio::play_paused(...)` or equivalent), seek, fades/crossfades, completion state, browser automation, and native/mobile/libretro audible runtime work as open follow-up scope.
- Preserve **Browser Audio Automation Coverage** and **Native, Mobile, and Libretro Runtime Host Implementations** as open unless a later plan implements them.

In examples and teaching surface:

- Prefer guide snippets and focused tests first. Add an author-facing guide/rustdoc snippet titled or framed as “Pause and resume a playback handle” that stores `Option<PlaybackHandle>` plus a game-owned `bgm_paused: bool`, then contrasts `pause(handle)`, `resume(handle)`, `stop(handle)`, and a fresh `play(sound, params)` call.
- Document that `pause` is a runtime transport control, not a reliable initial-paused preload constructor: `play(); pause();` can gate a still-loading queued voice, but if the sound is already ready it may start briefly before the pause call. If initial-paused playback becomes important, defer a separate `PlayParams::paused()` or `Audio::play_paused(...)` decision to backlog/follow-up.
- If Phase 4 approves the recommended teaching-surface decision, add a platform-neutral `platform-scene` smoke control that pauses/resumes the streamed MP3 or resident loop through public `engine::prelude::*` only. Avoid host-specific `cfg` branches. Store playback handles explicitly and keep the busy `frame` method readable by extracting small private audio helpers or otherwise avoiding another inline phase.
- If the example is updated, read `examples/README.md`, `examples/STYLE.md`, and `examples/wasm/README.md` again before editing, update metadata/README text, and rebuild the wasm bundle during implementation rather than asking the user to rebuild it.

Source organization and tests:

- `crates/engine-core/src/audio.rs` and `crates/engine-wasm/src/audio.rs` are near the large-file threshold. Apply `spec/patterns/split-large-source-files.md`. Keep core edits narrow with a private lifecycle enum and candidate-index helpers. If `audio.rs` crosses roughly 800-850 lines or the lifecycle/worklist code becomes hard to scan, extract private core playback lifecycle into `crates/engine-core/src/audio/playback.rs` with a `//!` orientation comment, moving `PlaybackInstance`, `PlaybackState`, candidate helpers, and `effective_play_params` there. Split wasm active playback transport into a cohesive private submodule as described above rather than appending source recreation and promise handling to the existing install/decode-heavy file.
- Extend `crates/engine-core/src/audio_tests.rs`; do not put playback tests in `audio_decode_tests.rs`.
- Extend the core spy backend with recorded `pause`, `resume`, and `stop` playback IDs, plus failure toggles for pause/resume. Assert that failed backend pause/resume calls do not mutate core lifecycle state and that repeated pause/resume is idempotent.
- Add wasm helper/unit tests for pure offset normalization math for one-shot, whole-loop, and loop-region resident playbacks, plus pitch-change accumulation. Shape the helper so it is testable without `web_sys`, for example `normalize_resume_offset(offset, duration, loop_region, looping) -> ResumeOffset` plus a small elapsed-accumulation helper.

Out of scope:

- Seeking, position queries, initial-paused playback constructors, completion callbacks, fade-in/fade-out, crossfade, global pause, group pause/resume, pitch/pan guarantees for streamed media beyond current behavior, synchronized music/gameplay timing guarantees, and save-state/replay integration.
- Browser automation for media promise failures and real `currentTime` assertions.
- Native/mobile/libretro audible software-mixer runtime implementation beyond compile seam compatibility and future backend contract wording.
- Asset-embedded loop metadata, cue points, or gapless MP3 metadata.

## Child Plans

None. This is a leaf plan.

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
- `cargo check -p platform-scene --target wasm32-unknown-unknown`, then rebuild `examples/wasm/target` with `cargo build --target wasm32-unknown-unknown -p platform-scene` and `wasm-bindgen --target web --out-dir examples/wasm/target --out-name wasm_example target/wasm32-unknown-unknown/debug/platform_scene.wasm` if the example update is approved.
- Core API tests: `pause` / `resume` are no-op for absent or terminal handles if approved; active pause calls backend pause once; active resume calls backend resume once; repeated pause/resume calls are idempotent and do not duplicate backend calls.
- Queued playback tests: pause before readiness prevents backend `play`; resume after readiness starts exactly once; resume before readiness leaves the voice queued and unpaused; repeated queued resume does not enqueue duplicate start candidates; multiple handles waiting on one sound all start once when eligible; `set_params` while queued+paused applies latest params at backend start.
- Prepare work tests: many active and paused-active voices plus a small number of queued voices do not cause backend start attempts for active voices, do not allocate a fresh all-handle list per prepare where measurable, and compact stale stopped/unloaded candidates without duplicate retries.
- Playback-event work tests: many active/paused voices plus a small number of backend playback events resolve through the reverse backend-id map without scanning unrelated playbacks; stale backend ids/generations are ignored.
- Stop/unload/group tests: stopped paused voices do not resume; `stop_group` and `destroy_group` stop paused voices; unloading a sound stops queued/paused/active playbacks for that sound.
- Loop-region tests: captured loop region survives pause/resume and cannot be changed by `set_params`; pure wasm offset-normalization helper tests cover before-loop, inside-loop, after-loop, whole-file loop, and one-shot end cases.
- Wasm resident smoke: build the shared wasm shell, unlock audio, start a resident sound, pause/resume, and confirm it continues near the paused position rather than restarting; repeat for the resident loop-region fixture before and during the loop.
- Wasm streamed smoke: start the Adventure MP3 streamed media, pause/resume, and confirm it continues near the paused position rather than restarting; stop still resets to the beginning. Inspect that repeated resume while pending does not create duplicate promises/logs, and stale promise completions after stop/unload are ignored.
- Pre-unlock check: attempted playback before unlock remains suppressed and does not burst after unlock; pause/resume must not revive suppressed handles.
- Queued pre-unlock check: `play(loading_sound)` before unlock, then `pause`, unlock, readiness completion, and `resume` must not start the old handle; a fresh post-unlock `play` is required.
- Cross-target verification matrix must label native/mobile/libretro as compile seams, not audible pause/resume runtime checks.
- Search `spec/references/game-engine-guide.md`, `spec/constitution.md`, `spec/backlog.md`, examples docs, and plans for stale wording that says pause/resume is out of scope, that streamed media only supports loop/volume/stop, that unknown `PlaybackHandle` `set_params` returns `StaleHandle` if the approved plan standardizes no-op semantics, or that teaches `play(); pause();` as a reliable initial-paused preload pattern.

## Status

Drafted 2026-06-05 after Phase 0 scope shaping, repository exploration, external reference research, and required plan reviews. Phase 4 gating completed the same day; implementation-ready.
