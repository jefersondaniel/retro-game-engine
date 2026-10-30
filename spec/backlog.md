# Backlog

This file lists meaningful work that was deliberately deferred. It is not a task
tracker for every nice-to-have idea; it keeps postponed scope discoverable so it
is not rediscovered from scratch. [`roadmap.md`](roadmap.md) decides which of
these come next.

## How To Use

- Add an entry when a change deliberately defers work that later changes are
  likely to rediscover. Update it when a change narrows it.
- Keep entries short. Link the source: an ADR, a PR, or an archived plan in
  `archive/plans/`. Plan ids such as `0027.06` refer to the archive.
- When an entry is finished, move it to **Closed** as one line citing the PR or
  commit.
- `Open (v1)` marks work planned before the first public launch.
- This file does not override `principles.md` or the ADRs. If an entry
  conflicts with them, fix the entry.

## Entry Schema

```markdown
### Short Deferred Item

- Status: Open | Open (v1) | In progress (PR #N)
- Source: ADR NNNN, PR #N, or an archived plan
- Deferred because: One sentence explaining why it was deferred.
- Revisit when: Concrete trigger that should bring it back into scope.
- Notes: Optional constraints or likely reference anchors.
```

## Rendering and GPU

### Geometry Upload Budgeting and Prompt Texture Deletion

- Status: Open
- Source: [ADR 0020](adr/0020-per-frame-texture-upload-budget.md), plans [`0027.04`](archive/plans/0027.04-gl-frame-target-state-commands.md), [`0016`](archive/plans/0016-image-readiness-install-semantics.md)
- Deferred because: ADR 0020 paces texture uploads (including reset rebuilds) with a per-frame budget, but every frame still uploads the full `BatchFrame` geometry span, and unloaded textures are deleted only after the residency grace window.
- Revisit when: Geometry-heavy scenes show upload cost, or games unload many large textures and need GPU memory back immediately.
- Notes: Candidates are uploading only the drawable part of the geometry, chunked/ring/fence buffer policies, map-buffer/orphaning choices, and a renderer-to-host seam for deleting textures right after unload. A game-configurable texture budget would need an ADR. Keep backend handles out of `Assets` and loader outputs.

### Retained Mesh Extraction Allocation

- Status: Open
- Source: plan [`0027.01`](archive/plans/0027.01-core-extraction-scratch-seam.md)
- Deferred because: Primitive scratch makes warmed sprite/text extraction allocation-free, but each extracted `RenderMesh` still allocates owned vertex and index vectors.
- Revisit when: Mesh-heavy scenes show frame-time or allocation pressure, or primitive storage is redesigned.
- Notes: Keep this separate from `engine-gl` batch scratch.

### Advanced 2D Renderer Features

- Status: Open
- Source: [ADR 0009](adr/0009-retained-mode-renderer.md), [ADR 0010](adr/0010-gl-family-baseline.md)
- Deferred because: The renderer covers sprites, atlases, palette variants, textured meshes, blend modes, rectangular clipping, and color transforms; other primitives were not needed yet.
- Revisit when: A game or helper needs runtime atlas packing, dirty-rect glyph uploads, reordering non-contiguous state, texture arrays, materials or custom shaders, render targets, untextured geometry, GPU palette lookup, or full color matrices.
- Notes: Keep CPU mirrors for reset safety and WebGL details out of `engine-core`. Features above the WebGL1/GLES2 baseline must be optional paths ([ADR 0010](adr/0010-gl-family-baseline.md)).

## Text

### Advanced Text Rendering

- Status: Open
- Source: [ADR 0013](adr/0013-text-rendering.md)
- Deferred because: TTF layout is one codepoint to one glyph with horizontal kerning, and output-scale handling uses `1/64` scale bins; there is no shaping or typography stack.
- Revisit when: A game needs shaping (HarfBuzz-class), fallback fonts, locale-aware wrapping, rich text, UI widgets, subpixel/LCD antialiasing, MSDF text, or tuning of the scale-bin cache from real examples.
- Notes: Reuse the shared render-quad seam. The Kenney TTF fixtures have no non-zero kerning pair, so stronger kerning tests need a new committed fixture.

### Broad Bitmap Font Format Coverage

- Status: Open
- Source: [ADR 0013](adr/0013-text-rendering.md), plan [`0017.03`](archive/plans/0017.03-bitmap-font-mugen-example.md)
- Deferred because: The example parses only legacy M.U.G.E.N FNT v1 and the 8-bit RLE PCX shape its fixture needs.
- Revisit when: A game or helper needs BMFont/AngelCode, alpha-mask bitmap text, other PCX variants, or a public font-format helper crate. M.U.G.E.N-specific formats (such as SFF-backed FNT v2) are out of scope; the engine is general-purpose.
- Notes: Parsers stay in helpers. Convert every format to `BitmapFontData` before creating a `Font`.

## Assets and Loading

### Advanced Asset Path and Processing Infrastructure

- Status: Open
- Source: [ADR 0008](adr/0008-custom-loaders-and-asset-paths.md)
- Deferred because: Virtual paths cover the asset root and parent-relative dependencies only.
- Revisit when: A game or helper needs multiple asset sources, subasset labels, hot reload, asset processors or meta files, or remote/VFS source routing.
- Notes: Keep paths virtual and host-owned. Loaders never get raw filesystem access.

### Full Default Loader Coverage

- Status: Open
- Source: [ADR 0008](adr/0008-custom-loaders-and-asset-paths.md), [ADR 0015](adr/0015-audio-formats-and-budgets.md)
- Deferred because: Built-in loaders cover PNG/JPEG, WAV/OGG/MP3, TTF, and raw bytes; other formats are left to custom loaders.
- Revisit when: A helper needs another image, audio, or font format by default, or a host needs its own decode/I/O policy.
- Notes: See Broad Bitmap Font Format Coverage before adding a default font parser.

### Wasm Off-Main-Thread Decoding

- Status: Open
- Source: plan [`0015`](archive/plans/0015-custom-loaders-and-kenney-atlas-example.md), [ADR 0022](adr/0022-threading-and-workers.md), `crates/engine-wasm/src/loader/`
- Deferred because: built-in PNG/JPEG images decode in Web Workers (`ImageDecodeJob`), but TTF fonts, WAV sounds, and custom `Loader::load` still run on the browser main thread from a time-budgeted queue, so one large asset of those kinds still blocks the frame it decodes in.
- Revisit when: Games load single non-image assets that decode in more than a frame (the console warns above 50 ms), or large custom loaders become common.
- Notes: Custom loader outputs are arbitrary Rust types that cannot cross into another wasm memory; moving them would need a serde bound on opt-in loaders and messaging for `LoadDeps` dependency requests, which reserve handles on the game thread. Games can already load bytes with `load_binary` and process them in a `JobPool`. Browser-native image decoding (`createImageBitmap`) loses exact pixels through premultiplied alpha.

### Remove Deprecated Handle `id()` Methods

- Status: Open (v1)
- Source: [ADR 0006](adr/0006-store-backed-asset-handles.md), [ADR 0017](adr/0017-game-facing-api-style.md)
- Deferred because: `Image::id()`, `Sound::id()`, and `Font::id()` are deprecated aliases kept after handles became owner-scoped store keys; their values are not stable or persistable.
- Revisit when: Before the first public release.
- Notes: Delete the three methods (`crates/engine-core/src/image.rs`, `audio/sound.rs`, `font.rs`) and any `allow(deprecated)` uses; `debug_id()` stays. The prototype has no compatibility-shim policy, so no replacement alias.

## Audio

### Sound Playback Completion

- Status: Open (v1)
- Source: [ADR 0014](adr/0014-direct-call-audio.md)
- Deferred because: A `PlaybackHandle` cannot report that a non-looping sound finished, so games cannot sequence music or reuse voice slots without guessing durations.
- Revisit when: Before the first public release.
- Notes: Stay within the direct-call model (no event queue): for example a queryable playback state that becomes finished on every backend, including streamed wasm media. Previously listed under Audio Playback API Extensions.

### Audio Playback API Extensions

- Status: Open
- Source: [ADR 0014](adr/0014-direct-call-audio.md), [ADR 0015](adr/0015-audio-formats-and-budgets.md)
- Deferred because: Playback covers play/stop/params, groups, loop regions, and pause/resume on all three hosts; richer control was not needed yet.
- Revisit when: A game needs initial-paused playback, seeking or position queries, fades or crossfades, completion callbacks (completion state is its own v1 entry), loop tags or cue points embedded in assets, streamed URL sources, more streaming codecs, loop regions on streamed wasm music, or `PlayParams` parity such as pan on every backend.
- Notes: Stay within the direct-call model. There is no event queue.

### Wasm Audio Unlock Contract

- Status: Open
- Source: [ADR 0014](adr/0014-direct-call-audio.md), plan [`0026.01`](archive/plans/0026.01-wasm-runtime-diagnostics-lifecycle.md)
- Deferred because: Playback requested before the browser's audio unlock is dropped with a console diagnostic; games cannot observe unlock state.
- Revisit when: A game needs queued pre-unlock playback or a game-visible unlock state or callback.
- Notes: This is a host contract question, not a game UI mandate. Games decide how to prompt the player.

### Browser Audio Automation Coverage

- Status: Open
- Source: plan [`0012`](archive/plans/0012-mp3-wav-audio-loaders.md)
- Deferred because: wasm audio caps, pending-install diagnostics, and Blob URL cleanup are covered only by unit tests and manual browser checks.
- Revisit when: wasm games load many audio assets at once, browser memory pressure shows up, or streamed media failures need cross-browser regression coverage.
- Notes: Exercise concurrent `decodeAudioData` limits, pending encoded bytes, media element and Blob URL caps, per-frame install polling, cleanup of rejected buffers, and codec error reporting under `wasm-bindgen-test` or an equivalent runner.

## Input

### Text Input and IME

- Status: Open
- Source: plan [`0003`](archive/plans/0003-portable-input-wasm.md)
- Deferred because: Input models physical controls only; `TextInputSnapshot` stays empty.
- Revisit when: Name entry, chat, console input, UI widgets, or editor tooling needs text.
- Notes: Keep text input separate from keyboard control mappings.

### Advanced Pointer, Touch, and Cursor Input

- Status: Open
- Source: plan [`0003`](archive/plans/0003-portable-input-wasm.md)
- Deferred because: Input models one primary pointer in logical coordinates.
- Revisit when: A feature needs multi-touch, pointer capture, wheel scrolling, mouse lock, custom cursors, or on-screen touch controls.
- Notes: Platform event details stay in host runners.

### User-Rebindable Input and Controller Profiles

- Status: Open (v1)
- Source: [ADR 0016](adr/0016-portable-input.md)
- Deferred because: Bindings are static game-declared keyboard defaults, and controllers use the fixed shared mapping.
- Revisit when: A game or editor needs user-configurable controls, game-declared gamepad bindings, persisted controller profiles, or localized button labels.
- Notes: Design these together. Keep `KeyboardBinding` and `ActionBinding` host-neutral. User bindings are saved through `ctx.storage` ([ADR 0021](adr/0021-persistent-game-storage.md)), not a separate mechanism; their stored format needs an ADR.

### Haptics and Libretro Keyboard Input

- Status: Open
- Source: [ADR 0016](adr/0016-portable-input.md), plan [`0036.03`](archive/plans/0036.03-libretro-host.md)
- Deferred because: Controller support covers browser standard gamepads, `gilrs` on desktop, and RetroPad polling. Haptics and libretro keyboard callbacks are not implemented.
- Revisit when: A game needs rumble, or libretro games need keyboard input.
- Notes: Libretro keyboard callbacks need their own ADR and may only be best-effort semantic keys if the frontend cannot provide physical positions compatible with `KeyboardKey`.

### Fixed-Tick Input Buffering, Replay, and Netplay Semantics

- Status: Open
- Source: [`principles.md`](principles.md) (non-goals)
- Deferred because: The principles leave fixed-tick determinism and replay/rollback to games and helpers.
- Revisit when: A helper crate targets fighting-game compatibility, deterministic replay, rollback, or libretro netplay.
- Notes: A framework-level change here would change a principle and needs a superseding ADR.

## Hosts and Runtime Evidence

### Runtime Device Evidence

- Status: Open
- Source: [ADR 0002](adr/0002-three-hosts-one-game.md), plans [`0028`](archive/plans/0028-native-desktop-runtime.md)–[`0030`](archive/plans/0030-native-desktop-controller-input.md), [`0036.04`](archive/plans/0036.04-libretro-docs-validation.md)
- Deferred because: All three hosts are implemented. Native desktop proof comes from the smoke and verifier scripts, which may report `not_available` without a display or audio device. Libretro proof comes from local RetroArch and Mesa GLES2/GLES3 harnesses.
- Revisit when: Examples are advertised as fully runnable on every host, or a release needs hardware-backed proof.
- Notes: Missing pieces: hardware-backed desktop evidence (a real GPU, audio device, and controllers in CI or a lab), more libretro frontends, and physical ARM runtime validation. Keep compile checks, harness captures, and device evidence clearly separated in reports.

### Additional Libretro Frontends and Transports

- Status: Open
- Source: plans [`0036`](archive/plans/0036-libretro-platform.md), [`0036.03`](archive/plans/0036.03-libretro-host.md)
- Deferred because: The libretro host needs std filesystem access and OS threads, and supports desktop GL 2.1 compatibility and GLES2/GLES3 only.
- Revisit when: A concrete frontend or device needs frontend VFS transport, std-less or threadless targets, desktop core-profile GL, or Vulkan/Direct3D.
- Notes: The `.rge` marker's contents are ignored and its parent directory is the asset root. Without content, assets come from the frontend system directory's `retro-game-engine` folder. Save states and netplay stay outside the framework.

### Host Conformance Coverage

- Status: Open
- Source: plan [`0033`](archive/plans/0033-pre-platform-correctness.md), PR #2
- Deferred because: `engine-glow`, `engine-audio`, and `examples/host-conformance` give native and libretro shared execution and one deterministic fixture, but conformance cases are not systematic.
- Revisit when: Adding a frontend integration, or before duplicating execution logic in a host.
- Notes: Cover startup failure, shutdown, loop duration and wrapping, asset paths, and partial GPU failures. Contexts, device I/O, and frontend framebuffers stay host-owned.

### Wasm Host Diagnostics Contract

- Status: Open
- Source: plan [`0026.01`](archive/plans/0026.01-wasm-runtime-diagnostics-lifecycle.md)
- Deferred because: wasm diagnostics (startup, frame, host effects, lifecycle, loads, audio unlock) are console-only and private to the host.
- Revisit when: Browser automation needs structured assertions, or a product needs host diagnostic callbacks or a visible shell status.
- Notes: Games show their own errors and can emit `HostEffect::ReportError`. The engine does not prescribe game screens.

## Helpers and Documentation

### Gameplay and World Helpers

- Status: Open
- Source: plan [`0009`](archive/plans/0009-wasm-runtime-transform-foundations.md)
- Deferred because: Examples implement movement and camera-like layer transforms in game code; the framework has no gameplay systems.
- Revisit when: Games or helper crates need reusable physics, collision, tilemaps, parallax, level or scene formats, fixed-tick movement, or camera helpers.
- Notes: Helpers sit on top of the public `Game` and renderer API. A framework-owned camera object needs an ADR ([ADR 0011](adr/0011-logical-viewport-and-coordinates.md)).

### Complete Host-Author API Reference

- Status: Open
- Source: [ADR 0019](adr/0019-documentation-site.md), plan [`0035`](archive/plans/0035-learning-paths-and-construct-reference.md)
- Deferred because: The reference covers game-facing constructs. Host exports are classified and linked to the advanced host guide instead of explained member by member.
- Revisit when: External custom-host authors need exhaustive backend, transport, and extraction documentation.
- Notes: Keep guide Appendix B and the advanced host page. Do not hide mixed-purpose game methods by classifying their owning type as host-only.

## Closed

- **Generic store-backed asset handles:** `Handle<T>`, `BinaryAsset`, and custom loader outputs, in PR #1 (plans `0013.01`, `0015`).
- **Native desktop runtime, audio, and controllers:** PR #1 (plans `0028`–`0030`).
- **Libretro runtime:** PR #2 (plan `0036`). Remaining evidence is under Runtime Device Evidence.
- **Viewport and backing-store oversampling:** wasm DPR, TTF output-scale rasterization and snapping, native drawable-size routing, and libretro frontend scaling, in PR #1 and PR #2 (plans `0026.02`, `0026.03`, `0028`, `0036`). Font oversampling remains under Advanced Text Rendering.
- **Docs site and example metadata generator:** Zola site, generated example metadata, wasm gallery, learning paths, and game-facing reference, in PR #1 (plans `0031`, `0035`).
- **Texture upload budgeting:** per-frame byte budget with deferred draws on all three hosts, replacing the wasm-only glyph cap and pacing reset rebuilds (ADR 0020, branch `chore/refactor`). Geometry budgets remain open.
- **Wasm WebGL context loss and restore:** real `webglcontextlost` / `webglcontextrestored` handling with no WebGL calls while lost, GPU object rebuild, and `on_graphics_reset` on restore; verified in headless Chrome with `WEBGL_lose_context` (branch `chore/refactor`).
- **Background workers:** `ctx.workers` actors and `JobPool`s on OS threads (native, libretro) and Web Workers (wasm), with an inline fallback and test executor; built-in images decode off the browser main thread (ADR 0022, branch `chore/refactor`).
- **Persistent game storage:** `ctx.storage` key-value store with pluggable `StorageBackend`s and host defaults (files on desktop and libretro, IndexedDB on web) (ADR 0021, branch `chore/refactor`). Unblocks User-Rebindable Input.
- **Wasm decode bursts:** decodes run from a time-budgeted main-thread queue so bursts spread over frames, with slow-decode warnings (branch `chore/refactor`). Off-main-thread decoding remains open.
- **Shared GL and audio execution:** `engine-glow` and `engine-audio`, in PR #2 (plans `0036.01`, `0036.02`).
