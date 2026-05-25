---
id: 0002
title: Bouncing Sprite Asset & Renderer Slice
layer: framework
locked_decisions:
  - "Iteration scope: asset-backed bouncing sprite with initial rendering server"
  - "Example asset source: one Kenney CC0 sprite committed with attribution"
  - "Initial asset loading floor: constitution-shaped load channels with PNG exercised first"
  - "Initial renderer server API slice: guide-aligned retained images, layers, and sprites only"
  - "Wasm rendering floor: WebGL1-compatible textured sprite path"
  - "Runtime target scope: wasm-visible proof while sibling host runners remain compile-only"
---

# Bouncing Sprite Asset & Renderer Slice

## Context

Plan `0001-html5-bootstrap` proved that one portable `Game` implementation can drive a browser canvas through the public `engine::run!` contract, but the renderer still only clears a color and `Assets` is an inert placeholder. The next visible milestone is a small platform-neutral example where a real PNG sprite is loaded as an asset, installed into the renderer, retained as a sprite item, and bounced around the viewport by game code.

This plan is anchored in the `Game`/`FrameContext` contract in `spec/references/game-engine-guide.md` §1, the submit-and-forget asset loading model in guide §1 "Loading: Submit-and-Forget" and §6 "Assets", the retained renderer model in guide §3.1-§3.5 and §3.8, the selected renderer signatures in guide §6 "Renderer", and the platform-neutral example rule in `spec/patterns/platform-neutral-examples.md`. It preserves the constitution's retained-mode renderer, refcounted asset handles, ID-based runtime items, typed sprite mutations, singleton viewport, and platform-independence requirements.

## Locked Decisions

| # | Decision | Choice | Rationale |
|---|---|---|---|
| 1 | Iteration scope: asset-backed bouncing sprite with initial rendering server | Bouncing sprite slice | Demonstrates real asset loading and retained sprite rendering without pulling in unrelated renderer, audio, or host-runner work. |
| 2 | Example asset source: one Kenney CC0 sprite committed with attribution | Kenney CC0 sprite | Satisfies the requested downloaded sprite while keeping licensing simple and source-controlled attribution clear. |
| 3 | Initial asset loading floor: constitution-shaped load channels with PNG exercised first | LoadChannels plus PNG | Starts the real host-owned loading seam and PNG path without adding wasm-only shortcuts or every future default loader at once. |
| 4 | Initial renderer server API slice: guide-aligned retained images, layers, and sprites only | Guide sprite subset | Implements the already-documented retained sprite vocabulary while deferring atlases, palettes, meshes, text, and advanced transforms. |
| 5 | Wasm rendering floor: WebGL1-compatible textured sprite path | WebGL1 subset | Preserves the portable GL-family direction from plan 0001 and leaves room for GLES2-style native/mobile/libretro backends. |
| 6 | Runtime target scope: wasm-visible proof while sibling host runners remain compile-only | Wasm visible, others compile | Continues the early bootstrap approach: public framework API stays host-neutral while only wasm produces visible runtime output in this leaf. |

## Proposed Approach

Extend the framework with the smallest end-to-end path that demonstrates the intended architecture without filling in every future subsystem.

In `crates/engine-core`:

- Replace placeholder `Assets` with the first constitution-shaped loading seam rather than a wasm-only shortcut: `Assets::load_channels()` returns `Some(LoadChannels { requests, completions })` exactly once, `load_image(path) -> Image` enqueues through the request channel on a cache miss, and `Assets::prepare()` settles completed loads between frames.
- Add the minimal `Loader`/decoder infrastructure needed for the default PNG path, aligned with the guide's `fn load(stream, deps) -> anyhow::Result<Self::Output>` plus `extensions()` shape. This plan exercises PNG only, but it must not introduce an API that conflicts with the later generic `load::<T>`, audio, font, binary, JPEG, WAV, or OGG coverage promised by the constitution.
- Decode PNG bytes through the Rust `image` crate into `ImageData::Rgba8 { width, height, pixels }`. Validate dimensions and buffer length at decode/creation boundaries.
- Deduplicate image loads by `(path, asset type)`, return refcounted `Image` clones synchronously, and represent loading/ready/failed states without exposing backend-native handles.
- Route completed image payloads into `Renderer::prepare()`, which installs or marks image handles ready for rendering. Game code never calls completion or install methods directly.
- Introduce the first renderer-server vocabulary by implementing the guide-aligned subset: `Image`, `ImageData`, `LayerId`, `ItemId`, `LayerConfig`, `SpriteSource::Image`, `SpriteInit`, and `SpriteMutation`.
- Implement retained storage for layers and sprite items, including deterministic ordering by `(layer.priority, sprite.z, insertion_order)`.
- Implement `create_layer`, `create_sprite`, `update_sprite`, `destroy_layer`, and `destroy_item` with ID-based stale-handle checks, idempotent destruction where promised by the guide, and cascading layer destruction.
- Keep `create_image` for synchronous in-memory image construction, but make the bouncing-sprite example use `ctx.assets.load_image` so the asset path is exercised.
- Store enough CPU-side `ImageData` and sprite/layer mirrors for uploaded textures to be recreated after a future graphics reset; backend-native texture IDs stay in host/backend sidecars, not in framework payload values.
- Keep atlases, indexed images, palette variants, meshes, text, clipping, blend-mode variations, and graphics-reset rebuild internals out of scope unless a tiny CPU mirror is needed to keep the API honest.

In `crates/engine-wasm`:

- Wire the `LoadChannels` pair once at startup. The wasm host uses browser `fetch` only as the byte source behind the same `LoadRequest`/decoder/`CompletedLoad` path future hosts will use; it must not call a wasm-only completion API on `Assets`.
- Serve the shared wasm shell from the workspace root for examples that fetch committed assets. The wasm host maps engine logical asset paths such as `examples/bouncing-sprite/assets/<sprite>.png` to origin-root-relative browser URLs such as `/examples/bouncing-sprite/assets/<sprite>.png` after rejecting absolute URLs and `..` traversal; it must not rely on the browser resolving fetches relative to `/examples/wasm/`.
- Add WebGL texture upload for ready `ImageData::Rgba8` handles, with CPU-side image data remaining in framework-owned mirrors.
- Add a WebGL1-compatible textured quad program that also runs on WebGL2 through the shared subset chosen in plan `0001`.
- Keep the GL floor compatible with WebGL1/GLES2: shader precision qualifiers, no VAO requirement, no mipmaps for non-power-of-two textures, `CLAMP_TO_EDGE`, non-mipmap min filters, explicit `UNPACK_ALIGNMENT`, and an intentional alpha/blending choice.
- Render retained sprite items after the clear pass, sorted by layer priority, item z, and insertion order.
- Preserve all browser/WebGL/WebAssembly types inside `engine-wasm`.

In `examples/`:

- Add a platform-neutral `examples/bouncing-sprite` crate that imports only `engine::prelude::*` and calls `engine::run!(BouncingSprite)`.
- Download one small sprite from a Kenney CC0 asset pack, commit it under `examples/bouncing-sprite/assets/`, and add adjacent attribution/license notes with the Kenney pack URL, file name, and CC0/public-domain license statement.
- In the example, call `ctx.assets.load_image("examples/bouncing-sprite/assets/<sprite>.png")`, create a world layer and sprite once, then update its position each frame using `ctx.dt` so it bounces inside `GameConfig::internal_resolution`.
- Add `[package.metadata.example]` with a matching `//!` one-line source summary, per-host support flags, and comments explaining false flags while native/mobile/libretro remain compile-only.
- Update `examples/README.md` with the new example and wasm smoke-test command.
- Continue using the shared `examples/wasm/` shell; do not add per-example HTML or generated wasm-bindgen output.

For host scope, this plan is an explicit continuation of plan `0001`'s early bootstrap shape: the public API and framework data structures must be host-neutral and compile across native, mobile, wasm, and libretro, but only the wasm host runner is expected to produce runtime sprite output in this leaf. Native/mobile/libretro must continue to fail honestly or expose placeholder exports rather than pretending to load/render assets.

Out of scope:

- Keyboard/gamepad/touch input.
- Audio, font loading, text rendering, binary assets, custom loader registration, and archive formats.
- Atlases, batching beyond the one textured-quad path, palette/indexed sprite support, meshes, clipping, cameras, and helper coordinate systems.
- Runnable native/mobile/libretro host implementations.
- A docs/gallery generator.

## Child Plans

None. This is a leaf plan.

## Verification

- `cargo fmt --all --check`
- `cargo test --workspace`
- `cargo check --workspace`
- `cargo check -p engine-native`
- `cargo check -p engine-mobile`
- `cargo check -p engine-libretro`
- `cargo check --target wasm32-unknown-unknown -p engine-wasm`
- `cargo check --target wasm32-unknown-unknown -p bouncing-sprite`
- `cargo check --workspace --features libretro`
- Unit tests for image-load deduplication by `(path, asset type)`, one-shot `load_channels()`, missing/invalid PNG failure state, retained sprite ordering by `(layer.priority, item.z, insertion_order)`, idempotent layer/item destruction, cascading layer destruction, and stale-ID errors for non-idempotent operations.
- A renderer or wasm smoke path proving a sprite created from a still-loading image renders nothing until the image becomes ready, then appears without game-side recreation.
- Build the platform-neutral example into the shared wasm shell:
  - `cargo build --target wasm32-unknown-unknown -p bouncing-sprite`
  - `wasm-bindgen --target web --out-dir examples/wasm/target --out-name wasm_example target/wasm32-unknown-unknown/debug/bouncing_sprite.wasm`
  - `python3 -m http.server 3000 --bind 0.0.0.0 --directory .`
- Open `http://localhost:3000/examples/wasm/` and confirm the canvas clears, the downloaded sprite is requested from `/examples/bouncing-sprite/assets/<sprite>.png`, the sprite appears after loading, and it bounces inside the viewport without console errors.
- Inspect the example crate metadata, source `//!` summary, committed asset attribution/license file, and `.gitignore` handling to confirm generated wasm-bindgen files remain ignored.
