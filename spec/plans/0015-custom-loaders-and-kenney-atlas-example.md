---
id: 0015
title: Custom Loaders and Kenney Atlas Example
layer: framework
locked_decisions:
  - "[amendment] Loading handle wording: replace refcounted submit-and-forget wording with store-backed handle wording"
  - "Generic asset scope: implement store-backed Handle<T>, BinaryAsset, load::<T>, and custom loader registration in one slice"
  - "Generic Asset marker policy: require explicit impl Asset for custom loaded value types rather than a blanket implementation"
  - "Generic asset owner API: expose status, borrow, error, and unload through Assets with stale-handle semantics"
  - "Loader dependency access: expose fallible dependent asset requests through LoadDeps with normalized virtual paths, not direct filesystem access"
  - "Dependency readiness policy: parent loaders may return child handles without waiting for child completion"
  - "Loader registry collision policy: choose how duplicate (extension, output type) registrations behave"
  - "LoadDeps path API shape: choose typed AssetPath constructors versus explicit string helper methods for parent-relative and root-relative dependency paths"
  - "Path model scope: choose exact root-relative and parent-relative virtual asset path syntax, while deferring sources, labels, and hot reload"
  - "Kenney XML parser dependency: choose example-local quick-xml with default features disabled versus no XML dependency"
  - "Runtime target scope: wasm-visible custom-loader example while native, mobile, and libretro remain compile seams"
---

# Custom Loaders and Kenney Atlas Example

## Context

The constitution and guide already describe extensible loading: game authors return `BoxedLoader`s from `Game::loaders()`, call `ctx.assets.load::<T>(path)` for custom asset values, and use `LoadDeps` when a loader discovers dependent assets. The current implementation has only the public skeleton. `Loader`, `BoxedLoader`, `LoadDeps`, and `Game::loaders()` exist, but `BoxedLoader::new` discards the loader, `Assets::register_boxed` is a no-op, load requests are hard-coded to `Image`, `Sound`, and `Font`, and no generic `Handle<T>` / `BinaryAsset` storage exists. This plan turns that promised extension point into working API.

The motivating teaching case is a custom loader for Kenney TextureAtlas XML. The engine should not adopt Kenney XML as a built-in format. Instead, the example should show how a game/helper crate can parse a complex sidecar file, enqueue the referenced sheet image through the normal asset pipeline, return pure data plus dependent handles, and then materialize engine `Atlas` / `AtlasRegion` handles on the game thread. This preserves the constitution's separation between `Assets`, `Renderer`, and `Audio`: loaders parse data and request dependencies; they do not receive `&mut Renderer`, `&mut Audio`, backend handles, or platform filesystem objects.

Relevant anchors are `spec/constitution.md` §§3-5 and §8, guide §1 "Loading: Submit-and-Forget", guide §6 "Assets" and "Loaders", guide Appendix A's composite-asset materialization pattern, `spec/backlog.md` items `Generic Store-Backed Asset Handles` and `Full Default Loader Coverage`, `spec/patterns/split-large-source-files.md`, `spec/patterns/readable-game-facing-api.md`, and `spec/patterns/platform-neutral-examples.md`. Existing plan `0011` deliberately deferred generic `Handle<T>` / `BinaryAsset` while establishing the store-backed handle direction this plan consumes. The current constitution still has stale "refcounted handle" wording in the loading model; this plan must amend that wording before implementation so the constitution, guide, and code all say store-backed handles consistently.

Advisory Bevy research supports the shape but not the full machinery. Bevy's `AssetLoader` is a separate loader type with `extensions()` and an async `load` method (`bevy` commit `564eb4fc3383b7b61d871ce1c28318f79459c56c`, `crates/bevy_asset/src/loader.rs:26-52`), custom assets are plain typed values loaded through typed handles (`examples/asset/custom_asset.rs:11-54`), and `LoadContext` lets loaders request dependent assets or additional bytes while recording dependency edges (`crates/bevy_asset/src/loader.rs:365-389`, `568-608`, `670-686`; `crates/bevy_asset/src/loader_builders.rs:222-253`). The useful lessons are typed handles, startup registration, dependency requests, deduplication, and rich path/error context. This engine should not copy Bevy's ECS `App` / `World` resources, reflection/`TypePath` requirements, UUID/weak handles, asset sources, labels, processors, meta files, hot reload, or direct async nested value loads.

## Locked Decisions

| # | Decision | Choice | Rationale |
|---|---|---|---|
| 1 | [amendment] Loading handle wording: replace refcounted submit-and-forget wording with store-backed handle wording | Store-backed wording | Keeps the constitution aligned with plan `0011` and the store-backed generic handle implementation. |
| 2 | Generic asset scope: implement store-backed Handle<T>, BinaryAsset, load::<T>, and custom loader registration in one slice | Full slice | The Kenney example needs the complete custom-loader surface to teach the intended pattern end to end. |
| 3 | Generic Asset marker policy: require explicit impl Asset for custom loaded value types rather than a blanket implementation | Explicit `impl Asset` | Makes custom asset types intentional and improves missing-loader diagnostics. |
| 4 | Generic asset owner API: expose status, borrow, error, and unload through Assets with stale-handle semantics | `Assets` owner methods | Keeps store-backed custom handles consistent with built-in owner-side status/unload APIs. |
| 5 | Loader dependency access: expose fallible dependent asset requests through LoadDeps with normalized virtual paths, not direct filesystem access | Fallible `LoadDeps` requests | Preserves host-owned filesystem boundaries and lets malformed sidecar paths fail the parent loader clearly. |
| 6 | Dependency readiness policy: parent loaders may return child handles without waiting for child completion | Do not wait | Matches out-of-order completion rules and avoids dependency deadlocks in worker and libretro-style pumps. |
| 7 | Loader registry collision policy: choose how duplicate (extension, output type) registrations behave | Reject duplicates | Startup failures are safer than accidental loader replacement for public asset formats. |
| 8 | LoadDeps path API shape: choose typed AssetPath constructors versus explicit string helper methods for parent-relative and root-relative dependency paths | Typed `AssetPath` | Makes parent-relative versus asset-root dependency intent visible at call sites. |
| 9 | Path model scope: choose exact root-relative and parent-relative virtual asset path syntax, while deferring sources, labels, and hot reload | Root plus relative | Covers sidecar metadata like Kenney XML while deferring broader Bevy-style asset-source features. |
| 10 | Kenney XML parser dependency: choose example-local quick-xml with default features disabled versus no XML dependency | Example-local `quick-xml` | Teaches a realistic custom loader without making Kenney XML or XML parsing a framework dependency. |
| 11 | Runtime target scope: wasm-visible custom-loader example while native, mobile, and libretro remain compile seams | Wasm visible, others compile | Provides visible MVP proof while keeping sibling host runners honest as compile seams. |

## Proposed Approach

Implement this as one framework leaf plan. Preserve submit-and-forget loading, deduplication by `(normalized path, asset type)`, out-of-order completions, loader execution off the game thread where hosts support it, and backend-private renderer/audio handles. Do not add raw filesystem access to the game-facing API or loader API. The implementation surface is broad but cohesive around one public extension point; to keep the leaf reviewable, the source split below is mandatory rather than optional.

Step 0: update `spec/constitution.md` §5 so submit-and-forget loading says every `load_*` call returns a store-backed handle synchronously, not a refcounted handle. Update the guide's stale `Arc<RwLock<AssetState<T>>>` / refcounted wording in the same change before code edits.

Use concrete module boundaries rather than appending this whole system to existing files:

- `crates/engine-core/src/loading.rs` or `loading/mod.rs` should remain the public contract façade for `Asset`, `Handle<T>`, `Loader`, `BoxedLoader`, `LoadDeps`, `StreamPayload`, request/completion types, and public errors.
- `crates/engine-core/src/loading/registry.rs` should own type-erased loader registration and dispatch.
- `crates/engine-core/src/loading/path.rs` should own virtual path normalization and parent-relative resolution.
- `crates/engine-core/src/loading/builtin.rs` should own built-in image/audio/font/binary loader adapters.
- `crates/engine-core/src/assets.rs` or `assets/mod.rs` should remain the public `Assets` façade.
- `crates/engine-core/src/assets/requests.rs` should own request ids, request metadata, reservations, and completion routing.
- `crates/engine-core/src/assets/generic.rs` should own generic asset stores and `Handle<T>` state.
- `crates/engine-core/src/assets/binary.rs` should own `BinaryAssetData`, `BinaryAsset`, and `BinaryAssetTaken` behavior.

### 1. Make loader and asset types real

In `crates/engine-core/src/loading.rs`:

- Add an `Asset` marker trait with the constitution-compatible bound `Send + Sync + 'static`. Do not provide a blanket implementation; built-in data types and custom example data should write `impl Asset for MyData {}` so missing-loader diagnostics can name intentional asset types.
- Change `Loader::Output` to `Output: Asset`, matching the guide contract.
- Replace the stub `BoxedLoader` with a type-erased loader that records output `TypeId`, loader name/type name, claimed extensions, and a thread-safe call path.
- Add `DecoderRegistry` or equivalent as a cloneable `Send + Sync` registry used by host load pumps. It should dispatch by `(normalized extension, output TypeId)` and return a typed-erased `LoadedAsset` that `Assets` can downcast and settle.
- Convert built-in decoders into registered loaders where practical: PNG/JPEG image, WAV/OGG/MP3 sound routing, TTF font, and raw binary bytes. JPEG is in the constitutional default-loader list, so enable the `image` crate's JPEG feature and implement JPEG loading in this slice. Keep wasm MP3 URL streaming behavior as a host-side fast path only when registry resolution selected the built-in wasm-streamable MP3 route; a custom registered `.mp3 -> SoundData` loader must not be bypassed by extension-only host logic.
- Keep `StreamPayload = Box<dyn ReadSeek + Send + 'static>` as the loader input. Host runners may buffer browser responses into `Cursor<Vec<u8>>` until range-backed streams are planned.
- Add concrete downcastable error types for registry/path/loading failures: missing loader, duplicate loader registration when rejected by Decision 7, invalid asset path, loader failed with path/type/loader context, stale generic handle, and `BinaryAssetTaken`. Resource states may store display strings for diagnostics, but public fallible APIs should return `anyhow::Error` containing concrete errors where the caller can reasonably handle them.

In `crates/engine-core/src/lib.rs`, re-export the public loader and generic asset types through the same paths currently used by `engine::prelude::*`.

### 2. Add generic store-backed handles

In `crates/engine-core/src/assets/generic.rs` with a `//!` orientation comment:

- Add `pub struct Handle<T: Asset>` as a slim `Copy` key over a generational index plus `PhantomData<T>`. Do not expose raw `thunderdome::Index`; diagnostics may expose `debug_id()` only.
- Add generic asset state equivalent to the built-in states: `Loading`, `Ready(T)`, `Failed(Arc<anyhow::Error>)`, and `Taken` only for raw binary data if that is clearer than a separate binary state. `Installing` is only needed for outputs that route into renderer/audio; pure custom `T` values should become ready during `Assets::prepare`.
- Keep generic handles store-backed and generation-checked. Non-idempotent use of a missing generic handle should produce a downcastable stale-handle error. Extend `HandleKind` or add a generic/custom equivalent if needed for good diagnostics.
- Expose `Assets::status(handle) -> Result<ResourceStatus>`, `Assets::get(handle) -> Result<Option<AssetRead<'_, T>>>`, `Assets::error(handle) -> Result<Option<Arc<anyhow::Error>>>`, and `Assets::unload(handle) -> Result<()>` or equivalently named owner-side methods. `None` from `get` means not ready; stale handles return `Err(StaleHandle)`. `unload` should be idempotent, and later non-idempotent operations on copied handles should report stale handles.
- Implement `BinaryAssetData` and `BinaryAsset` as the built-in raw-byte custom asset. `load_binary(path)` should return `BinaryAsset`, and owner-side `Assets::take_binary(binary)` should move the owned `Vec<u8>` out of the central store into `Cursor<Vec<u8>>` without cloning, mark the entry as taken, release any lock before user code reads the returned stream, and report `BinaryAssetTaken` on later calls.
- Move existing asset/loading/channel tests out of `crates/engine-core/src/tests.rs` into focused modules before adding the new generic-loader tests. Keep `tests.rs` for cross-subsystem smoke tests only, and add reusable fake loaders/completions for registry and dependency tests.

The current `ResourceStores` front door is thread-local. Because `LoadDeps` must return child handles from a worker/load pump, implementation needs one authoritative reservation/request coordinator rather than a second source of truth. Follow the direction already documented in plan `0011`: introduce an internal `AssetReservationRegistry` or equivalent `Send + Sync` front door that can reserve loading placeholders and deduplicate `(path, asset type)` for built-ins and generic assets. The worker-visible registry exposes only reservation, deduplication, and enqueue operations for pure loading state; it must not expose general arena access, renderer/audio sidecars, GPU/audio backend ids, or methods that make `Renderer` / `Audio` `Send` or `Sync`. Any lock should protect only map lookup, placeholder insertion, and request-id association; never hold it while running `Loader::load`, reading streams, sending on channels, parsing XML, downcasting large payloads, routing renderer/audio installs, or calling user code.

### 3. Rework Assets into generic request coordination

In `crates/engine-core/src/assets.rs`:

- Add `Assets::register_loader<L: Loader>(&mut self, loader: L)` and make `register_boxed` install the boxed loader into the registry. Duplicate `(extension, output type)` registrations are rejected, so these registration methods must return `Result<()>` or startup must aggregate registration errors.
- Register built-in loaders during `Assets::new()` or a private default-registration step so existing `load_image`, `load_audio`, and `load_ttf` behavior remains available without game code registration.
- Add `Assets::load<T: Asset>(&mut self, path: &str) -> Handle<T>` and route the built-in shortcuts through the same reservation/request path where possible.
- Add `Assets::load_binary(&mut self, path: &str) -> BinaryAsset` as the raw-byte fallback path for one-off tooling/preload use.
- Change `LoadRequest` from hard-coded `AssetKind` only to carry at least request id, normalized path, output `TypeId`, selected-loader identity/routing class, and enough built-in routing metadata for host-side MP3 URL streaming and diagnostics. Keep the host-facing type hidden from game code.
- Change completion settling to downcast or route by request metadata. Pure custom values become `Ready` in the generic store; image/font/sound outputs continue to enter subsystem-owned install paths and become usable after the existing prepare sequence.
- Preserve existing built-in behavior: sprite creation with pending images, queued sound playback on pending sounds, font/text readiness, out-of-order completions, stale-handle checks, and explicit unload semantics.
- Built-in shortcuts and generic `load::<T>` should share one private normalization/reservation/enqueue helper rather than duplicating the current `load_image` / `load_audio` / `load_ttf` request flow. Completion settling should dispatch through small private helpers such as `settle_image`, `settle_sound`, `settle_font`, and `settle_generic`, not one giant mixed-responsibility match.
- Avoid per-frame scans across all generic assets. `Assets::prepare` should process completed request ids and enqueue only affected installs.
- No loader registry, reservation lock, asset-state lock, decode, install, or completion polling may be reachable from `Audio::fill`; audio loading/install remains in `Assets::prepare` plus `Audio::prepare` only.

### 4. Implement LoadDeps without exposing filesystem access

In `crates/engine-core/src/loading.rs` and `assets.rs`:

- Implement `LoadDeps` as a worker-safe view over the same reservation/dedup/request path used by `Assets`.
- Expose fallible dependency request helpers using typed `AssetPath` constructors. Prefer `deps.load::<T>(AssetPath::relative(path))?`, `deps.load_from_root::<T>(path)?`, `deps.load_image(AssetPath::relative(image_path))?`, and matching built-in helpers so parent-relative versus asset-root intent is visible at call sites.
- Resolve parent-relative paths against the parent asset's directory. For the Kenney XML example, an XML file at `examples/assets/.../spritesheets/spritesheet-characters-default.xml` with `imagePath="spritesheet-characters-default.png"` should enqueue `examples/assets/.../spritesheets/spritesheet-characters-default.png`.
- Define virtual path syntax as asset-root-relative public paths without a leading slash for `Assets::load_*`, explicit parent-relative `LoadDeps` paths for sidecar references, and explicit root helpers for dependency paths that intentionally start at the asset root. Reject empty paths, empty components, `..`, Unix absolute paths, Windows absolute paths such as `C:\...`, UNC paths, URL-like strings, and host-specific separators after normalization unless a later plan deliberately adds asset sources.
- Path validation errors from `LoadDeps` should fail the parent loader immediately because the sidecar metadata is malformed. Missing files, missing child loaders, and child parse failures remain asynchronous failures on the returned child handle.
- Do not make parent loads wait for child loads in this slice. A loader output may store child handles. Pure data dependencies are gated through owner-side status/borrow APIs, while renderer-backed image dependencies can be materialized into pending renderer resources once metadata is ready. This matches the constitution's out-of-order completion rule and Bevy's dependency-handle lesson without copying Bevy's full dependency graph. On libretro's future synchronous pump, child requests discovered by a parent loader must be queued for a later pump turn/frame and must not block recursively inside `Loader::load`.

### 5. Keep host-runner load pumps portable

In `crates/engine-wasm/src/runtime.rs` and `crates/engine-wasm/src/loader.rs`:

- Pass the decoder registry or equivalent into `spawn_load` so fetched bytes are decoded by registered loaders instead of `decode_load_request`'s hard-coded match.
- Preserve the wasm path-backed MP3 streaming special case only for requests whose selected loader/routing metadata identifies the built-in wasm-streamable MP3 route. Do not bypass custom `.mp3 -> SoundData` loaders by checking only extension and output type.
- Continue validating browser asset URLs as workspace-relative virtual paths with no `..` segments.
- Preserve existing WebAudio resource caps and routing behavior: path-backed MP3 should stream through browser media without an `arrayBuffer` fetch, OGG resident encoded decode should still observe pending encoded byte/decode-job/media-install/per-frame completion caps, Blob URLs should be revoked, and `LoadedAsset` routing should not duplicate encoded buffers.

For `engine-native`, `engine-mobile`, and `engine-libretro`, keep this slice honest as compile seams unless Decision 11 selects broader runtime work. Do not pretend visible native/mobile/libretro loading works until those host runners have real load pumps.

### 6. Add the Kenney atlas custom-loader example

Under `examples/`, add a neutral platform example, likely `examples/custom-loader-atlas`, following `examples/README.md`, `examples/STYLE.md`, and `spec/patterns/platform-neutral-examples.md`:

- The example crate imports only `engine::prelude::*` for engine APIs and uses one `Game` implementation.
- Add `[package.metadata.example]` with a `description` that exactly matches the Rust source `//!` summary. Mark wasm support true and include comments for every false host support flag. False flags mean runtime smoke is not available yet; the game logic must remain platform-neutral and compile through existing native/mobile/libretro seams where current example conventions support it.
- Register `KenneyAtlasLoader` through `Game::loaders()` with `BoxedLoader::new(KenneyAtlasLoader)`.
- Split the example by responsibility if the code grows past a tiny single-file example: keep `src/lib.rs` focused on the `Game` flow, put `KenneyAtlasLoader`, `KenneyAtlasData`, `KenneyFrame`, and XML parsing in `src/kenney.rs` or `src/atlas_loader.rs`, and keep any animation helper separate only if frame logic becomes noisy.
- Define `KenneyAtlasData` in the example crate. It should be pure data: the sheet `Image` handle returned by `deps.load_image(...)` plus named frame records such as `KenneyFrame { name: String, rect: AtlasRegionRect }` parsed from `<SubTexture>` entries. The example should include `impl Asset for KenneyAtlasData {}`.
- In `Game::new`, call `ctx.assets.load::<KenneyAtlasData>("examples/assets/kenney-new-platformer-pack/spritesheets/spritesheet-characters-default.xml")` and store the returned `Handle<KenneyAtlasData>`.
- Materialize renderer resources exactly once after the custom XML data is ready, using the returned sheet-image handle even if it is still pending. Use an explicit state such as `materialized: Option<MaterializedAtlas>` or `LoadingAtlas -> Materialized` so copied example code does not recreate `Atlas`, `AtlasRegion`, or sprites every frame. Steady-state animation should index pre-resolved `AtlasRegion` handles, not traverse XML names or recreate region rectangles.
- The example should demonstrate both the custom loader and dependent image load. It should not imply that the framework has first-class Kenney XML support.
- Add `quick-xml` to the example crate (or workspace dependency if that is the repository convention) rather than to `engine-core`, with default features disabled unless implementation proves a default feature is required and portable. The parser must compile on `wasm32-unknown-unknown`, avoid OS filesystem/thread requirements, have acceptable licensing, and not materially bloat non-example engine builds.
- Add unit tests for parsing a small XML string into `KenneyAtlasData` frame data without starting the engine, fetching assets, or creating renderer resources.
- Update `examples/README.md` and `examples/wasm/README.md` if the smoke instructions need another package/path example. Do not add per-example HTML or generated wasm-bindgen output.

### 7. Update specs and backlog

Update `spec/references/game-engine-guide.md` so the implemented API matches current code and avoids stale refcounted text:

- Replace old refcounted `Handle<T>` wording, `Arc<RwLock<AssetState<T>>>` sketches, and per-handle `get()` examples with the store-backed generic handle direction approved in plan `0011` and implemented here.
- Document `Asset`, `Handle<T>`, `BinaryAssetData`, `BinaryAsset`, `Assets::load::<T>`, `Assets::load_binary`, owner-side `Assets` status/borrow/error/unload methods chosen by Decision 4, `Loader`, `BoxedLoader`, `LoadDeps`, `DecoderRegistry`, missing-loader errors, duplicate-registration behavior, path rules, and the composite-asset/helper-materialization pattern.
- Add a short Kenney XML-style example snippet that makes clear the format is game/example-owned, not a framework default.

Update `spec/backlog.md`:

- Mark or narrow `Generic Store-Backed Asset Handles` because this plan consumes generic `Handle<T>`, `BinaryAsset`, and custom loader outputs.
- Narrow `Full Default Loader Coverage` because this plan implements `BinaryAsset`, custom loader registration, generic typed loaders, and JPEG image loading. Preserve only default-loader gaps still outside this plan, such as non-TTF font formats.
- Add or update a deferred loading-infrastructure entry for multi-source asset paths, subasset labels, hot reload, direct async nested value loading, asset processors/meta files, and Bevy-style asset-source routing, because Decision 9 deliberately keeps those out of scope.
- Preserve `Native, Mobile, and Libretro Runtime Host Implementations` if this plan keeps those hosts as compile seams.

Beyond Decision 1's wording amendment, `spec/constitution.md` should not need a semantic amendment if implementation follows the current store-backed custom-handle and loader contract. If implementation discovers that `LoadDeps`, generic storage, or path rules require changing any additional constitutional rule, pause and return to Phase 4 before coding further.

## Child Plans

None. This is a leaf plan.

## Verification

- `cargo fmt --all --check`
- `cargo test -p engine-core`
- `cargo test --workspace`
- `cargo check --workspace`
- `cargo check --workspace --features libretro`
- `cargo check -p engine-native`
- `cargo check -p engine-mobile`
- `cargo check -p engine-libretro`
- `cargo check -p engine`
- `cargo check --target wasm32-unknown-unknown -p engine-core`
- `cargo check --target wasm32-unknown-unknown -p engine`
- `cargo check --target wasm32-unknown-unknown -p engine-wasm`
- `cargo check -p custom-loader-atlas`
- `cargo check --target wasm32-unknown-unknown -p custom-loader-atlas`
- `cargo check -p custom-loader-atlas --features libretro` when the example crate exposes the same libretro feature pattern as existing examples; otherwise record the exact reason this feature check is not applicable.
- If an XML parser dependency is added, verify its license and target support, and run `cargo tree --target wasm32-unknown-unknown -p custom-loader-atlas -i <parser-crate>` to confirm it is example-local and does not enter `engine-core` / non-example engine packages.
- If JPEG is implemented by enabling `image` crate features, run target checks proving the added decoder dependencies compile for wasm and the sibling host compile seams.
- If MP3 routing remains in the refactored registry, run `cargo tree --target wasm32-unknown-unknown -p engine-core -i puremp3` and the same check for `custom-loader-atlas` if it depends on audio transitively; expected result is still that Rust MP3 decode is absent from wasm builds.
- Unit tests for `BoxedLoader::new` preserving output type and loader identity, loader registration, dispatch by `(extension, TypeId)`, duplicate-registration behavior chosen by Decision 7, missing-loader failure, loader error context, extension normalization, and overlapping extensions with different output types.
- Unit tests for concrete error downcasts: missing loader, duplicate registration when rejected, invalid dependency path, stale generic handle, and `BinaryAssetTaken`.
- Unit tests for `Assets::load::<T>` returning a store-backed `Handle<T>`, deduplicating by `(normalized path, T)`, preserving separate handles for the same path with different output types, settling pure custom data to ready, surfacing failed custom loads, owner-side status/borrow/error APIs chosen by Decision 4, owner-side generic unload, and rejecting stale/missing generic handles consistently.
- Unit tests for `BinaryAsset`: arbitrary-extension raw-byte loading, readiness/error behavior, first `take()` moving bytes into a seekable stream without cloning, later `take()` calls returning `BinaryAssetTaken`, and no lock held while reading the returned stream.
- Unit tests for `LoadDeps`: parent-relative path resolution, explicit root-relative dependency paths using the API chosen by Decision 8 and syntax chosen by Decision 9, separator normalization, `./`, rejection of `..`, empty components, Unix absolute paths, Windows absolute paths, UNC paths, URL-like strings, child load deduplication with game-side loads, and out-of-order parent/child completions.
- Unit or integration tests proving a parent loader that enqueues a child does not wait for child completion, including a libretro/synchronous-pump-shaped test where the parent completion arrives before the child and no recursive blocking occurs.
- Unit or stress tests for many concurrent `LoadDeps::load` calls deduplicating the same dependency, with implementation review confirming the reservation lock is not held during parsing, stream reads, channel sends, downcasts, or renderer/audio install routing.
- Regression tests for existing built-in image/audio/font paths: PNG and JPEG image loads, WAV/OGG/MP3 sound load including wasm MP3 URL streaming metadata, TTF font load, pending image sprites, queued pending sound playback, font/text readiness, explicit unload stale-handle behavior, and no duplicate load request for repeated built-in loads.
- Regression/inspection check that `Audio::fill` remains allocation-free with respect to loading: no loader registry, reservation lock, asset-state lock, decode, install, async poll, or completion handling is reachable from the real-time fill path.
- Wasm audio regression checks that path-backed MP3 still streams without an `arrayBuffer` fetch, resident OGG/encoded decode caps remain enforced, media/Blob resources are cleaned up on failure/unload, and no duplicate encoded buffer is retained through `LoadedAsset` routing.
- Inspect `crates/engine-core/src/tests.rs`, `renderer.rs`, `loading.rs`, `assets.rs`, and any new modules to confirm large-file scope stayed cohesive, existing loading tests moved out of the monolith, and new non-trivial files start with `//!` orientation comments. Renderer changes should be limited to existing public atlas/image calls used by the example; new renderer behavior should be a follow-up plan or a cohesive renderer submodule, not appended to `renderer.rs`.
- Inspect `examples/custom-loader-atlas` to confirm it has one `Game` implementation, no host-specific game logic, no direct filesystem calls, no per-example HTML, no generated wasm-bindgen output, example metadata/README entries matching `examples/STYLE.md`, parser tests that do not need a renderer/browser, and a one-shot materialization state that prevents creating atlases/regions every frame.
- Build the custom-loader example into the shared wasm shell:
  - `cargo build --target wasm32-unknown-unknown -p custom-loader-atlas`
  - `wasm-bindgen --target web --out-dir examples/wasm/target --out-name wasm_example target/wasm32-unknown-unknown/debug/custom_loader_atlas.wasm`
  - `python3 -m http.server 3000 --bind 0.0.0.0 --directory .`
- Open `http://localhost:3000/examples/wasm/` and confirm the XML is fetched, the relative `imagePath` sheet dependency is fetched through `LoadDeps`, the same sheet is not fetched twice if also requested by game code, atlas regions materialize once on the game thread, steady-state frame resource counts stay stable, the sprite animates using pre-resolved region handles, and browser console errors clearly report malformed XML, missing image, invalid dependency path, missing loader, or invalid region cases.
- Search `spec/references/game-engine-guide.md`, `spec/constitution.md`, `spec/backlog.md`, `examples/README.md`, and `examples/wasm/README.md` for stale statements such as custom loaders being future work, refcounted generic handles, `Arc<RwLock>`, per-handle `get()`, `register_boxed` as conceptual only, missing `load_binary`, `last registered loader wins`, `JPEG`, `BinaryAsset future`, or Kenney XML implied as a framework default.
