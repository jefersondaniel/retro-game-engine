---
id: 0026
title: Polish wasm runtime and high-DPI output support
layer: framework
locked_decisions:
  - "Runtime target scope: wasm-visible runtime polish now while native/mobile/libretro remain compile seams"
  - "Diagnostics surface: keep console-first diagnostics from plan 0009 rather than adding shared-shell-visible status or public diagnostics API"
  - "Focus and visibility policy: release held inputs, keep RAF/load pump/audio running, reset hidden-time dt, and do not add automatic gameplay pause"
  - "WebAudio unlock contract: preserve pre-unlock playback suppression with explicit messaging and do not queue old playback requests"
  - "Wasm shell and smoke strategy: minimal shared-shell polish plus manual README smoke checks instead of helper tooling or a gallery"
  - "High-DPI backing-store policy: use private browser devicePixelRatio for wasm physical output, clamped by WebGL limits and pixel budget, with no public output-scale setting"
  - "High-DPI quality scope: include output-scale-driven text rerasterization/cache invalidation and physical-pixel snapping now"
  - "Deferred wasm polish boundaries: keep browser automation, decode workers, advanced input, and example gallery generation out of this slice"
---

# Polish wasm runtime and high-DPI output support

## Context

The roadmap's current goal is a wasm-first MVP before broadening runtime work to native, mobile, and libretro. The repository already has a real browser host runner: `engine::run!` expands to the wasm entry, `engine-wasm` owns the `requestAnimationFrame` loop, WebGL rendering, async browser fetch loading, WebAudio playback, canvas resize/projection, and keyboard/pointer/gamepad input. Recent discovery verified `cargo test --workspace`, `cargo check --target wasm32-unknown-unknown --workspace`, and a `platform-scene` `wasm-bindgen` build all pass.

The remaining gap is now broader than host-runner polish alone. The user wants to finish wasm platform support before another platform, and explicitly pulled high-DPI output quality into this plan, including text rerasterization/cache invalidation and physical-pixel snapping. That makes this a framework-level parent plan with wasm-visible runtime work: `engine-wasm` owns browser lifecycle, diagnostics, audio unlock messaging, asset-load diagnostics, and DPR backing-store behavior; `engine-core` / retained renderer text paths own output-scale-driven text quality and snapping in a host-neutral way. This parent records the approved direction and delegates implementation to child leaf plans; it is not directly implemented as one large diff.

Guide anchors: `spec/references/game-engine-guide.md` §1 `Game` / host runner contract and `HostEffect` semantics, §3.5 viewport handling, §3.10 text rendering, §6 submit-and-forget loading, §Audio Contract / `WebAudioBackend`, and Appendix B host-runner seams. Constitution anchors: §2 one `Game` source and hidden `HostAdapter`, §3 single-threaded game thread and wasm async load pump, §5 loading model, §6 retained renderer and graphics reset safety, §7 host-runner-owned audio backend, and §8 platform independence. Patterns: `spec/patterns/platform-neutral-examples.md`, `spec/patterns/split-large-source-files.md`, `spec/patterns/readable-game-facing-api.md`, and `spec/patterns/batch-compatible-2d-quads.md`. Example/docs references: `examples/STYLE.md`, `examples/wasm/README.md`, and `spec/references/bevy-examples.md` §6.5, §7, and §12.2.

Advisory external research supports the runtime shape. Miniquad commit `5df0c6be6b1b8013c05490312d6ce411d4669e17` keeps the wasm RAF loop and event listeners host-owned (`src/native/wasm.rs:52-99`, `:222-341`; `js/gl.js:437-444`, `:1174-1381`) and treats focus/visibility as host lifecycle state (`js/gl.js:1366-1378`; `src/native/wasm.rs:333-340`). Macroquad commit `44afa9d199b22d1dd58fc3a287977a695b61680e` clears held input on minimized/focus-loss transitions (`src/lib.rs:835-853`). Bevy commit `564eb4fc3383b7b61d871ce1c28318f79459c56c` routes wasm panic/log diagnostics to the browser console (`crates/bevy_app/src/panic_handler.rs:11-15`, `:40-60`; `crates/bevy_log/src/lib.rs:72-80`, `:375-380`) and its wasm asset reader distinguishes JS fetch errors, `403`/`404`, and other HTTP statuses (`crates/bevy_asset/src/io/wasm.rs:57-67`, `:82-112`, `:127-138`). Quad-snd commit `0311e41ba6a27d13491a9a8c93d855dc4969070c` unlocks browser audio from user gesture listeners and removes them after success (`js/audio.js:10-60`). Godot's rendering reference documents per-viewport/per-font oversampling and pixel snapping as output-scale-sensitive text quality precedents (`spec/references/godot-rendering.md` §9.2), but this engine must translate those lessons through retained renderer stores, logical coordinates, and the four-host `Game` contract.

This plan deliberately preserves plan `0009`'s console-first diagnostics choice. It supersedes only the earlier high-DPI deferrals from plans `0021` and `0024` and the **Viewport and Backing-Store Oversampling** backlog entry. It narrows **Wasm Host Diagnostics Contract** and **Wasm Audio Unlock and Playback Contract Truthing** through console-first runtime diagnostics and clearer unlock messaging, while preserving visible host UI/callbacks and browser automation as follow-up territory. It does not add shell-visible diagnostics, a public diagnostics callback/API, queued browser audio, browser automation, decode workers, advanced input, or a generated example gallery.

## Locked Decisions

| # | Decision | Choice | Rationale |
|---|---|---|---|
| 1 | Runtime target scope: wasm-visible runtime polish now while native/mobile/libretro remain compile seams | Wasm-visible now; sibling hosts compile seams | Finishes the current wasm-first MVP goal without silently starting other host runtimes. |
| 2 | Diagnostics surface: keep console-first diagnostics from plan `0009` rather than adding shared-shell-visible status or public diagnostics API | Console-first | Improves consistency and formatting while avoiding built-in game UI policy or a new cross-host public API. |
| 3 | Focus and visibility policy: release held inputs, keep RAF/load pump/audio running, reset hidden-time dt, and do not add automatic gameplay pause | Release and continue | Prevents stuck input and `dt` spikes while leaving pause/menu presentation and audio policy to games and the browser. |
| 4 | WebAudio unlock contract: preserve pre-unlock playback suppression with explicit messaging and do not queue old playback requests | Suppress and message | Matches prior audio decisions, avoids delayed audio bursts, and teaches authors to trigger sounds again after unlock. |
| 5 | Wasm shell and smoke strategy: minimal shared-shell polish plus manual README smoke checks instead of helper tooling or a gallery | Minimal shell docs | Raises wasm smoke reliability without taking on docs/tooling infrastructure. |
| 6 | High-DPI backing-store policy: use private browser `devicePixelRatio` for wasm physical output, clamped by WebGL limits and pixel budget, with no public output-scale setting | Private DPR default | Improves browser output quality while keeping game coordinates logical and avoiding a premature cross-host settings API. |
| 7 | High-DPI quality scope: include output-scale-driven text rerasterization/cache invalidation and physical-pixel snapping now | Include text/snap | Makes high-DPI support visibly useful for text and pixel-art presentation instead of only increasing framebuffer size. |
| 8 | Deferred wasm polish boundaries: keep browser automation, decode workers, advanced input, and example gallery generation out of this slice | Defer remaining advanced work | Keeps this already broad wasm finish plan bounded and preserves separate backlog triggers. |

## Proposed Approach

Implement this as a parent plan with child leaf plans. Keep browser and DOM types inside `engine-wasm` / `examples/wasm`; keep renderer/text output-scale policy platform-neutral in `engine-core`; keep examples platform-neutral with one `Game` implementation per example. Each child inherits the locked decisions above and may add narrower locked decisions for exact API/seam details before implementation.

Runtime diagnostics and shell docs:

- Add a private `crates/engine-wasm/src/diagnostics.rs` helper with a `//!` orientation comment. Split it into a pure/testable event layer and a browser console sink. The pure layer owns `DiagnosticEvent` / `DiagnosticMessage` style values, formatting, truncation, and bounded deduping/throttling without `web_sys` types. The browser sink owns console writes.
- Route `export_start!`, panic hook, startup failures, `GameAdapter::new`, per-frame errors, `requestAnimationFrame` scheduling failures, `HostEffect::ReportError`, failed `SetWindowTitle`, unsupported/failed host effects, asset fetch/decode/load failures, WebAudio unlock request/success/failure, and pre-unlock playback suppression through that helper.
- Keep diagnostics allocation and console work off hot paths. Repeated frame success, idle audio prepare, normal asset readiness, and repeated suppressed playback must not write every frame. Use bounded enum-like diagnostic keys for host/runtime classes, a cap or transition policy for repeated game-supplied `HostEffect::ReportError`, truncated path/URL/error snippets, and no unbounded retention of arbitrary strings.
- Preserve console-first behavior. Do not add a DOM-visible status area, modal overlay, public diagnostics callback, or game-facing diagnostics API in this plan.
- Keep `examples/wasm/index.html` a shared static shell. It may add static instructions and dynamic import with caught init failure that writes to console, but not a visible diagnostics/status UI. Static text should explain the expected `examples/wasm/target/wasm_example.js` output and link readers to README commands.
- Update `examples/wasm/README.md` and `examples/README.md` with troubleshooting notes for blank page or missing `wasm_example.js`, serving from the wrong directory causing asset `404`s, browser audio locked with pre-unlock sounds suppressed, and where startup/frame/asset diagnostics appear.

Focus, visibility, and browser lifecycle:

- Add a small shared browser lifecycle helper such as `browser/lifecycle.rs` or `runtime/lifecycle.rs` so canvas `blur`, window `blur`, `pagehide`, and `document.visibilitychange` are classified in one place. The helper should invoke callbacks for both input release and hidden-time timestamp reset; keep `BrowserInputState::invalidate_held_inputs()` as the input action, but do not let `input.rs` own the whole lifecycle policy.
- Implement the release-only lifecycle policy: RAF scheduling continues, the browser load pump may continue resolving requests, audio is not automatically suspended by the engine, game pause/menu UI remains game-owned, and hidden/unfocused elapsed time is not delivered as one large `dt` spike when focus returns. Reset or clamp `last_timestamp_ms` across hidden/pagehide transitions so the next frame's `dt` is predictable and documented.
- Add guide wording that this plan exposes no game-facing focus/visibility callback or state. Games can implement pause through their own gameplay/input state, not browser lifecycle; a future portable lifecycle signal would require a separate locked public-API plan.
- Preserve one-release-edge behavior for held keyboard, pointer, and gamepad state. Do not add text input/IME, wheel, pointer lock, custom cursor, or multitouch in this slice.

WebAudio unlock and playback diagnostics:

- Preserve plan `0004` / current behavior where pre-unlock playback is suppressed rather than retained for a later burst. Do not queue old playback requests; authors trigger the in-game sound action again after unlock.
- Extract unlock state into `crates/engine-wasm/src/audio/unlock.rs` or a similarly named private submodule with a `//!` orientation comment. Move `WebAudioUnlock`, unlock state, resume attempt/result diagnostics, and suppression throttling there so `audio.rs` stays focused on backend install/resource/playback routing.
- Track an explicit unlock state such as `Locked | ResumePending | Unlocked | FailedCooldown`. Ignore repeated resume requests while pending or already unlocked, log only transitions, and keep pre-unlock playback suppression diagnostics separate and throttled.
- Use actionable generic console wording: `Browser audio is locked. Interact with the canvas/page to unlock audio. Sounds requested before unlock are suppressed and are not queued; trigger the sound again after unlock.` Example-specific README prose can add click/tap/key guidance for each example.

Asset-load diagnostics:

- Improve fetch failure diagnostics with request id, path, loader route / asset kind where available, URL, HTTP status, and stringified JS error context.
- Introduce a small pure diagnostic/context shape, such as `LoadFetchContext` derived from `LoadRequest` plus `FetchFailure { url, status, js_error }`, so formatting can be unit-tested without browser fetch. Emit one diagnostic per request failure stage, with bounded/truncated path, URL, and JS error snippets, and avoid duplicate console writes when the failed completion later settles.
- Preserve submit-and-forget loading and failed-handle semantics. Fetch/decode/load failures should settle through existing completion errors; `Game::frame` must not block and should not receive browser-native handles.

Wasm DPR backing-store output:

- Extend `CanvasOutputState` in `crates/engine-wasm/src/browser.rs` or a focused submodule with private output-scale tracking. It should keep presentation/client size in CSS pixels and physical output size in backing-store pixels.
- Compute effective output scale from `window.devicePixelRatio`, defaulting to `1.0` when unavailable/non-finite, then set backing-store size to `observed CSS presentation size * effective DPR`, clamped by cached WebGL side limits and the existing internal pixel budget.
- Keep CSS presentation size unchanged. `HostEffect::RequestOutputSize` still means presentation/CSS request only and never mutates the renderer logical viewport.
- Read DPR cheaply enough to handle browser zoom or monitor moves without relying only on resize events. Mark backing store dirty when layout size or effective DPR changes. Mutate `canvas.width` / `canvas.height` only when the clamped physical size changes.
- Preserve idle behavior from plans `0021`/`0024`: no unconditional layout reads on every frame, no no-op backing-store writes, no WebGL `getParameter` calls on the resize/DPR hot path, and no texture/cache recreation solely because DPR changed.
- Prefer aspect-preserving clamp logic so pixel-budget clamping does not distort projection. If clamping reduces effective output scale, report one bounded transition diagnostic.
- Update guide §1 / §3.5 and backlog wording that currently says `No DPR oversampling` for wasm.

Output-scale-driven text and physical-pixel snapping:

- Add a host-neutral renderer output-scale path in `engine-core` so hosts can report the current physical-output scale used for rasterization decisions without exposing browser `devicePixelRatio` or DOM concepts to game code. The exact seam is a child-plan locked decision; the parent recommendation is a host-internal, not-prelude path such as a doc-hidden host namespace or private render output context, using a named finite/clamped domain type rather than a raw public `f32`.
- Define output scale from actual projection/content scale, not raw DPR alone. The authoritative pipeline is: observe DPR without layout reads; clamp physical backing-store size by WebGL output limits and pixel budget; compute `ViewportConfig::fit_to_physical_output`; derive text raster scale from actual logical-to-physical content scale; use the full projection fit/axis scale for snapping. Tests must cover DPR > 1, CSS size larger than logical at DPR 1, clamped DPR, letterbox bars, `IntegerScale`, and `Stretch`.
- Keep logical text APIs unchanged. Do not add per-game output-scale settings. Existing `TextOptions`, `TextSnap`, and `TextureFilter` remain the game-facing quality knobs unless child exploration proves a new public API is unavoidable.
- Preserve logical text metrics and layout. `TextInit::font_size_px`, wrapping, alignment, advance, retained positions, and logical destination sizes must not change when DPR/output scale changes. Output scale affects raster bitmap resolution and atlas keys; scaled raster metrics are converted back to logical destination sizes/offsets/advances.
- Quantize output scale before using it in glyph cache keys. The exact bins, epsilon/hysteresis, and max retained scales are child-plan locked decisions. The parent recommendation is bounded current-scale behavior, optionally retaining one previous scale as a visual fallback during transition, with obsolete glyph entries/pages/backend textures pruned.
- Include output scale in TTF glyph rasterization/cache keys only for raster-affecting paths. Bitmap-font pages, indexed/palette resources, images, meshes, and sprite quads should not be duplicated solely because DPR changes.
- When output scale changes, invalidate or lazily rebuild only affected TTF glyph atlas entries/pages with a named transition budget. Preserve retained text item IDs, draw order, layer/item transforms, and asset handles. Text must remain visible during staged rebuild, using previous-scale glyphs as fallback if needed. Graphics reset should still rebuild GPU objects from CPU mirrors using the current output-scale policy.
- Define physical-pixel snapping as a render-extraction/projection concern, not a retained-state mutation. The exact snapping formula is a child-plan locked decision. The parent recommendation is a pure frame-level helper that takes `ProjectionFit`, content origin, and logical-to-physical scale, maps logical vertices to physical content space, snaps, then maps back to logical/vertex data without adding batch keys.
- Clarify `TextSnap` semantics in the child and guide. At minimum: `TextSnap::Never` preserves fractional final positions with no physical snapping; `TextSnap::Always` snaps final glyph quad origins in physical output space; `TextSnap::Auto` must have one documented rule and examples should teach `TextSnap::Never` for intentionally smooth/fractional moving text.
- Keep this work batch-compatible. Output-scale and snapping must not become per-item batch keys beyond existing texture/page/filter/state keys. Adjacent glyphs on the same atlas page and compatible state should still batch.

Source organization:

- Apply `spec/patterns/split-large-source-files.md`. Keep `engine-wasm/src/audio.rs`, `input.rs`, `browser.rs`, and `webgl.rs` cohesive by extracting diagnostics, lifecycle, and audio unlock helpers rather than appending unrelated logic.
- `engine-core/src/renderer.rs` is already large. The text/output-scale child must name concrete extraction modules before implementation, such as `renderer/output_scale.rs` for scale/snapping domain types and pure math, `text/layout.rs` for layout/wrapping/measurement, `text/glyph_cache.rs` for TTF glyph raster keys/pages/scale invalidation, and a cohesive `TextRenderCache` / `TtfGlyphCache` field in `Renderer` instead of adding more parallel fields to `renderer.rs`.
- Keep code paths testable without a browser: pure diagnostic formatting, DPR size calculation, output-scale quantization, text cache key selection, snapping math, and projection/scissor behavior should all have native unit tests.

Backlog and specs:

- Update `spec/backlog.md` item **Viewport and Backing-Store Oversampling** to mark the wasm DPR, TTF output-scale rerasterization, and physical-pixel snapping portions as planned/consumed by `0026`; preserve native/mobile/libretro visible runtime scale policy and any advanced font oversampling still not implemented.
- Update `spec/backlog.md` items **Wasm Host Diagnostics Contract** and **Wasm Audio Unlock and Playback Contract Truthing** to record the console-first/narrowed runtime work, preserving public diagnostics callbacks, visible host UI, browser automation, and any broader audio policy work that remains deferred.
- Update plan `0021`'s wasm output table/out-of-scope notes and plan `0024`'s backlog/out-of-scope notes to say their `No DPR oversampling` / high-DPI deferral was superseded by plan `0026`, rather than leaving approved-plan text that contradicts this parent.
- Preserve **Browser Audio Automation Coverage**, **Wasm Loader Main-Thread Decode Budgeting**, **Docs Gallery and Example Metadata Generator**, **Text Input and IME**, **Advanced Pointer, Touch, and Cursor Input**, and **Native, Mobile, and Libretro Runtime Host Implementations** unless implementation genuinely consumes part of them.
- Update `spec/roadmap.md` so it no longer says high-DPI oversampling should be avoided in the first wasm runtime polish slice.
- Update `spec/references/game-engine-guide.md` §1, §3.5, §3.10, audio, loading, and wasm input sections to match the approved behavior.

Out of scope:

- Native, mobile, or libretro visible runtime implementation beyond compile/API seams and documented future output-scale obligations.
- Public output-scale settings, public diagnostics callbacks, new `Game` lifecycle callbacks, wasm-only game APIs, or any browser/DOM type in `engine-core`.
- Browser automation through Playwright, `wasm-bindgen-test`, screenshot capture, or CI browser runners.
- Worker-backed loader parsing, cooperative decode budgets, range-backed asset reads, IndexedDB caching, hot reload, asset bundles, or multi-source asset routing.
- Text input/IME, wheel scrolling, raw mouse lock, custom cursor, multitouch gestures, mobile virtual controls, gamepad haptics, or controller rebinding/persistence.
- A generated example gallery, metadata parser, README generator, docs site, or per-example wasm shells.
- Changing audio pre-unlock suppression into queued playback; that needs a separate framework audio plan because core audio currently suppresses before retaining playback.

## Child Plans

- `0026.01-wasm-runtime-diagnostics-lifecycle.md` — wasm host-runner console diagnostics, focus/visibility lifecycle, hidden-time `dt` reset, WebAudio unlock messaging, asset-load diagnostics, and README/shell troubleshooting.
- `0026.02-wasm-dpr-backing-store.md` — private browser DPR backing-store sizing, WebGL output limits, projection/pointer consistency, and guide/backlog updates for wasm physical output.
- `0026.03-output-scale-text-snapping.md` — framework output-scale seam, quantized TTF glyph raster/cache policy, physical-pixel snapping, batch compatibility, and text/high-DPI examples or smoke docs.

Children are drafted and gated separately before implementation. Parent decision #7 requires the text/snapping child to happen before wasm support is considered complete.

## Verification

- `cargo fmt --all --check`
- `cargo test -p engine-wasm` with tests for diagnostic formatting/deduping, focus/visibility/pagehide release edges, hidden-time `dt` reset from the same lifecycle event classification, pre-unlock suppression diagnostic throttling, unlock pending-state behavior, fetch failure diagnostic context, DPR physical-size calculation, DPR change without layout change, no-op idle backing-store behavior, clamping/aspect behavior, and no retained input allocation regressions after warmup.
- Native `cargo test -p engine-wasm` tests should use fake diagnostic sinks and pure formatting/context/helpers; actual browser APIs remain manual smoke until browser automation is planned.
- `cargo test -p engine-core` with tests for output-scale quantization, TTF glyph cache keys including quantized output scale, unchanged non-TTF/image/sprite resource identity across output-scale changes, physical-pixel snapping math, `TextSnap::{Auto,Never,Always}` under output scale, projection/pointer/scissor where presentation size differs from physical size, and graphics-reset behavior with current output scale.
- `cargo test -p engine-gl` with tests proving snapped positions remain vertex data, output scale is not part of `BatchKey`, adjacent glyph quads on the same atlas page/filter still merge, and batch counts/draw order do not change solely because snapping/output scale is active.
- `cargo test --workspace`
- `cargo check --workspace`
- `cargo check --workspace --features libretro`
- `cargo check -p engine-native`
- `cargo check -p engine-mobile`
- `cargo check -p engine-libretro`
- `cargo check --target wasm32-unknown-unknown -p engine`
- `cargo check --target wasm32-unknown-unknown -p engine-core`
- `cargo check --target wasm32-unknown-unknown -p engine-wasm`
- `cargo check --target wasm32-unknown-unknown --workspace`
- If Android or iOS Rust targets are installed locally, run representative target-specific mobile compile checks such as `cargo check --target aarch64-linux-android -p engine -p engine-core -p engine-mobile`; otherwise record that explicit mobile target checks were not available.
- Build canonical wasm smoke artifacts:

  ```bash
  cargo build --target wasm32-unknown-unknown -p platform-scene
  wasm-bindgen --target web --out-dir examples/wasm/target --out-name wasm_example target/wasm32-unknown-unknown/debug/platform_scene.wasm
  python3 -m http.server 3000 --bind 0.0.0.0 --directory .
  ```

- Also build `logical-viewport`, `text-hud`, and `clear-color` through the same `wasm-bindgen` shell pipeline, or document why a narrower set is sufficient after implementation.
- Manual browser smoke at `http://localhost:3000/examples/wasm/`: shell loads cleanly; missing generated JS produces console guidance; click/focus enables keyboard/pointer; holding input then blurring or hiding the page emits one release edge and no stuck controls; the first frame after hidden/pagehide does not receive a large hidden-time `dt`; standard gamepad disconnect/blur emits one release edge; audio before unlock is suppressed and does not burst later; a fresh post-unlock playback works; unlock diagnostics are actionable and deduped; blocked/missing asset fetch reports path/stage/status without panicking; `HostEffect::ReportError` appears in console; resize/logical-viewport behavior remains correct; generated `examples/wasm/target/` remains ignored.
- Manual high-DPI smoke on a DPR > 1 display or browser zoom: CSS canvas size stays unchanged; `canvas.width` / `canvas.height` approximate CSS size times effective DPR after clamping; logical pointer coordinates remain correct; bars remain outside logical space; no drawing leaks into bars; `logical-viewport` toggle still updates render/scissor/pointer behavior; `text-hud` text is visibly sharper than 1x backing-store output; explicit `TextSnap::Never` still permits unsnapped positioning where demonstrated or tested.
- Private counters, diagnostics, or render stats confirm repeated status/diagnostic/no-op frames do not cause layout reads, canvas size writes, backing-store mutations, WebGL limit queries, texture uploads unrelated to changed glyph output scale, render-order rebuilds, or per-item scissor churn. DPR changes should cause only the necessary backing-store mutation and affected TTF glyph/cache updates.
- Text/output-scale verification must use named numeric budgets in the child plan: maximum glyph rasterizations per frame during scale transition, maximum glyph atlas upload pages/bytes per frame, maximum retained glyph scales/pages/CPU bytes, and bounded console writes/allocation under diagnostic floods. Simulate DPR sequences around quantization boundaries and assert old scales are pruned or bounded.
- Representative game compile checks should include `text-hud`, `logical-viewport`, and `platform-scene` under native/default, wasm, and `--features libretro` where applicable. If Android/iOS targets are installed, also check `engine`, `engine-core`, `engine-mobile`, `text-hud`, and `logical-viewport` for a representative mobile target; otherwise record them as unavailable.
- Spec sync checks: `spec/references/game-engine-guide.md`, `spec/roadmap.md`, `spec/backlog.md`, `examples/README.md`, and `examples/wasm/README.md` match the approved decisions and preserve deferred work boundaries.

## Gate Notes

Drafted 2026-06-05 after wasm support discovery, repository exploration, external engine reference research, and initial scope shaping. Revised after plan, clean-code, portability, performance, and developer-ergonomics review to remove public diagnostics API and queue-until-unlock scope. Re-scoped during Phase 4 after the user chose to include high-DPI backing-store oversampling plus output-scale text rerasterization/cache invalidation and physical-pixel snapping. Final review converted it into a parent plan with child leaves before implementation.
