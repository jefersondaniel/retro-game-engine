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

### Image Install and GPU Upload Budgeting

- Status: Open
- Source: [`0016-image-readiness-install-semantics.md`](plans/0016-image-readiness-install-semantics.md)
- Deferred because: Plan `0016` fixes image readiness semantics with a drain-all prototype install path and lazy backend texture upload, but does not add per-frame install/upload budgets or GPU residency tracking.
- Revisit when: Examples or games preload many images in one frame, wasm/mobile frame spikes become visible, render stats need upload byte accounting, or context-reset rebuild pacing needs explicit limits.
- Notes: Consider per-frame image install count/byte budgets, texture-upload count/byte budgets, dynamic vertex/index geometry upload budgets, chunking, ring buffers, fences, map-buffer/orphaning policy, prompt backend resource invalidation after owner-side unload/destroy, stats/trace points, and context-reset rebuild pacing while keeping backend-native handles out of `Assets` and loader outputs. Plan `0027.03` adds shared pure Rust texture residency identity/revision/sampler/grace policy and planned upload counts/bytes, but does not enforce upload budgets, pace reset rebuilds, or add a renderer-to-host invalidation seam for prompt deletion. Plan `0027.04` adds pure dynamic buffer grow/subdata planning and byte diagnostics, but still deliberately uploads the full `BatchFrame` geometry span and defers drawable-only geometry compaction, upload budgets, chunked/ring/fence policies, and map-buffer/orphaning choices. Plan `0027.06` migrates wasm to the shared residency and buffer-action plans while preserving the wasm-local two glyph-atlas-upload prefix cap; broader upload budgets and reset rebuild pacing remain open.

### Wasm WebGL Context Loss/Restore Event Integration

- Status: Open
- Source: [`0027.06-wasm-webgl-foundation-integration.md`](plans/0027.06-wasm-webgl-foundation-integration.md)
- Deferred because: Plan `0027.06` refactors wasm reset/destroy bookkeeping around the existing diagnostic `RequestGraphicsReset` path, but does not install real browser `webglcontextlost` / `webglcontextrestored` listeners.
- Revisit when: Browser context-reset testing, mobile browser reliability work, or context-loss automation requires proving no WebGL calls after real context loss and deterministic restoration through a rebuilt context.
- Notes: Keep browser event objects and WebGL handles inside `engine-wasm`; preserve the shared graphics-reset contract and host-owned context lifecycle seam.

### Generic Store-Backed Asset Handles

- Status: Planned in 0015
- Source: [`0011-centralized-resource-stores.md`](plans/0011-centralized-resource-stores.md)
- Deferred because: Plan `0011` converts the built-in asset/resource handles that existed in code first, while generic `Handle<T>` and `BinaryAsset` still need their own API and loader coverage after plan `0013.01` adds `IndexedImage` and `PaletteVariant` resources.
- Revisit when: Custom loader outputs, binary assets, or generic typed asset handles are implemented or exposed in examples.
- Notes: Follow the store-backed `Copy` handle direction, explicit unload/stale semantics, and hidden store plumbing approved in plan `0011`. Plan `0013.01` consumes the indexed-image and palette-variant portion; plan `0015` consumes the generic `Handle<T>`, `BinaryAsset`, and custom-loader output portion.

### Advanced Asset Path and Processing Infrastructure

- Status: Open
- Source: [`0015-custom-loaders-and-kenney-atlas-example.md`](plans/0015-custom-loaders-and-kenney-atlas-example.md)
- Deferred because: Plan `0015` implements root-relative game paths, parent-relative dependency paths, custom loaders, and a Kenney XML example without adopting Bevy-style asset sources or processing infrastructure.
- Revisit when: A game/helper needs multi-source paths, subasset labels, hot reload, direct async nested value loading, asset processors/meta files, or remote/VFS source routing.
- Notes: Keep path semantics virtual and host-owned; do not expose raw platform filesystem access to loaders.

### Mobile and Libretro Runtime Host Implementations

- Status: Libretro implemented under review in 0036; mobile remains open
- Source: [`0002-bouncing-sprite.md`](plans/0002-bouncing-sprite.md), [`0003-portable-input-wasm.md`](plans/0003-portable-input-wasm.md), [`0021-logical-resolution-letterbox-viewport.md`](plans/0021-logical-resolution-letterbox-viewport.md), [`0024-runtime-logical-viewport.md`](plans/0024-runtime-logical-viewport.md), [`0028-native-desktop-runtime.md`](plans/0028-native-desktop-runtime.md), [`0029-native-desktop-audio-output.md`](plans/0029-native-desktop-audio-output.md), [`0030-native-desktop-controller-input.md`](plans/0030-native-desktop-controller-input.md)
- Deferred because: Early bootstrap plans prioritized wasm-visible proof while keeping sibling host crates as compile seams; native desktop rendering, loading, lifecycle, audio, controller input, diagnostics, and production-verifier coverage are now owned by plans `0028`, `0029`, and `0030`, and plan `0036` implements libretro runtime integration. Mobile remains a compile seam; target/frontend evidence is tracked separately from implementation.
- Revisit when: Mobile runtime behavior or additional libretro frontend/device coverage is prioritized, before treating examples as fully cross-host runnable, or when native desktop production proof must move from diagnostic `not_available` rows to hardware-backed CI/manual-lab proof.
- Notes: Preserve the single `Game` contract and host-owned seams for loading, rendering, audio, input, `GameConfig::projection`, and plan `0024`'s runtime logical viewport bounds/geometry contract. Plan `0012` keeps the streamed `Sound` contract honest at the framework seam, plan `0013.02` keeps retained meshes compile-visible across sibling hosts, plan `0021` keeps projection compile-visible across sibling hosts, plan `0024` keeps runtime logical viewport mutation compile-visible, and plans `0027.02`/`0027.03`/`0027.04` prepare shared GL-family capability/layout/batch planning, pure texture residency policy, and frame-target/state/buffer command planning for future host renderers. Plans `0028`, `0029`, and `0030` consume native desktop visible runtime, audible output, and controller coverage; plan `0036` consumes libretro runtime, RetroPad input, logical geometry and shared execution. Remaining scope is mobile runtime, additional libretro frontend/device coverage, and hardware-backed desktop evidence.

### Full Default Loader Coverage

- Status: Built-in and generic registry implementation present in PR #1 through 0015 and 0034; broader non-TTF formats remain deferred
- Source: [`0002-bouncing-sprite.md`](plans/0002-bouncing-sprite.md), [`0012-mp3-wav-audio-loaders.md`](plans/0012-mp3-wav-audio-loaders.md), [`0015-custom-loaders-and-kenney-atlas-example.md`](plans/0015-custom-loaders-and-kenney-atlas-example.md), [`0034-host-contract-stabilization.md`](plans/0034-host-contract-stabilization.md)
- Deferred because: The initial loader slice did not include broad font/asset formats. Default PNG/JPEG, WAV/OGG/MP3, TTF, binary fallback, custom registration and generic payload dispatch are now implemented; this entry no longer defers those existing surfaces.
- Revisit when: A helper requires another asset/font format or a new platform needs its host-specific decoding/I/O policy.
- Notes: Generic payload handles and installed renderer/audio handles share decoder selection but retain distinct typed ownership/readiness. Binary root/dependency wrappers share one reservation. Default loader registration rejects duplicate extension/output-type pairs. Plan `0017.03` keeps FNT v1 parsing example-owned; consult Broad Bitmap Font Format Coverage before adding a new default parser.

### Advanced 2D Renderer Features

- Status: Open
- Source: [`0002-bouncing-sprite.md`](plans/0002-bouncing-sprite.md), [`0005-sprite-atlas-animation-wasm.md`](plans/0005-sprite-atlas-animation-wasm.md), [`0006-text-hud-ttf-wasm.md`](plans/0006-text-hud-ttf-wasm.md), [`0007-ttf-rendering-quality.md`](plans/0007-ttf-rendering-quality.md), [`0008-renderer-quad-batching.md`](plans/0008-renderer-quad-batching.md), [`0013.02-retained-textured-meshes.md`](plans/0013.02-retained-textured-meshes.md), [`0014-blend-modes-and-clipping.md`](plans/0014-blend-modes-and-clipping.md), [`0020-per-item-color-transform.md`](plans/0020-per-item-color-transform.md)
- Deferred because: Plans `0008` and `0009` consume basic contiguous textured-quad batching plus layer and sprite-local transform foundations, plan `0013.01` consumes indexed-image/palette-variant sprites, plan `0013.02` consumes first-slice retained textured meshes, plan `0014` consumes guide blend modes plus rectangular item/layer clipping, and plan `0020` consumes per-item additive/invert/desaturate color transforms. Other renderer primitives and advanced batching strategies remain intentionally unplanned.
- Revisit when: A demo or helper requires runtime atlas packing, dirty-rect glyph uploads, non-contiguous state reordering, texture arrays, public materials/custom shaders, render targets, advanced sampler policy, untextured geometry, mesh subdivision helpers, or deeper native/mobile/libretro renderer integration.
- Notes: Plan `0017.01` consumes generic bitmap font data, creation, and retained text extraction in `engine-core`; plan `0017.02` consumes generic bitmap font page extraction/upload/reset/batching. Plan `0020` keeps custom materials, custom shaders, full color matrices, and GPU palette lookup deferred. Plan `0027.02` supersedes the older 786,432-byte mixed geometry span with the current 1,048,576-byte per-batch geometry span cap so a 4096-quad run remains one batch at the current 13-float layout; this is not real per-frame upload budgeting. Keep browser/WebGL backend details out of `engine-core`, preserve CPU mirrors for reset safety, and use indexed draw submissions where portable.

### Retained Mesh Extraction Allocation

- Status: Open
- Source: [`0027.01-core-extraction-scratch-seam.md`](plans/0027.01-core-extraction-scratch-seam.md)
- Deferred because: Plan `0027.01` adds reusable outer primitive scratch for host extraction, but retained `RenderMesh` extraction still allocates owned vertex and index vectors per extracted mesh.
- Revisit when: Mesh-heavy examples or host render loops show frame-time or allocation pressure, or when primitive storage is redesigned for reusable mesh extraction buffers.
- Notes: Keep this distinct from `engine-gl` batch scratch work. Outer primitive-vector reuse can be zero-allocation for warmed sprite/text scenes while mesh extraction remains an intentional residual.

### Viewport and Backing-Store Oversampling

- Status: Wasm DPR, framework text/snapping, and native desktop output-scale routing consumed by 0026.02, 0026.03, and 0028; libretro logical-output/frontend-scaling policy consumed by 0036; mobile remains open
- Source: [`0007-ttf-rendering-quality.md`](plans/0007-ttf-rendering-quality.md), [`0021-logical-resolution-letterbox-viewport.md`](plans/0021-logical-resolution-letterbox-viewport.md), [`0024-runtime-logical-viewport.md`](plans/0024-runtime-logical-viewport.md), [`0026-wasm-runtime-polish.md`](plans/0026-wasm-runtime-polish.md)
- Deferred because: Plan `0026.02` consumes the wasm-private DPR backing-store portion while preserving logical game coordinates; plan `0026.03` consumes framework TTF output-scale rerasterization/cache invalidation and physical-pixel snapping through a hidden host extraction context; plan `0028` routes native desktop drawable size through `ProjectionFit` into the renderer output context. Plan `0036` renders libretro at logical resolution and delegates final scaling to the frontend; mobile still needs its own runtime policy.
- Revisit when: A mobile host runner becomes visible enough to need a physical-output scale contract, when advanced font oversampling/subpixel policies are planned, or when the current `1/64` quantized TTF scale/cache budget needs tuning from real examples.
- Notes: Keep game coordinates logical. Wasm DPR remains private host policy with no public output-scale setting. Advanced Godot-like font oversampling, LCD/subpixel phase caching, MSDF text, and shaping remain advanced text work rather than hidden per-text resizing.

### Gameplay and World Helpers

- Status: Open
- Source: [`0009-wasm-runtime-transform-foundations.md`](plans/0009-wasm-runtime-transform-foundations.md)
- Deferred because: The platform-scene example demonstrates game-owned movement and camera-like layer transforms without adding framework gameplay systems.
- Revisit when: Examples or helper crates need reusable physics, collision, tilemap simulation, parallax DSLs, level formats, scene loading, fixed-tick movement, or camera helper policies.
- Notes: Keep helpers layered above the single `Game` source and public renderer API; do not add a framework-owned camera object without a gated plan.

### Advanced Text Rendering

- Status: Open
- Source: [`0006-text-hud-ttf-wasm.md`](plans/0006-text-hud-ttf-wasm.md), [`0007-ttf-rendering-quality.md`](plans/0007-ttf-rendering-quality.md)
- Deferred because: The current TTF path intentionally supports simple one-codepoint-to-one-glyph layout with horizontal kerning, but not a full shaping or typography stack.
- Revisit when: A game or helper needs subpixel phase caching, LCD antialiasing, MSDF text, HarfBuzz/complex shaping, fallback fonts, locale-aware wrapping, rich text, UI widgets, or a committed font fixture with a reliable non-zero kerning pair.
- Notes: Plan `0017.01` consumes generic bitmap font integration for the shared retained `Text` path. Preserve the shared render-quad seam so richer TTF layout can reuse backend-neutral extraction. The Kenney TTF fixtures checked during plan `0007` did not expose a non-zero `fontdue::horizontal_kern` pair, so stronger kerning-effect tests need a future committed fixture.

### Broad Bitmap Font Format Coverage

- Status: Open
- Source: [`0017-bitmap-fonts-mugen-example.md`](plans/0017-bitmap-fonts-mugen-example.md), [`0017.03-bitmap-font-mugen-example.md`](plans/0017.03-bitmap-font-mugen-example.md)
- Deferred because: Plan `0017.03` imports one legacy M.U.G.E.N FNT v1 fixture and implements only the narrow FNT text metadata plus 8-bit RLE PCX shape needed by that fixture, without adopting SFF-backed FNT v2, full PCX compatibility, BMFont/AngelCode formats, or a framework default bitmap-font loader.
- Revisit when: A helper needs SFF-backed fonts, alpha-mask bitmap text, BMFont/AngelCode assets, non-8-bit or multi-plane PCX variants, broader M.U.G.E.N font compatibility, or a public helper crate for font-format loading.
- Notes: Keep parsers helper-owned unless a future gated plan deliberately promotes a format to framework default-loader coverage. Convert supported formats into generic `BitmapFontData` before creating a shared `Font` handle.

### Audio Runtime and Playback API

- Status: Planned in 0004, 0012, and narrowed in 0023, 0025, and 0029
- Source: [`0002-bouncing-sprite.md`](plans/0002-bouncing-sprite.md), [`0004-audio-runtime-wasm.md`](plans/0004-audio-runtime-wasm.md), [`0023-bgm-intro-loop-region.md`](plans/0023-bgm-intro-loop-region.md), [`0025-audio-pause-resume.md`](plans/0025-audio-pause-resume.md), [`0029-native-desktop-audio-output.md`](plans/0029-native-desktop-audio-output.md)
- Deferred because: The asset-backed sprite plan intentionally avoided audio while proving image loading and rendering.
- Revisit when: Productizing mobile audio output or extending libretro audio capabilities, adding streamed URL sources or additional streaming codecs, adding initial-paused playback constructors, seeking or position queries, fades/crossfades, completion state/callbacks, asset-embedded loop tags/cue points, browser automation for streamed/resident edge cases, or custom audio source APIs.
- Notes: Follow the direct-call audio model in the constitution and guide. Plan `0010` improves `PlayParams` builder ergonomics; plan `0012` adds WAV/MP3 loaders and the shared `Sound` resident/streamed contract; plan `0023` adds first-slice playback-side loop regions for resident audio; plan `0025` adds per-`PlaybackHandle` pause/resume with wasm audible support; plan `0029` adds native desktop audible output for PCM, resident WAV/OGG, and memory-bounded streamed MP3 byte sources. Plan `0036` shares that mixer with libretro, including mono/stereo conversion and frontend push pacing; runtime evidence remains separately recorded. Initial-paused constructors (`PlayParams::paused()` / `Audio::play_paused(...)` or equivalent), seek, fades/crossfades, completion tracking, browser automation, mobile audible runtime, streamed URL sources, and broader streaming codecs remain tracked separately.

### Browser Audio Automation Coverage

- Status: Open
- Source: [`0012-mp3-wav-audio-loaders.md`](plans/0012-mp3-wav-audio-loaders.md)
- Deferred because: Plan `0012` adds wasm audio resource caps, pending media install diagnostics, and Blob URL cleanup, but does not add a browser automation harness that exercises those paths in a real browser.
- Revisit when: Wasm examples load multiple audio assets concurrently, browser memory pressure becomes visible, or streamed media failures need cross-browser regression coverage.
- Notes: Exercise concurrent `decodeAudioData` limits, aggregate pending encoded bytes, accepted decoded resident bytes, active media element/blob URL caps, per-frame `poll_installs` work, rejected buffer cleanup, and media codec error reporting under `wasm-bindgen-test` or an equivalent browser test runner.

### Wasm Audio Unlock and Playback Contract Truthing

- Status: Planned in 0026.01 for console-first unlock messaging and pre-unlock suppression truthing; broader audio behavior remains open.
- Source: [`0012-mp3-wav-audio-loaders.md`](plans/0012-mp3-wav-audio-loaders.md), [`0026.01-wasm-runtime-diagnostics-lifecycle.md`](plans/0026.01-wasm-runtime-diagnostics-lifecycle.md)
- Deferred because: Browser audio requires a user gesture before reliable playback; plan `0026.01` documents and diagnoses the current suppress-before-unlock behavior without changing it to queued playback.
- Revisit when: A plan considers queued pre-unlock playback, game-visible unlock callbacks/state, initial-paused constructors, seeking, fades, playback completion callbacks, browser automation, or broader `PlayParams` backend parity such as pan.
- Notes: Keep this as a host/runtime contract issue, not a game UI mandate. Applications decide how to present audio-unlock prompts or playback failures; plan `0026.01` keeps diagnostics console-first and does not add public callbacks or visible engine UI.

### Wasm Host Diagnostics Contract

- Status: Planned in 0026.01 for private console-first runtime diagnostics; visible UI/public callback work remains open.
- Source: [`0002-bouncing-sprite.md`](plans/0002-bouncing-sprite.md), [`0015-custom-loaders-and-kenney-atlas-example.md`](plans/0015-custom-loaders-and-kenney-atlas-example.md), [`0026.01-wasm-runtime-diagnostics-lifecycle.md`](plans/0026.01-wasm-runtime-diagnostics-lifecycle.md)
- Deferred because: Plan `0026.01` standardizes startup, frame, host-effect, lifecycle, asset-load, and audio-unlock console diagnostics without adding a DOM-visible status surface or game-facing diagnostics API.
- Revisit when: Examples need structured browser assertions, browser automation is planned, or a product/runtime plan wants host-facing diagnostic callbacks, visible shell UI, or richer error presentation.
- Notes: Keep engine-owned diagnostics bounded and private to host runners. Games display their own errors through game UI if desired and can emit portable `HostEffect::ReportError` messages; the engine should not prescribe game screens.

### Wasm Loader Main-Thread Decode Budgeting

- Status: Open
- Source: [`0015-custom-loaders-and-kenney-atlas-example.md`](plans/0015-custom-loaders-and-kenney-atlas-example.md)
- Deferred because: Wasm fetches are async, but decode and custom `Loader::load` work currently run synchronously in the browser task that receives fetched bytes; this keeps parsing out of `Game::frame` but can still stall visible frames for large assets.
- Revisit when: Large wasm assets, custom loaders, or guide wording require worker-backed decoding, cooperative yielding, decode budgets, or clearer documentation of the browser-main-thread limitation.
- Notes: Preserve the single `Game` contract and pure-loader model. Any worker plan must keep loader payloads pure Rust data and avoid JS/backend-native handles in `Assets`.

### Text Input and IME

- Status: Open
- Source: [`0003-portable-input-wasm.md`](plans/0003-portable-input-wasm.md)
- Deferred because: The first input slice separated physical controls from text entry and kept `TextInputSnapshot` empty.
- Revisit when: UI widgets, name entry, console input, chat, or editor tooling needs text.
- Notes: Do not conflate text input with keyboard control mappings.

### Gamepad and Libretro Controller Mapping

- Status: Open
- Source: [`0003-portable-input-wasm.md`](plans/0003-portable-input-wasm.md), [`0019-six-button-fighter-input.md`](plans/0019-six-button-fighter-input.md), [`0022-browser-gamepad-input.md`](plans/0022-browser-gamepad-input.md), [`0030-native-desktop-controller-input.md`](plans/0030-native-desktop-controller-input.md)
- Deferred because: Plans `0022` and `0030` cover browser W3C standard gamepads, native desktop gilrs controllers, and the shared host-controller mapping seam, and plan `0036` implements libretro RetroPad polling/descriptors. Mobile adapters, keyboard callbacks, haptics and host-specific controller configuration remain separate work.
- Revisit when: Mobile controller/virtual-control, extended libretro input, haptics, or host-specific controller profiles become a runtime goal.
- Notes: Browser standard gamepads map sparse `Gamepad.index` slots directly to declared `PlayerId` slots through `engine_core::host::controller`; native desktop maps gilrs gamepad ids into stable first-seen native slots without compaction. Unavailable, null, non-standard, disconnected, or out-of-range slots remain default-empty rather than compacting. Future host adapters should translate their physical controls into the same shared frame before game action lookup. Plan `0036` translates RetroPad `B -> South`, `A -> East`, `Y -> West`, `X -> North`, `L -> LeftShoulder`, `R -> RightShoulder`, `Select -> Select`, `Start -> Start`, dpad -> dpad, generates descriptors from the configured player count and leaves unavailable declared players default-empty rather than panicking. Future libretro keyboard-callback support is a separate locked decision from RetroPad/controller mapping and may be semantic/best-effort if the frontend cannot provide physical-position information compatible with `KeyboardKey`.

### Advanced Pointer, Touch, and Cursor Input

- Status: Open
- Source: [`0003-portable-input-wasm.md`](plans/0003-portable-input-wasm.md)
- Deferred because: The first input slice modeled only one primary pointer with inside-only logical coordinates.
- Revisit when: A feature requires multi-touch gestures, pointer capture policy, wheel scrolling, raw mouse lock, custom cursor, or mobile virtual controls.
- Notes: Keep platform-specific event details inside host runners.

### User-Rebindable Input Configuration

- Status: Open
- Source: [`0003-portable-input-wasm.md`](plans/0003-portable-input-wasm.md), [`0019-six-button-fighter-input.md`](plans/0019-six-button-fighter-input.md), [`0022-browser-gamepad-input.md`](plans/0022-browser-gamepad-input.md)
- Deferred because: Plan `0019` covers static game-declared keyboard defaults through `KeyboardBinding`, and plan `0022` host-maps browser standard gamepads without adding game-declarable `GamepadBinding`; runtime rebinding UI, controller profiles, persisted settings, localized labels, and host-specific controller configuration still need their own locked plans.
- Revisit when: A game or editor needs user-configurable controls.
- Notes: Preserve `KeyboardBinding` defaults and optional `ActionBinding` as host-neutral declaration layers. Game-declarable gamepad bindings, persisted controller profiles, localized button labels, and host-specific controller configuration should be designed together once at least two controller runtime adapters exist; persisted formats require locked decisions.

### Fixed-Tick Input Buffering, Replay, and Netplay Semantics

- Status: Open
- Source: [`0003-portable-input-wasm.md`](plans/0003-portable-input-wasm.md)
- Deferred because: The engine constitution leaves fixed-tick determinism and replay/rollback semantics to games/helpers, not the framework core.
- Revisit when: A helper crate targets fighting-game compatibility, deterministic replay, rollback, or libretro netplay.
- Notes: Any framework-level change here may require a constitutional amendment.

### Docs Gallery and Example Metadata Generator

- Status: Initial implementation present in PR #1 through 0031; learning paths and complete game-facing construct reference implemented for PR review under 0035
- Source: [`0002-bouncing-sprite.md`](plans/0002-bouncing-sprite.md)
- Deferred because: Early examples are maintained manually while the wasm shell and example metadata shape are still stabilizing.
- Revisit when: Example count grows enough that manual `examples/README.md` updates become error-prone.
- Notes: Plan [`0031-online-documentation-site.md`](plans/0031-online-documentation-site.md) owns the initial Zola site, Cloudflare Workers deployment, metadata-driven examples/docs generation, runnable wasm gallery artifacts outside source control, and blocking synchronization checks. [`0035-learning-paths-and-construct-reference.md`](plans/0035-learning-paths-and-construct-reference.md) extends this with progressive tutorials and complete game-facing member coverage: authored introductions and examples remain on the same pages as compiler-derived tables and detailed explanations. Use `spec/references/bevy-examples.md` before planning docs/example infrastructure.

### Complete Host-Author API Reference

- Status: Open
- Source: [`0035-learning-paths-and-construct-reference.md`](plans/0035-learning-paths-and-construct-reference.md), decision 3
- Deferred because: The current documentation work prioritizes game authors; host exports are explicitly classified and linked to the existing advanced host guide rather than presented as required game setup.
- Revisit when: Mobile/libretro host implementation or external custom-host authors need exhaustive backend, transport, and extraction member explanations.
- Notes: Preserve the existing guide Appendix B and advanced host integration page. Do not hide mixed-purpose game methods by classifying their whole owning type as host-only.

### Host Conformance and Shared Execution Internals

- Status: Shared GL/audio execution and a deterministic fixture implemented under review in 0036; broader conformance coverage remains open
- Source: [`0033-pre-platform-correctness.md`](plans/0033-pre-platform-correctness.md), PR #1 review `5122553257`
- Deferred because: Plans `0033`–`0034` repaired concrete defects first. Plan `0036` now extracts `engine-glow` and `engine-audio` for native/libretro reuse and adds `examples/host-conformance`; broader frontend/device coverage remains separate.
- Revisit when: Planning mobile runtime or additional frontend integrations, before duplicating shared execution.
- Notes: Plan shared conformance cases for startup failure, shutdown, loop duration/wrapping, asset paths, and partial GPU failures. Reuse `engine-audio` and `engine-glow` while keeping contexts, device I/O and frontend framebuffers host-owned. Browser audio automation remains separately tracked.


### Additional Libretro Frontends and Transports

- Status: Open; baseline std-host runtime implemented under review in 0036
- Source: [`0036-libretro-platform.md`](plans/0036-libretro-platform.md), [`0036.03-libretro-host.md`](plans/0036.03-libretro-host.md)
- Deferred because: The initial host supports std filesystem access and OS threads, desktop GL 2.1 compatibility and GLES2/GLES3. It does not implement frontend VFS transport, std-less/threadless targets, desktop core-profile GL, Vulkan/Direct3D, raw keyboard callbacks or haptics.
- Revisit when: A concrete frontend/device requires one of these capabilities or physical ARM runtime validation becomes available.
- Notes: `.rge` marker contents are ignored and its parent is the asset root; no-content uses the frontend system directory's `retro-game-engine` subdirectory. Preserve virtual paths, owner-thread runtime state and the shared Game contract. Compile checks, desktop GLES harnesses and physical ARM evidence are distinct. Savestates/netplay remain outside the framework contract.
