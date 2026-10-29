---
id: 0018
title: Improve Custom Asset Resource Ergonomics
layer: framework
locked_decisions:
  - "Custom asset readiness API: keep status/get/error, add an explicit AssetReadiness enum preserving failed-error identity, or add a terse ready helper with documented failure semantics"
  - "Ready-read borrowing policy: return the existing read guard with lexical-scope guidance, add a Clone/snapshot extraction helper, or redesign generic asset storage before adding higher-level helpers"
  - "Atlas helper scope: keep primitive atlas APIs, add setup-phase batch region creation, or defer a named AtlasSheet descriptor to a follow-up plan"
  - "Audio archive helper scope: keep create_sound only and document helper-owned banks, add all-or-nothing generic create_sounds, or defer bulk audio helpers to a follow-up plan"
  - "[amendment] Loading vocabulary: replace constitution/guide/example uses of materialize terminology with concrete build/create resource wording, or keep materialize as official vocabulary"
  - "Runtime target scope: wasm-visible example cleanup while native, mobile, and libretro remain compile seams"
---

# Improve Custom Asset Resource Ergonomics

## Context

Recent custom-loader examples made a recurring teaching problem visible. `examples/custom-loader-atlas` and `examples/bitmap-font-mugen` both model a one-shot phase named `try_materialize`, store `Option<Materialized*>`, manually check `Assets::error`, then `Assets::get`, and finally create renderer resources. The architecture is correct: loaders must stay pure, `LoadDeps` may return child handles without waiting, and renderer/audio resources are created by their owning subsystems on the game thread. The problem is the game-facing shape and vocabulary. Examples should teach "when parsed data is ready, build the game resources once," not an engine-internal lifecycle ceremony.

This plan follows the constitution's single `Game` contract, submit-and-forget loading, pure loader contract, store-backed handles, retained renderer model, and platform-independence rules (`spec/constitution.md` §§2, 5, 6, 8). Relevant guide anchors are guide §6 loading/loader APIs around `Assets::status/get/error`, guide §6's custom-loader snippet that says to materialize renderer resources once, and Appendix A's composite asset + helper materialization sections for SFF, SND, and bitmap fonts. Relevant patterns are `spec/patterns/readable-game-facing-api.md`, `spec/patterns/platform-neutral-examples.md`, and `spec/patterns/split-large-source-files.md`. This plan deliberately does not propose a new pattern yet: the "loaders stay pure; helpers build resources once" lesson is already in the constitution and guide, while the ergonomic gap is better handled as a public API plan.

Read-only reviews found one real framework API gap and several example/guide wording issues. The concrete API gap is the repeated failure/loading/ready polling ceremony for custom assets: `if let Some(error) = ctx.assets.error(handle)? { ... }` followed by `let Some(data) = ctx.assets.get(handle)? else { return Ok(()); }`. The wording issue is that `materialize` currently means at least three things: converting parsed format data into engine-neutral data, building renderer/audio resources once, and transitioning example state out of loading. The plan improves those surfaces without allowing loaders to receive `&mut Renderer` or `&mut Audio`.

Advisory engine research supports this direction. Macroquad commit `44afa9d199b22d1dd58fc3a287977a695b61680e` offers simple `load_texture().await` and `load_sound().await` ergonomics by coupling file load/decode to texture/audio construction (`macroquad/src/texture.rs:340-352`, `702-756`; `macroquad/src/audio.rs:109-130`), which this engine should not copy because loaders cannot touch renderer/audio. Bevy commit `564eb4fc3383b7b61d871ce1c28318f79459c56c` returns handles immediately from `AssetServer::load` (`bevy_asset/src/server/mod.rs:359-365`), lets sprites and audio players store asset handles (`bevy_sprite/src/sprite.rs:20-30`, `53-68`; `bevy_audio/src/lib.rs:22-26`), and skips rendering/playback until prepared data exists (`bevy_sprite_render/src/render/mod.rs:698-701`; `bevy_audio/src/audio_output.rs:109-113`), reinforcing this engine's pending-handle model without importing ECS. Godot commit `c96e11965f1568343c65d783833250a6a9411cb2` hides backend resources behind resource/server APIs (`scene/resources/image_texture.cpp:58-84`; `scene/resources/audio_stream_wav.cpp:519-525`, `611-626`), reinforcing that backend-native handles should stay private to renderer/audio state.

## Locked Decisions

| # | Decision | Choice | Rationale |
|---|---|---|---|
| 1 | Custom asset readiness API: keep status/get/error, add an explicit AssetReadiness enum preserving failed-error identity, or add a terse ready helper with documented failure semantics | `AssetReadiness` enum | Preserves failed-loader `Arc<anyhow::Error>` identity/downcasts while replacing repeated `error` + `get` polling with one readable state query. |
| 2 | Ready-read borrowing policy: return the existing read guard with lexical-scope guidance, add a Clone/snapshot extraction helper, or redesign generic asset storage before adding higher-level helpers | Guard + lexical scopes | Avoids adding a misleading closure helper while the current `AssetRead` holds the generic asset-store mutex. |
| 3 | Atlas helper scope: keep primitive atlas APIs, add setup-phase batch region creation, or defer a named AtlasSheet descriptor to a follow-up plan | Batch region creation | Removes common atlas-region collection boilerplate without committing to named descriptor semantics. |
| 4 | Audio archive helper scope: keep create_sound only and document helper-owned banks, add all-or-nothing generic create_sounds, or defer bulk audio helpers to a follow-up plan | Helper-owned banks | Archive keys, strict readiness gates, and channel policy are domain-specific; the framework primitive remains `create_sound`. |
| 5 | [amendment] Loading vocabulary: replace constitution/guide/example uses of materialize terminology with concrete build/create resource wording, or keep materialize as official vocabulary | Replace term | Concrete build/create wording matches the user's readability concern and avoids teaching one overloaded lifecycle word. |
| 6 | Runtime target scope: wasm-visible example cleanup while native, mobile, and libretro remain compile seams | Wasm visible | Browser proof exercises the affected examples now while sibling hosts remain honest compile/API seams. |

## Proposed Approach

Implement this as one framework leaf plan. Keep `Game::new` / `Game::frame`, `engine::run!`, `Assets::load_*`, `Assets::load::<T>`, `LoadDeps`, hidden host-runner prepare steps, renderer/audio ownership, explicit unload/destroy, and stale-handle semantics intact. Do not add a scene graph, asset dependency graph, hot reload, asset processors, default Kenney/M.U.G.E.N format loaders, or loader access to renderer/audio.

Public API direction:

- Add an explicit readiness enum because current failed custom assets store `Arc<anyhow::Error>` and `anyhow::Error` is not cheaply cloneable. A concrete shape is `Assets::readiness<T: Asset>(&self, handle: Handle<T>) -> Result<AssetReadiness<'_, T>>`, where `AssetReadiness::Loading` covers loading/installing, `AssetReadiness::Ready(AssetRead<'_, T>)` carries the current read guard, `AssetReadiness::Failed(Arc<anyhow::Error>)` preserves failed-loader error identity/downcast behavior, and stale handles still return `Err(StaleHandle)`.
- Add rustdoc and guide warnings for `AssetRead`, the selected readiness API, and any `AssetReadiness::Ready(AssetRead)` variant: the ready guard currently holds the generic asset-store mutex and must be dropped before nested `Assets` calls or before renderer/audio mutation. Guide snippets should copy owned data inside a short block, leave that block, then create renderer/audio resources.
- Implement the selected readiness API in the generic asset storage path, not by chaining public `status()` + `error()` + `get()`. The implementation should take one generic-store lock and one entry lookup per polled handle, then expose a thin `AssetLoadShared` / `Assets` façade. Put core logic near `crates/engine-core/src/generic_assets.rs`; avoid growing request coordination in `assets/request.rs` for state inspection.
- Do not add a general `map_ready`, `with_ready`, clone/snapshot helper, or storage redesign in this plan. Examples use short lexical scopes to copy `Image`, rectangles, metrics, or converted owned data, then drop `AssetRead` before any `&mut Renderer`, `&mut Audio`, or nested `Assets` call.
- Keep direct handle creation as the default teaching style for built-in assets: `load_image` returns `Image`, `SpriteSource::Image(image)` accepts pending images, `load_audio` returns `Sound`, and `audio.play(sound, params)` follows the existing queued/silent failure behavior. The new custom-asset API is for pure custom `Handle<T>` readiness, not a replacement for submit-and-forget built-in handles.
- Preserve owner-side built-in status/error APIs. `Renderer::image_status/image_error/font_status/font_error` and `Audio::sound_status/sound_error` remain the authoritative surfaces for built-in handles; this plan does not need to unify every built-in status API unless Decision 1 chooses a broader state-enum pass.

Atlas ergonomics:

- Add `Renderer::atlas_regions(&mut self, atlas: &Atlas, rects: impl IntoIterator<Item = AtlasRegionRect>) -> Result<Vec<AtlasRegion>>` or an equivalent setup-phase batch method. It should pre-size the returned `Vec` when possible, validate shared atlas/image state once per batch where possible, avoid scans over unrelated resources, and reuse existing single-region pending-image semantics. Document it as a loading/setup convenience; examples must still copy resulting `AtlasRegion` handles into animation state and avoid per-frame string/name lookup or region creation.
- Keep `Renderer::create_atlas(image)` and `Renderer::atlas_region(&atlas, rect)` as the primitive APIs. Do not add a named `AtlasSheet` / `AtlasSheetBuilder` descriptor in this plan; if implementation review finds that named descriptors are still a durable need after batch regions, record a follow-up plan/backlog entry instead.
- Do not make Kenney XML a built-in asset format. The example/helper remains responsible for parsing names and rectangles from XML into engine-neutral data.

Audio ergonomics:

- Leave `Audio::create_sound(SoundPayload)` as the primitive and document that keyed banks such as M.U.G.E.N `.snd` are helper-owned because key types, strict readiness gates, and channel replacement policy are domain-specific.
- Do not add `Audio::create_sounds`, M.U.G.E.N-specific `SoundBank`, or any other framework bulk audio helper in this plan. If repeated helper-owned bank creation becomes noisy in future examples, plan it separately with explicit partial-failure and chunking semantics.

Example and guide cleanup:

- Rename example-local `materialized` state to concrete resource names. Candidate names: `AtlasAnimationResources`, `AtlasScene`, `HudResources`, or `BitmapFontHud`; choose names that describe what the example built rather than the lifecycle phase.
- Rename `try_materialize` functions to concrete verbs such as `try_create_atlas_animation`, `try_create_hud_text`, or `try_build_hud`.
- Rename `examples/bitmap-font-mugen/src/font_materialize.rs` to a conversion-oriented name such as `bitmap_font_data.rs` or `fnt_to_bitmap_font.rs`, and rename `materialize_mugen_font` to `build_bitmap_font_data` or `convert_fnt_to_bitmap_font`.
- Split the example flow enough that `frame` reads as: if resources are missing, try to build them once; then update animation/HUD. In `custom-loader-atlas`, separate ready-data extraction from `create_atlas_animation(...) -> AtlasAnimationResources`. In `bitmap-font-mugen`, separate ready FNT read/conversion from `create_hud_text_items(...) -> HudResources`. These helpers stay private to the examples unless a later helper plan promotes them.
- Update comments and errors to say "build/create resources once after the parsed asset is ready" instead of using `materialize`, unless Decision 5 chooses official terminology.
- In guide Appendix A SND snippets, replace anonymous `(u16, u16)` tuple teaching with a helper-owned named key such as `MugenSoundId { group, number }` or `SoundKey::new(group, number)`. Keep this helper-owned; do not add a framework sound-bank key type.
- Preserve the one-shot state guard in examples so copied code does not recreate atlases, regions, fonts, sounds, sprites, or text every frame.
- Keep examples platform-neutral: one `Game` implementation, `use engine::prelude::*`, no host-specific game logic, no per-example HTML, no generated wasm-bindgen output, and metadata/README descriptions unchanged unless wording changes require a description update.

Code organization:

- Apply `spec/patterns/split-large-source-files.md`. `crates/engine-core/src/renderer.rs` is already a large mixed-responsibility file. Extract atlas-facing types and methods into a cohesive renderer submodule such as `crates/engine-core/src/renderer/atlas.rs` with a `//!` orientation comment, leaving only re-exports/delegation in `renderer.rs`.
- Keep `Assets` changes focused. `crates/engine-core/src/assets.rs` is currently small enough for a narrow façade method, while generic storage behavior lives under existing request/generic asset modules. Do not introduce a broad asset-state refactor unless Decision 1 selects an explicit state enum and implementation review confirms the scope remains contained.
- Include atlas submodule extraction in the implementation rather than appending more atlas API surface to `renderer.rs`.
- New non-trivial Rust files need `//!` orientation comments. Example module renames should preserve existing tests and module boundaries.

Spec and backlog updates:

- Step 0: update `spec/constitution.md` §5 to replace the existing `materialized into pending renderer resources` wording with semantically equivalent concrete wording such as `built into pending renderer resources`.
- Update `spec/references/game-engine-guide.md` in the same implementation so the public signatures and snippets match the chosen readiness API, atlas/audio helper decisions, and terminology decision.
- Update guide §6 custom loader examples and Appendix A examples for SFF/SND/bitmap fonts to teach the same one-shot resource-building shape with clearer names.
- Update `spec/backlog.md` only if the implementation deliberately defers a durable follow-up that is not already tracked. If named `AtlasSheet` descriptors, generic bulk audio creation, or a storage redesign for lock-free ready snapshots remain desirable after this narrower slice, add or update a discoverable backlog entry. Likely preserved entries include `Advanced Asset Path and Processing Infrastructure`, `Advanced 2D Renderer Features`, `Broad Bitmap Font Format Coverage`, `Audio Runtime and Playback API`, and `Native, Mobile, and Libretro Runtime Host Implementations`.
- Beyond Decision 5's vocabulary amendment, do not amend `spec/constitution.md` unless Phase 4 explicitly chooses to change loader ownership, submit-and-forget loading, or other constitutional behavior.

Out of scope:

- Giving `Loader` or `LoadDeps` access to `Renderer`, `Audio`, backend handles, or platform filesystem objects.
- Making parent custom assets wait for child dependencies or adding a Bevy-style dependency graph.
- Adding direct async/await loading to the `Game` contract.
- Adding hot reload, asset labels, asset processors, asset sources, VFS routing, or remote asset sources.
- Making Kenney XML, M.U.G.E.N FNT/SFF/SND, BMFont, or AngelCode formats default framework loaders.
- Adding a M.U.G.E.N-specific helper crate or public `SoundBank` type.
- Productizing native, mobile, or libretro runtime loading/audio/rendering beyond compile seams.

## Child Plans

None. This is a leaf plan.

## Verification

- `cargo fmt --all --check`
- `cargo test -p engine-core`
- `cargo test -p custom-loader-atlas`
- `cargo test -p bitmap-font-mugen`
- `cargo test --workspace`
- `cargo check --workspace`
- `cargo check --workspace --features libretro`
- `cargo check --target wasm32-unknown-unknown -p engine-core`
- `cargo check --target wasm32-unknown-unknown -p engine`
- `cargo check --target wasm32-unknown-unknown -p engine-wasm`
- `cargo check --target wasm32-unknown-unknown -p custom-loader-atlas`
- `cargo check --target wasm32-unknown-unknown -p bitmap-font-mugen`
- `cargo check -p engine-native`
- `cargo check -p engine-mobile`
- `cargo check -p engine-libretro`
- `cargo check -p custom-loader-atlas --features libretro`
- `cargo check -p bitmap-font-mugen --features libretro`
- If Android or iOS Rust targets are installed locally, run representative target-specific mobile compile checks that include `engine`, `engine-mobile`, and at least one updated example; otherwise record mobile target checks as `not available`. Treat `cargo check -p engine-native`, `cargo check -p engine-mobile`, and `cargo check -p engine-libretro` as compile/API seam checks, not runtime proof.
- Unit tests for `Assets::readiness` and `AssetReadiness`: loading/installing returns `Loading`, ready returns `Ready(AssetRead)`, failed handles preserve `Arc<anyhow::Error>` identity/downcast behavior, stale handles preserve stale-handle errors, and existing `status/get/error/unload` behavior does not regress.
- Implementation audit or unit test confirms `Assets::readiness` performs one generic-store lock and one entry lookup per polled handle instead of chaining `status()` + `error()` + `get()` internally.
- Source inspection confirms no Clone/snapshot/closure extraction helper was added and examples use lexical scopes that drop `AssetRead` before renderer/audio mutation or nested `Assets` calls.
- Tests for the atlas batch API cover ready images, pending images, failed images, zero-size rectangles, out-of-bounds rectangles after pending image readiness, stale atlas/image handles, pre-sized/bounded allocation behavior, and no broad scans over unrelated resources. Backlog/spec inspection confirms named descriptors are recorded only if implementation review finds a durable follow-up need.
- Source inspection confirms no `Audio::create_sounds` or framework `SoundBank` helper was added, and guide examples keep archive banks helper-owned with named key types.
- Example tests and source inspection confirm `custom-loader-atlas` and `bitmap-font-mugen` no longer use ambiguous `materialize` names if Decision 5 chooses replacement wording; `frame` reads as build-missing-resources-once then update animation/HUD; source bytes are not parsed/decompressed in steady-state frames; retained resources are not recreated every frame; late image/region/font errors surface clearly; and any browser/per-frame counters or logs show creation happens once after readiness.
- Example metadata/source inspection confirms both updated example crates still have one platform-neutral `Game` implementation, import engine APIs through `engine::prelude::*`, preserve `package.metadata.example` support flags truthfully, and keep wasm as the visible runtime proof while native/mobile/libretro remain compile/API seams.
- Guide/spec inspection confirms `spec/references/game-engine-guide.md`, `spec/backlog.md`, `examples/README.md`, and `examples/wasm/README.md` have no stale API signatures or custom-loader examples that contradict the implementation. Inspect `spec/constitution.md` only for the gated Decision 5 vocabulary amendment or to confirm no accidental constitutional drift.
- Build the updated examples into the shared wasm shell and smoke them in a browser:

```bash
cargo build --target wasm32-unknown-unknown -p custom-loader-atlas
wasm-bindgen --target web --out-dir examples/wasm/target --out-name wasm_example target/wasm32-unknown-unknown/debug/custom_loader_atlas.wasm
python3 -m http.server 3000 --bind 0.0.0.0 --directory .
```

- Repeat the wasm build with `bitmap-font-mugen` / `bitmap_font_mugen.wasm`, then confirm the atlas animation and bitmap-font HUD still render, no repeated resource creation appears in counters/logs, and normal browser console output is clean after assets are ready.
- Cover negative cases primarily through unit/fixture tests: malformed XML, missing image path, invalid atlas region, malformed FNT/PCX data, unsupported glyph encoding, and invalid palette data. If a browser negative smoke is run, document the exact temporary fixture/path change and restore it before completion.
