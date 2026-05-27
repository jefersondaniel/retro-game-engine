---
id: 0011
title: Centralize Resource Stores
layer: framework
locked_decisions:
  - "[amendment] Asset model scope: replace refcounted asset handles with slim store-backed handles for the built-in asset family"
  - "[amendment] Store lifetime policy: choose how store-backed asset entries are reclaimed or retained"
  - "Handle dependency: use thunderdome generational arenas for centralized resource stores"
  - "Store ownership and loading API: preserve game-facing ctx.assets.load_* while centralizing handle state"
  - "[amendment] Public Copy API cleanup: pass asset handles by value where practical"
  - "Public readiness API shape: choose the game-facing store-backed status/query surface"
  - "[amendment] Stale/missing asset behavior: define how Copy handles behave when their store entry is unavailable"
---

# Centralize Resource Stores

## Context

`Image`, `Sound`, `Font`, and `AtlasRegion` currently look like handles but carry shared state through `Arc<Mutex<...>>` or `Arc<...>` internals. That makes every pass through renderer, audio, asset, sprite, atlas, or text state clone a refcounted pointer instead of copying a slim resource key. It also spreads state transitions across the handle objects themselves: `Image::set_installing`, `Image::finish_installing`, `Sound::set_ready`, `Font::take_installing`, and `AtlasRegion::validate_if_possible` all mutate through a shared handle rather than through one central owner.

The requested direction is to make public resource handles small `Copy` identifiers and keep resource state centralized in subsystem stores. This deliberately conflicts with the current constitution and guide, which say asset resources are refcounted handles, `Clone` frees automatically on last drop, and asset handles never go stale (`spec/constitution.md` §4, guide §1 "Loading: Submit-and-Forget", guide §1 "Resource Lifetime"). The plan therefore starts with an amendment gate before implementation.

Current code anchors:

- `crates/engine-core/src/image.rs` — `Image { id, Arc<Mutex<ImageState>> }`, image readiness, snapshots, and state transitions.
- `crates/engine-core/src/audio.rs` — `Sound { id, Arc<Mutex<SoundState>> }`, backend install state, pending installs, and playback queues.
- `crates/engine-core/src/font.rs` — `Font { id, Arc<Mutex<FontState>> }`, parsed TTF readiness and renderer installation.
- `crates/engine-core/src/renderer.rs` — `AtlasRegion { Arc<AtlasRegionInner> }`, weak pending-region tracking, sprite/text extraction, and the already-large renderer source that should be split while touching this area.
- `crates/engine-core/src/assets.rs` — load deduplication maps currently store cloned handles and mutate handle state when completions arrive.

External/reference anchors:

- Godot's RID model keeps user-facing resource references as opaque numeric handles and validates them through centralized owners (`spec/references/godot-rendering.md` §5). The useful lesson is the slim opaque key plus store validation, not Godot's full server/thread model.
- Macroquad uses refcounted `Texture2D` and `Sound` cleanup (`spec/references/macroquad.md` §6.2 and §7.1), which validates the current constitution but also highlights the trade-off this plan is intentionally changing.
- `thunderdome` 0.6.1 provides 8-byte `Copy` generational `Index` values, `Option<Index>` also 8 bytes, constant-time insert/lookup/remove, and stale-key detection through `Arena::get` returning `None`.

## Locked Decisions

| # | Decision | Choice | Rationale |
|---|---|---|---|
| 1 | [amendment] Asset model scope: replace refcounted asset handles with slim store-backed handles for the built-in asset family | Built-ins now | Implement existing `Image`, `Sound`, `Font`, `Atlas`, and `AtlasRegion` first while amending the asset-family direction and backlogging not-yet-implemented generic/Binary/Indexed/Palette handles. |
| 2 | [amendment] Store lifetime policy: choose how store-backed asset entries are reclaimed or retained | Explicit unload now | Centralized stores should own removal instead of growing for the full runtime; generation-checked handles make unload safe and observable. |
| 3 | Handle dependency: use thunderdome generational arenas for centralized resource stores | Use thunderdome | Matches the requested crate and gives compact `Copy` generational keys behind engine-owned newtypes. |
| 4 | Store ownership and loading API: preserve game-facing ctx.assets.load_* while centralizing handle state | Hidden ResourceStores | Keep game code focused on `ctx.assets.load_*` and hide store/reservation plumbing inside framework/runtime internals. |
| 5 | [amendment] Public Copy API cleanup: pass asset handles by value where practical | By value | Copy handles should not make examples spell old refcount/borrrow patterns such as `.clone()` or `audio.play(&sound, ...)`. |
| 6 | Public readiness API shape: choose the game-facing store-backed status/query surface | Owner methods | Status follows subsystem ownership: renderer queries images/fonts/atlas resources and audio queries sounds, without exposing raw arenas. |
| 7 | [amendment] Stale/missing asset behavior: define how Copy handles behave when their store entry is unavailable | StaleHandle errors | Explicit unload makes stale handles possible, so non-idempotent operations should report stale asset handles instead of silently hiding bugs. |

## Proposed Approach

### 1. Amend the resource lifetime contract

If Decisions 1, 2, 5, and 7 approve the requested direction, update `spec/constitution.md` §4 and §7 plus the corresponding guide sections before code changes. Replace "asset resources are refcounted handles" with a store-backed model:

- Built-in asset/resource handles such as `Image`, `Sound`, `Font`, `Atlas`, and `AtlasRegion` are slim `Copy` keys that name entries in centralized stores.
- The constitution should describe the general asset-family direction, including future `IndexedImage`, `PaletteVariant`, `BinaryAsset`, and generic `Handle<T>` entries, while this implementation slice only changes built-in types that exist in code today.
- The store lifetime policy is explicit unload: built-in asset entries can be removed from their centralized arenas, backend/GPU sidecars are torn down, and stale copied handles are rejected through generation checks.
- Backend-native handles remain inside backend/subsystem state and never enter public handles or loader payloads.

Keep the single `Game` implementation, submit-and-forget loading, no backend-native handles in core payloads, and retained renderer rules intact.

### 2. Add a small typed-handle layer over thunderdome

Add `thunderdome = "0.6.1"` to `[workspace.dependencies]` and `crates/engine-core/Cargo.toml` if Decision 3 approves it.

Create a cohesive module, likely `crates/engine-core/src/handles.rs`, with a module-level `//!` orientation comment per `spec/patterns/split-large-source-files.md`. Define newtypes rather than exposing `thunderdome::Index` directly:

- `Image`, `Sound`, `Font`, `Atlas`, and `AtlasRegion` become `#[derive(Clone, Copy, PartialEq, Eq, Hash)]` wrappers around a private generational index.
- Implement `Debug` manually for every public resource handle so logs show an opaque `debug_id()` and do not leak `thunderdome::Index` structure.
- Do not expose `raw()` or `id()` as persistable identity. If public diagnostics need identity, expose `debug_id()` and document it as logging-only. Keep `thunderdome::Index::to_bits()` private unless FFI or persistence is deliberately planned later.
- Keep `LayerId`, `ItemId`, `AudioGroupId`, and `PlaybackHandle` as they are unless a later plan deliberately moves runtime IDs to thunderdome too. This plan targets the Arc-backed asset/resource pattern, not every ID in the engine.

Do not expose `thunderdome` in the public API. Public handles remain engine-owned domain types.

### 3. Introduce an internal ResourceStores owner

Add a cohesive internal store owner, likely `crates/engine-core/src/resources.rs`, with a module-level `//!` orientation comment. This is the centralized state the public handles name. `Assets`, `Renderer`, and `Audio` may hold or borrow access to it through engine-internal wiring, but game handles never carry store references.

The store owner separates pure asset state from backend sidecars:

- Pure/loadable states live in store arenas keyed by `Image`, `Sound`, `Font`, `Atlas`, and `AtlasRegion`.
- Renderer-owned sidecars, such as GPU texture cache state and glyph page upload state, remain in `Renderer` and are keyed by copied handles or renderer-owned page ids.
- Audio-owned sidecars, such as `BackendSoundId`, pending async install tokens, and active playback backend ids, remain in `Audio` and are keyed by copied `Sound` handles plus install tokens.
- Backend-native handles still do not appear in `ResourceStores`, loader payloads, public handles, or generic asset state.

This boundary keeps `Renderer` and `Audio` non-`Send`/non-`Sync` while allowing `Assets` and `LoadDeps` to mint handles without borrowing those subsystems. Add an internal `AssetReservationRegistry` as the synchronized reservation front door to the same authoritative arenas that renderer/audio/status queries later read; it must not mint keys for a separate later arena insertion.

- The registry is `Send + Sync + 'static` and is the only worker-visible allocation/dedup surface. It may use a narrow internal lock for path/type maps and handle reservation, but it must not expose per-handle `Arc` state or backend/native handles.
- For a `(path, asset type)` miss, the registry inserts a `Loading` placeholder directly into the authoritative `thunderdome::Arena` for that asset kind and returns the resulting typed generational key. Repeated calls from game code or `LoadDeps::load` return the same copied handle.
- Loader workers can reserve child handles and enqueue child requests using the registry plus request sender only. They never borrow `Renderer`, `Audio`, game state, GPU caches, or audio backend sidecars.
- `Assets::prepare` is the game-thread materialization point: it drains completed request ids, validates that each completion still targets the reserved arena entry/generation, replaces that entry's placeholder with the pure payload or failed state, and queues renderer/audio install work.
- Native/mobile worker pools, wasm async loads, and libretro synchronous pumps all use this same reservation path; no host may special-case dependency loads by touching non-`Send` stores.

### 4. Centralize image/font/atlas state for rendering

Split `crates/engine-core/src/renderer.rs` before or during this work because it is already over 800 lines and mixes retained items, atlas state, render extraction, stale-handle errors, and configuration. The smallest useful split is:

- `resources.rs` or `renderer/resource_access.rs` for image/font/atlas state transitions and renderer-facing accessors.
- `renderer/sprite.rs` stays responsible for sprite source/init/mutation and retained sprite state.
- `renderer/text.rs` or existing `text.rs` stays focused on text item/glyph behavior.

Introduce store-backed arenas:

- `images: Arena<ImageState>` where `ImageState` holds `Loading`, `Installing(ImageData)`, `Ready(ImagePayload)`, and `Failed(String)`.
- `fonts: Arena<FontState>` where `FontState` holds `Loading`, `Installing(TtfFontData)`, `Ready(TtfFontData)`, and `Failed(String)`.
- `atlases: Arena<AtlasState>` holding the source `Image` handle.
- `atlas_regions: Arena<AtlasRegionState>` holding parent `Atlas`, rectangle, pending/ready/failed validation state.

Move image/font constructors and state transitions onto store accessors used by `Renderer` and `Assets`:

- `Renderer::create_image(data) -> Result<Image>` inserts a ready image entry.
- `Renderer::create_ttf_font(data) -> Result<Font>` inserts a ready font entry.
- Add owner-side unload APIs for renderer-owned resource kinds, such as `Renderer::unload_image(image)`, `Renderer::unload_font(font)`, `Renderer::destroy_atlas(atlas)`, and `Renderer::destroy_atlas_region(region)`, with exact names chosen during implementation for readability. Unload/destroy calls are idempotent; non-idempotent operations using removed handles return `Err(StaleHandle)` with asset-aware `HandleKind` values.
- Hidden install APIs accept handles and payloads, look up the arena entry, and update state centrally before renderer upload work runs.
- `Renderer::prepare()` validates only queued pending atlas regions by reading image state from the same store. Ready/failed regions leave the pending queue and must not be rescanned every frame.
- `render_source_snapshot`, `render_source`, and text glyph preparation resolve handles through renderer stores instead of calling methods on handle-owned state.
- Ready image storage must avoid the current duplicate large-buffer shape. Store one CPU mirror per image, such as `Arc<[u8]>` plus metadata, and make `ImageSnapshot` a cheap metadata/`Arc` clone.
- Render batch identity remains the resolved backing image/texture plus filter/pipeline state, not `AtlasRegion` identity. `source_rect` stays vertex/quad data per `spec/patterns/batch-compatible-2d-quads.md`.
- Unloading an image invalidates renderer GPU cache entries for that image and makes dependent atlas/atlas-region reads stale. The implementation must not silently skip stale sources: it should either cascade/detach dependent retained entries during unload or make fallible extraction/render paths surface `Err(StaleHandle)` with asset-aware `HandleKind` values.

Retained sprites and text items store copied `Image`, `AtlasRegion`, and `Font` handles without refcount increments. `SpriteSource` can remain `Image(Image) | AtlasRegion(AtlasRegion)` for game-facing readability.

### 5. Centralize sound state for audio

Introduce `sounds: Arena<SoundState>` in the central store and make `Sound` a copied handle into it. Keep backend install/playback sidecars in `Audio`.

Move sound state transitions onto `Audio`:

- `Audio::create_sound(payload) -> Result<Sound>` inserts a loading/pending sound entry, then installs through the active backend.
- Add `Audio::unload_sound(sound) -> Result<()>` or an equivalent owner-side method. It removes the sound entry, tears down backend sidecars, and stops or finishes queued/active playback instances that reference the unloaded sound. The unload call itself is idempotent; future non-idempotent uses of the old copied handle return `Err(StaleHandle)`.
- `Audio::install_sound(sound, data)` looks up sound state, asks the backend to install, and records payload/failed state centrally while `Audio` records backend sidecar state.
- Async backend installs use a monotonic install token or full generation-preserving sound key, not only a raw slot. Completion handling must validate that the sound still exists and still expects that install before marking it ready.
- `Audio::pending_installs` stores `(Sound, SoundData, InstallToken)` without cloning a refcounted state cell.
- Playback instances store `Sound` by copy. `start_playback_if_ready` resolves backend IDs through `Audio` sidecars and store status.
- `Audio::fill` must not allocate, lock, decode, install, poll async backend state, or touch loader queues. Arena/store lookups happen only in game-thread calls and prepare, not in the real-time fill path.

Pending and failed sounds should preserve current high-level playback behavior where possible: play on pending queues, play on failed becomes silent/finished, and group stale errors remain unchanged.

### 6. Rework Assets into a request-to-handle coordinator

`Assets` becomes the load-request coordinator over the central store: it deduplicates paths, reserves or reuses copied handles, drains completions, updates pure load state, and routes renderer/audio install work without becoming a backend owner:

- Path maps keep copied handles: `images_by_path: HashMap<String, Image>`, `sounds_by_path: HashMap<String, Sound>`, `fonts_by_path: HashMap<String, Font>`.
- Request maps keep copied handles by request id.
- Preserve the game-facing `ctx.assets.load_image(path)`, `ctx.assets.load_audio(path)`, and `ctx.assets.load_ttf(path)` shape. Any store access needed to reserve handles is hidden behind `Assets`/`FrameContext`/runtime internals.
- When an explicitly unloaded handle was originally path-backed, `Assets` must stop deduplicating to the removed generation. A later `ctx.assets.load_*` for the same `(path, asset type)` reserves a fresh handle and enqueues a fresh request.
- `Assets::prepare()` drains completions into per-subsystem pending-install queues for the completed request ids only. It must not scan every path map or every arena entry each frame.
- Host runners use one neutral prepare sequence: drain host load requests as needed, `Assets::prepare(...)` to settle completions and queue installs, graphics-reset handling if pending, `Renderer::prepare(...)`, `Audio::prepare(...)`, game frame, audio output pump if needed, render. The exact function signatures may evolve, but all four host runners must preserve the same order.

Keep load-channel behavior intact: requests still travel through `LoadChannels`, completions still arrive out of order, and loaders still return pure Rust payloads.

### 7. Public Copy and query/readiness API

Implement the approved by-value handle and owner-method status shape:

- Update public methods that only consume identity to take handles by value where practical. Likely changes include `Audio::play(sound, params)` instead of `Audio::play(&sound, params)`, `TextInit::new(font, layer)` without clone pressure, and `SpriteSource::Image(image)` examples without `.clone()`.
- Use owner-specific status/query methods for the approved API: direct methods such as `ctx.renderer.image_status(image)`, `ctx.audio.sound_status(sound)`, `ctx.renderer.font_status(font)`, and `ctx.renderer.image_dimensions(image)` should include preload-gate examples so game code does not infer loading/failed/stale state from `Option` alone.
- Use a named status enum or result shape that distinguishes at least `Loading`, `Installing`, `Ready`, `Failed`, and `Stale`/`Missing`. Do not make game code infer failed vs loading vs stale only from `None`.

Prefer readable game-facing APIs from `spec/patterns/readable-game-facing-api.md`: avoid making common game code spell raw arena operations or `Index` terminology.

### 8. Update examples and tests

Update examples and guide snippets for the new Copy handle style. Existing examples that pass handles into `SpriteSource`, `TextInit`, or audio playback should stop teaching the old refcounted `.clone()` / borrowed-handle pattern when a by-value copied handle is clearer.

Update tests to cover:

- `Image`, `Sound`, `Font`, `Atlas`, and `AtlasRegion` are `Copy` and do not require `.clone()` in sprite/text/audio flows.
- Load deduplication returns the same copied handle for repeated `(path, asset type)` calls.
- Explicit unload removes store entries, tears down renderer/audio sidecars, stops or invalidates dependent runtime use as specified, and lets a later load of the same path reserve a fresh generation.
- Loading image sprites still create before readiness and draw after prepare.
- Atlas regions from loading images validate after prepare and failed regions stay non-drawable.
- Render quads still share image pixel snapshots without cloning pixel buffers.
- Sound playback on pending and failed handles keeps the existing queued/silent behavior.
- Font/text readiness keeps pending text non-drawable and ready text drawable.
- Stale/missing handle behavior returns `Err(StaleHandle)` for non-idempotent operations and reports `Stale`/`Missing` through status queries consistently.
- Out-of-order completions and dependency loads can reserve/return handles without borrowing `Renderer` or `Audio` from loader workers.
- Repeated steady-state `prepare()` with many ready resources processes only pending queues, not every stored asset.
- Large ready images retain approximately one CPU pixel copy per image, and render snapshots remain cheap clones.
- Image and atlas-region quads backed by the same image preserve contiguous batching when filter/pipeline state matches.
- WebAudio async install completions cannot mark a reused/stale sound slot ready.
- `Audio::fill` remains free of loading/install/polling work.

## Out of Scope

- Generic `Handle<T>`, custom loader output handles, `BinaryAsset`, `IndexedImage`, and `PaletteVariant` implementation. The constitution/guide amendment should name the store-backed direction for these asset-family members, and implementation must add or update a `Generic Store-Backed Asset Handles` backlog entry because this plan deliberately defers them.
- Moving `LayerId`, `ItemId`, `AudioGroupId`, or `PlaybackHandle` to thunderdome. They are already slim IDs without the Arc state problem.
- Persisting or serializing handles. `thunderdome::Index::to_bits()` is for debug/FFI-style identity only in this plan.
- Screen-scoped asset bundles, hot reload, automatic reachability GC, or broader cache policies beyond the explicit unload behavior approved in Decision 2.
- Host-runner backend rewrites. WebGL/WebAudio/native/mobile/libretro seams should continue to consume framework extraction/install state through existing prepare calls.

## Verification

- `cargo fmt --all`
- `cargo test --workspace`
- `cargo check --workspace --target wasm32-unknown-unknown`
- `cargo check --package engine-native`
- `cargo check --package engine-mobile`
- `cargo check --package engine-libretro`
- Targeted example/package checks for every example whose handle usage changes.
- Compile-time assertions that `Image`, `Sound`, `Font`, `Atlas`, and `AtlasRegion` are `Copy + Send + Sync + 'static`, while `Renderer` and `Audio` remain non-`Send`/non-`Sync`.
- Tests or instrumentation proving prepare work is pending-queue-driven in steady state, large image storage keeps one CPU pixel copy, render batching still groups same-image atlas regions, stale/async sound install completions are ignored safely, and `Audio::fill` does not allocate, lock, decode, install, poll async backend state, touch loader queues, or perform resource-store lookups.
- Host/facade checks that exercise public entry surfaces per family: native `cargo check -p engine`, wasm `cargo check -p engine --target wasm32-unknown-unknown`, libretro export/facade checks using the package/features this workspace supports, and a real mobile target check or documented CI-equivalent for Android/iOS cfgs.
- Manual/API review: examples and guide snippets should no longer need `.clone()` solely to pass `Image`, `Sound`, `Font`, or `AtlasRegion` handles into retained state, and readiness examples should distinguish loading, failed, and stale/missing states according to the approved decisions.
- Spec consistency review: `spec/constitution.md`, `spec/references/game-engine-guide.md`, and `spec/backlog.md` match the approved amendment and deferrals.
