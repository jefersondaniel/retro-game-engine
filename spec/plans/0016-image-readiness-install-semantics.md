---
id: 0016
title: Image Readiness and Install Semantics
layer: framework
locked_decisions:
  - "Image readiness semantics: materialization-safe renderer CPU/resource readiness versus backend-upload draw readiness, and whether completed images install without retained renderer references"
  - "Image install pacing: explicit per-frame count/byte install budget now versus a documented drain-all prototype shortcut with stats and backlog"
  - "Renderer resource creation guidance: keep pending renderer-resource creation as the normal authoring pattern while making image readiness autonomous"
  - "[amendment] Dependency gating wording: replace the constitution's broad child-handle gating rule with kind-specific guidance for pure data versus renderer-backed dependencies"
  - "Public readiness API shape: owner-side Renderer status as authoritative, direct-handle readiness as first-class convenience, or a transitional legacy/convenience path"
---

# Image Readiness and Install Semantics

## Context

Plan `0015` made custom loaders real and added the Kenney TextureAtlas XML example. During browser testing, the example fetched both XML and PNG successfully but rendered a black canvas with no console error. The cause was not missing data: the example waited for the dependent `Image` returned by `LoadDeps::load_image` to become `Ready` before creating the `Atlas`, `AtlasRegion`, or sprite that would reference it. Current code only moves an image from `Installing` to `Ready` when `Renderer::prepare()` sees that image through retained renderer resources, so cautious game code can accidentally wait forever.

This is an architecture issue, not only an example bug. The constitution says `load_*` returns handles synchronously, resources may be created and used in the same frame, and sprite creation works on still-loading handles (`spec/constitution.md` §§2, 5). The guide also describes `Assets::prepare()` settling loads and renderer/audio subsystems owning install via prepare. However, the current image path differs from sound/font: sounds and fonts have explicit pending install queues, while images are installed only by renderer graph demand. The result is an API footgun around the word `Ready`.

Advisory Bevy research supports separating asset-load readiness from render preparation without making game authors wait on GPU/render-world state. In Bevy commit `564eb4fc3383b7b61d871ce1c28318f79459c56c`, `AssetServer::load` returns a handle immediately and `LoadState::Loaded` means the CPU asset has been added to `Assets` (`crates/bevy_asset/src/server/mod.rs:320-363`, `2246-2262`). Image loading decodes bytes into CPU `Image` (`crates/bevy_image/src/image_loader.rs:189-240`; `crates/bevy_image/src/image.rs:1555-1610`), while GPU preparation is a separate render-world `RenderAsset` step (`crates/bevy_render/src/render_asset.rs:40-47`; `crates/bevy_render/src/texture/gpu_image.rs:62-180`). Missing GPU resources are retried/skipped by render systems, not exposed as a normal gameplay precondition (`crates/bevy_render/src/render_resource/bind_group.rs:90-103`). Macroquad/miniquad provide a useful contrast: `load_texture().await` returns a GPU texture, but that couples readiness to a graphics context and does not fit this engine's loader/renderer separation.

Relevant local anchors are `spec/constitution.md` §§2, 5, 6, and 8; guide loading/resource sections around submit-and-forget handles, `LoadDeps`, image/font/sound install, host prepare ordering, atlas-region pending behavior, and custom-loader materialization; plan `0015` locked decision 6 on parent loaders not waiting for child completion; `spec/patterns/split-large-source-files.md`; `spec/patterns/platform-neutral-examples.md`; `spec/patterns/readable-game-facing-api.md`; `examples/README.md`; `examples/STYLE.md`; and the current code in `crates/engine-core/src/assets.rs`, `assets/request.rs`, `image.rs`, and `renderer.rs`.

## Locked Decisions

| # | Decision | Choice | Rationale |
|---|---|---|---|
| 1 | Image readiness semantics: materialization-safe renderer CPU/resource readiness versus backend-upload draw readiness, and whether completed images install without retained renderer references | Materialization-safe readiness with autonomous install | Readiness should unblock renderer-resource materialization without pretending backend texture upload has already happened. |
| 2 | Image install pacing: explicit per-frame count/byte install budget now versus a documented drain-all prototype shortcut with stats and backlog | Drain-all prototype shortcut with stats/backlog | This fixes the readiness footgun now while making the frame-spike risk visible and tracked for a focused budgeting follow-up. |
| 3 | Renderer resource creation guidance: keep pending renderer-resource creation as the normal authoring pattern while making image readiness autonomous | Pending renderer resources are the normal pattern | Examples should teach creating atlas/regions/sprites from pending image handles after metadata is ready. |
| 4 | [amendment] Dependency gating wording: replace the constitution's broad child-handle gating rule with kind-specific guidance for pure data versus renderer-backed dependencies | Kind-specific dependency guidance | Pure data dependencies and renderer-backed image dependencies have different safe authoring patterns. |
| 5 | Public readiness API shape: owner-side Renderer status as authoritative, direct-handle readiness as first-class convenience, or a transitional legacy/convenience path | Owner-side `Renderer` status is authoritative | Store-backed handles should be queried through their owner to keep stale/owner-scoped behavior consistent. |

## Proposed Approach

Implement this as one framework leaf plan. Image handles are usable immediately, decoded image payloads are routed through host-owned prepare, and materialization-safe image readiness does not depend on already having a sprite/atlas/mesh reference. Readiness means the image payload has been decoded, accepted by renderer-owned CPU/resource state, and is safe for renderer resources to resolve. Backend texture residency remains lazy and is not a game-facing readiness precondition. Do not expose game-facing install or prepare methods. Do not make loaders or `LoadDeps` wait for child image readiness, and do not let `Assets` own backend-native GPU resources.

Step 0 after gating: update `spec/constitution.md` §5. Replace or narrow the current sentence “Parent loaders store child handles via `LoadDeps::load`; game code gates on every required handle” with kind-specific guidance: pure data dependencies can be gated through `Assets::status/get/error`, while renderer-backed image dependencies that support pending creation should be materialized as pending renderer resources instead of being waited on first. Update matching guide language in the same change.

Apply `spec/patterns/split-large-source-files.md`. `crates/engine-core/src/renderer.rs` is already above 1,600 lines and mixes image/font status, atlas readiness, retained items, prepare, extraction, and cleanup. Add a focused renderer install/prepare submodule such as `crates/engine-core/src/renderer/install.rs`, with a `//!` orientation comment. Move or introduce the image/font install helpers and atlas-region readiness validation helpers used by prepare in that module, so `renderer.rs` delegates to named private helpers instead of growing another inline install subsystem.

Recommended code changes:

- In `crates/engine-core/src/assets/request.rs`, add a pending image readiness-change path beside the existing sound/font pending install queues. This can be separate `pending_image_installs` and `pending_image_failures` queues, or a tiny private enum such as `PendingImageReadiness { Install(Image), Failed(Image) }`. The queue stores only affected `Image` handles whose decoded payload completed or failed; it must not scan all images every frame. Keep the pending queues explicit unless the implementation naturally benefits from a small private `PendingInstalls` struct.
- In `crates/engine-core/src/assets.rs`, change `settle_image` so it sets `ImageState::Installing(data)` and pushes that `Image` into the pending image install queue.
- In `Assets::settle_failed`, after setting an image failed, enqueue that image as a renderer-facing readiness change so dependent atlas regions can fail without relying on broad renderer scans.
- Extend the internal `Assets::prepare_renderer(&mut Renderer)` path so it drains pending image installs/failures before or alongside font installs. This method is host-runner-facing and already hidden from game code. Host runners must keep the existing deterministic sequence with image install inserted into it: load request drain -> `Assets::prepare` -> `Assets::prepare_renderer` -> `Assets::prepare_audio` -> `Renderer::prepare` -> `Audio::prepare` -> `HostAdapter::frame`, including future native/mobile/libretro runners and libretro's synchronous `retro_run` pump.
- Add private `Image::take_installing() -> Option<ImageData>`, `Image::set_ready(ImageData)`, and failure-setting helpers matching the clearer `Font`/`Sound` install pattern. In `Assets::prepare_renderer`, drain pending image handles, take the installing payload, then call `Renderer::install_image(image, data) -> Result<()>`. `Renderer::install_image` lives in the renderer install module, validates portable renderer constraints such as maximum texture size, owns future backend/GPU sidecar setup, and sets the image ready or failed. The helper must not require the image to be referenced by a sprite, mesh, atlas, or atlas region.
- Avoid duplicate full pixel residency during image install. Prefer shared backing storage for `ImageData` and `ImageSnapshot`, or otherwise prove install does not clone large pixel buffers into two independently owned allocations. Unload/destroy paths must release CPU mirrors and any future backend sidecars.
- Make image installation/failure and atlas-region validation pending/dirty-list driven. Installing or failing one image should validate only atlas regions depending on that image, via a helper such as `Renderer::validate_atlas_regions_for_image(image)` or a resource-store query/reverse index. `Renderer::prepare()` must no longer rely on retained sprite/mesh/all-atlas-region scans to finish image installation or propagate source-image failures; if any broad retained-resource scan remains temporarily for unrelated validation, record it as residual risk and add a follow-up backlog item.
- Keep WebGL texture upload lazy at render-batch time. Document that image readiness is materialization-safe renderer CPU/resource readiness, not proof that first draw is upload-free. Late WebGL/context-loss/out-of-memory upload failures remain render/host diagnostics unless a future GPU residency/install budget adds a richer error path.
- Drain all queued image installs/failures in this slice as a prototype shortcut. Make the frame-spike risk explicit in docs or plan status, record installed image count/bytes through a trace/stat or comparable inspection point, and add a concrete backlog entry for install/upload budgeting.
- Preserve `LoadDeps` semantics from plan `0015`: parent custom assets become ready when their own bytes parse successfully; returned child handles complete independently and may complete before or after the parent. Do not add an asset dependency graph in this plan.
- Update `examples/custom-loader-atlas/src/lib.rs` so the example explicitly teaches the safe pattern: once XML metadata is ready, create atlas/regions/sprite immediately from the pending image handle; do not wait for image readiness before creating renderer resources. Add a short comment near the materialization code. Keep the example as one neutral `Game` implementation using only `engine::prelude::*` and public APIs.
- Add a small late-error check in the example after materialization: if any selected `AtlasRegion` becomes failed, surface `region.error()` with context instead of leaving a black canvas.
- Update `spec/references/game-engine-guide.md` around loading, image readiness, host prepare order, atlas-region pending behavior, and Appendix A examples. Also update `LoadDeps` dependency guidance by kind: pure custom/data dependencies can be gated through `Assets::status/get/error`; renderer-backed image dependencies should usually be turned into pending renderer resources; audio dependencies may be queued or preloaded depending on game mode. Replace stale wording with a concrete pattern like:

```rust
if self.materialized.is_none() {
    if let Some(atlas_data) = ctx.assets.get(self.kenney_atlas)? {
        // The XML/custom asset is ready. Do not wait for the sheet image to be ready.
        // Renderer resources accept pending image handles and become drawable later.
        let atlas = ctx.renderer.create_atlas(atlas_data.sheet)?;
        let idle = ctx.renderer.atlas_region(&atlas, atlas_data.frame("idle")?.rect)?;
        let sprite = ctx.renderer.create_sprite(
            SpriteSource::AtlasRegion(idle),
            SpriteInit::new(self.layer),
        )?;
        self.materialized = Some(MaterializedAtlas { atlas, idle, sprite });
    }
}
```

- Owner-side `Renderer` queries are the authoritative public API, aligned with the store-backed direction from plan `0011`: teach `ctx.renderer.image_status(image)?`, `ctx.renderer.image_error(image)?`, and `ctx.renderer.image_dimensions(image)?` as the normal readiness/query surface. Keep direct `Image::*` readiness only as deprecated or transitional convenience, or remove it in this slice if implementation proves small.
- Update plan `0015` only if necessary to remove stale wording that says the Kenney example waits for the sheet image to become ready before materialization.
- Add or update a backlog entry for future install budgeting / GPU upload pacing if Decision 2 chooses the drain-all prototype shortcut, and for texture residency/upload pacing if lazy GPU upload remains. The backlog entry should mention per-frame count/byte budgets, texture residency tracking, stats/trace points, and context-reset rebuild pacing.
- Put new image readiness / install semantics tests in a focused module such as `crates/engine-core/src/image_readiness_tests.rs` or `assets_renderer_tests.rs`, with a `//!` orientation comment, and wire it from `lib.rs` under `#[cfg(test)]`. Do not append this full suite to the broad `tests.rs`.

Do not do these in this plan:

- Do not expose `assets.install_image`, `renderer.prepare_image`, or similar game-facing install calls.
- Do not let `Assets` store backend-native GL/WebGL/native texture objects.
- Do not make `Renderer` or `Audio` `Send` / `Sync`.
- Do not make parent custom asset readiness include child dependency readiness.
- Do not add Bevy-style asset sources, labels, processors, hot reload, or recursive dependency state.
- Do not introduce a full GPU upload budget or GPU residency tracker unless Decision 1 or 2 selects that broader implementation now.

## Child Plans

None. This is a leaf plan.

## Verification

- `cargo fmt --all --check`
- `cargo test -p engine-core`
- `cargo test --workspace`
- `cargo check --workspace`
- `cargo check --workspace --features libretro`
- `cargo check --target wasm32-unknown-unknown -p engine-core`
- `cargo check --target wasm32-unknown-unknown -p engine`
- `cargo check --target wasm32-unknown-unknown -p engine-wasm`
- `cargo check --target wasm32-unknown-unknown -p custom-loader-atlas`
- `cargo check -p engine-native`
- `cargo check -p engine-mobile`
- `cargo check -p engine-libretro`
- `cargo check -p custom-loader-atlas --features libretro`
- Unit test: image load completion followed by `Assets::prepare()` and host `prepare_renderer` makes `ctx.renderer.image_status(image)?` ready even when no sprite, mesh, atlas, or atlas region references the image, unless Decision 5 chooses first-class direct-handle readiness and updates this assertion deliberately.
- Unit test: repeated image completions/failures enqueue only affected image handles and do not require scanning every image each frame.
- Unit test: pending sprite/mesh/atlas-region creation still works when the image is not ready at creation time.
- Unit test: atlas regions created from a pending image validate after the source image becomes ready or failed.
- Unit test: `LoadDeps::load_image` child image can become ready after parent custom data without requiring the parent example to create a renderer reference first.
- Regression test: the old incorrect sequence (`if image_status_ready { create sprite }`) no longer deadlocks after the host prepare sequence because the image becomes ready autonomously.
- Regression test: parent custom asset readiness still does not wait for child image completion.
- Regression test: no `Renderer`, `Audio`, WebGL/native GPU handle, or backend-native object crosses into `Loader`, `LoadDeps`, `LoadedAsset`, `ImageData`, or `Assets` state.
- Regression test or code inspection: `Assets::prepare_renderer` drains a pending image queue and does not scan all resource-store images every frame.
- Regression test or code inspection: `Renderer::prepare()` no longer relies on retained sprite/mesh/all-atlas-region scans to finish image installation or propagate source-image failures, and installing/failing one image validates only atlas regions depending on that image.
- Unit test or inspection: installing a large image does not clone full pixel bytes into two independently owned buffers, and unload/drop releases retained image storage.
- Stress test many completed images and record installed image count/bytes through a trace/stat or comparable inspection point.
- If lazy GPU upload remains, add a smoke/stress check using render stats or trace points for many newly ready images to record texture uploads/uploaded bytes even if upload is not yet bounded.
- Inspect/update host-runner sequence docs and wasm runtime order so load request drain -> `Assets::prepare` -> `Assets::prepare_renderer` -> `Assets::prepare_audio` -> `Renderer::prepare` -> `Audio::prepare` runs before `HostAdapter::frame`; note native/mobile/libretro compile seams until real runners exist.
- Rebuild the custom-loader example for wasm: `cargo build --target wasm32-unknown-unknown -p custom-loader-atlas` and `wasm-bindgen --target web --out-dir examples/wasm/target --out-name wasm_example target/wasm32-unknown-unknown/debug/custom_loader_atlas.wasm`.
- Browser smoke: open the wasm shell, confirm the XML and PNG fetch, confirm the Kenney character appears and animates, and confirm no black canvas when the example materializes renderer resources before image status is ready.
- Browser negative smoke or unit-equivalent check: missing image, malformed XML, and invalid atlas region errors surface in console/host effects instead of silently rendering only the clear color.
- Inspect `spec/constitution.md`, `spec/references/game-engine-guide.md`, `spec/plans/0015-custom-loaders-and-kenney-atlas-example.md`, and `spec/backlog.md` for stale statements or missing deferred entries around renderer-backed dependency gating, image install pacing, lazy GPU upload, and public readiness APIs.
