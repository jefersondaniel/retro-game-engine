---
id: 0010
title: Refactor Readable Game-Facing APIs
layer: framework
locked_decisions:
  - "Math API direction: should the engine add `glam` as a public dependency and use direct selected `glam` vector constructors/types in the game-facing API and prelude instead of engine-owned math wrappers?"
  - "Migration scope: should this prototype replace tuple-heavy public APIs now instead of preserving broad tuple compatibility shims?"
  - "Ergonomic construction scope: should init, mutation, options, and playback parameter types gain chainable builder-style methods with named required fields and unit-revealing methods as the primary authoring surface?"
  - "Sprite flip API: should horizontal/vertical flip become first-class public intent with Godot-style `flip_h` / `flip_v` boolean state while preserving the existing negative-scale transform semantics internally?"
  - "Refactor breadth: should this leaf include renderer, text, input pointer snapshots, viewport/game resolution, transform, examples, guide updates, and prelude cleanup while deferring only host-runner/test-only API cleanup that is not prelude-visible?"
  - "Spec decision surface: should the readable game-facing API direction be promoted into the guide as a standing public-API rule without amending the constitution in this slice?"
---

# Refactor Readable Game-Facing APIs

## Context

The current framework API is functionally coherent but increasingly teaches game authors to write tuple plumbing and mutable setup blocks instead of readable game code. `spec/patterns/readable-game-facing-api.md` records the recurring lesson: public and example-facing APIs should use named domain/math types, direct intent-revealing methods, clear defaults, and builder-style initialization for multi-field values. The pattern explicitly calls out the current `SpriteInit` examples, tuple positions/origins/scales, and generic non-uniform scale calls for ordinary flips.

This plan is a framework-layer ergonomics refactor that updates code and specs to match that direction before more examples copy the rough API shape. It is anchored in the single `Game` contract and platform-independence rules in constitution §§2 and 8, the retained renderer and typed mutation rules in constitution §6, guide §3.2 typed mutations, guide §3.4 sprite construction, guide §3.5 viewport/coordinates, guide §3.8 layer transforms, guide §3.10 text, guide §3.11 audio playback params, `spec/patterns/readable-game-facing-api.md`, `spec/patterns/split-large-source-files.md`, and `spec/patterns/platform-neutral-examples.md`. It preserves the prototype rule that clean public API changes are acceptable when no shipped external compatibility constraint exists.

Exploration found the highest-friction API surfaces in `crates/engine-core/src/game.rs`, `renderer.rs`, `text.rs`, `transform.rs`, and `input.rs`: `GameConfig::internal_resolution`, `ViewportConfig::size`, pointer positions/deltas, `Transform2D` constructors and point transforms, `SpriteInit`, `SpriteMutation`, `TextInit`, `TextMutation`, `RenderQuad` positions, and examples under `examples/`. Advisory engine references support the refactor: Bevy commit `3cc7161f5f133cecb8886351691592bc31dfad6f` re-exports `glam` through `bevy_math` (`crates/bevy_math/src/lib.rs:70-103`) and uses `Vec2` in sprite/window APIs; macroquad commit `44afa9d199b22d1dd58fc3a287977a695b61680e` re-exports `glam` in `src/math.rs:1-5`, keeps semantic `Color` in `src/color.rs`, and uses `DrawTextureParams { dest_size: Option<Vec2>, source: Option<Rect>, rotation, flip_x, flip_y, pivot }` in `src/texture.rs:478-502`; Godot commit `fa6cad2` exposes explicit `flip_h` / `flip_v` sprite properties in `scene/2d/sprite_2d.{h,cpp}` while keeping generic node transforms separate.

## Locked Decisions

| # | Decision | Choice | Rationale |
|---|---|---|---|
| 1 | Math API direction: should the engine add `glam` as a public dependency and use direct selected `glam` vector constructors/types in the game-facing API and prelude instead of engine-owned math wrappers? | Direct `glam` | Uses familiar Rust game-math types directly while keeping the exported surface limited to portable 2D symbols. |
| 2 | Migration scope: should this prototype replace tuple-heavy public APIs now instead of preserving broad tuple compatibility shims? | Replace now | This prototype has no shipped external compatibility constraint, so a clean public API is worth the direct break. |
| 3 | Ergonomic construction scope: should init, mutation, options, and playback parameter types gain chainable builder-style methods with named required fields and unit-revealing methods as the primary authoring surface? | Builders primary | Builder-style calls make examples read like game intent and avoid repeated mutable setup blocks. |
| 4 | Sprite flip API: should horizontal/vertical flip become first-class public intent with Godot-style `flip_h` / `flip_v` boolean fields/state while preserving the existing negative-scale transform semantics internally? | Godot-style `flip_h` / `flip_v` | Explicit boolean flip fields/state match a mature 2D API precedent and are clearer than teaching negative scale for facing. |
| 5 | Refactor breadth: should this leaf include renderer, text, input pointer snapshots, viewport/game resolution, transform, examples, guide updates, and prelude cleanup while deferring only host-runner/test-only API cleanup that is not prelude-visible? | Broad leaf | One coordinated pass prevents examples, guide snippets, and prelude exports from drifting across multiple API styles. |
| 6 | Spec decision surface: should the readable game-facing API direction be promoted into the guide as a standing public-API rule without amending the constitution in this slice? | Guide rule | The direction should guide API design without making a constitutional amendment for this first ergonomics pass. |

## Proposed Approach

Implement this as one leaf plan. Keep the `Game` trait, `engine::run!`, retained renderer model, typed `update_sprite` / `update_text` mutation boundary, singleton viewport rule, draw-order tuple, direct-call audio model, and host-runner seams intact. The refactor changes how game authors spell common values and updates, not the framework lifecycle or backend ownership model.

Add `glam` to `[workspace.dependencies]` and `crates/engine-core` if the dependency decision is approved. Use an explicit portable dependency line such as `glam = { version = "0.30", default-features = false, features = ["std", "scalar-math"] }`, matching the current `std` framework contract without requiring wasm SIMD, native CPU-specific target features, or future `no_std` support. Do not enable `serde`, `mint`, `bytemuck`, `rand`, `fast-math`, `glam-assert`, or `debug-glam-assert` unless a later plan justifies them. This plan does not introduce or promise `no_std`; `engine-core` already relies on `std` collections, synchronization, loading streams, and timing seams.

Use direct selected `glam` types in public signatures if the math decision is approved. Re-export the same selected game-facing math symbols through both the `engine-core` crate root and `engine::prelude`: at minimum `Vec2`, `UVec2`, `vec2`, and `uvec2`; add `IVec2` / `ivec2` only if implementation needs signed integer points. Do not expose `glam::*`, the entire Bevy math stack, quaternions, 3D transforms, or scene-graph concepts. Keep `Color` as an engine-owned semantic type, following macroquad's precedent, rather than replacing color with `Vec4`.

Prefer changing the public API directly over compatibility layers. This is a prototype with no persisted data or shipped external users, and the existing examples live in the same workspace. Remove or replace tuple-heavy public fields and setter signatures where they are part of game-facing authoring. Preserve narrow internal conversion helpers only where host-runner code, `engine-gl`, or tests need to bridge to backend APIs that remain tuple/scalar-based during the same implementation step. Host runners and `engine-gl` may convert `Vec2` / `UVec2` to backend tuples or scalar arrays internally, but those backend shapes must not leak into game-facing APIs or examples. Do not add duplicate `position_xy`, `set_position_xy`, or blanket tuple `Into` overloads unless review finds a concrete migration blocker.

Migrate core game-facing 2D values to named math types:

- `GameConfig::internal_resolution` becomes direct `UVec2` if the math decision approves direct `glam` types.
- `ViewportConfig::size` becomes `UVec2`.
- `PointerInputSnapshot::position() -> Option<Vec2>` and `delta() -> Vec2`; its constructor accepts the same named types unless it is made crate-private.
- `Transform2D::translation(Vec2)`, `Transform2D::scale(Vec2)`, `Transform2D::scale_uniform(f32)`, and `Transform2D::transform_point(Vec2) -> Vec2` replace scalar-pair/tuple point APIs. Keep the approved y-down screen radians and `parent * child` composition from plan `0009`.
- `SpriteInit` and `SpriteMutation` use `Vec2` for position, scale, and origin.
- `TextInit` and `TextMutation` use `Vec2` for position; `TextOptions::max_width` remains an `Option<f32>` because it is a one-dimensional layout constraint.
- Backend-facing `RenderQuad.positions` and text extraction helpers may use `Vec2` if it simplifies the API and host code, but that is not a new game-facing rendering feature. `RenderQuad` remains backend-neutral plain Rust data; GL expansion reads `Vec2.x` / `Vec2.y` into the existing dynamic vertex stream without relying on `glam` memory layout for unsafe uploads, adding GPU-side transform state, changing batch keys, requiring instancing, or requiring WebGL2/GLES3. Keep backend handles and browser/WebGL types out of `engine-core`.

Keep source-pixel rectangles semantic. `AtlasRegionRect` carries validation and source-image pixel meaning, so do not blindly replace it with a generic float rect. Add convenience constructors or accessors using `UVec2` only if doing so improves atlas example readability without weakening zero-size/bounds validation. Leave packing atlas formats and external spritesheet metadata out of scope.

Make builder-style construction the primary authoring surface for multi-field game-facing values. Shape examples around value-returning chainable methods such as:

```rust
let sprite = SpriteInit::new(world_layer)
    .position(vec2(420.0, 185.0))
    .origin(vec2(9.0, 9.0))
    .scale(vec2(1.5, 0.75))
    .z(10);

let text = TextInit::new(font, hud_layer)
    .text("Score: 999")
    .font_size_px(24)
    .position(vec2(24.0, 24.0))
    .color(Color::WHITE)
    .options(TextOptions::default().align(TextAlign::Left));
```

Also provide uniform-scale helpers so common resizing does not require repeated vector components: `SpriteInit::scale_uniform(f32)`, `SpriteMutation::scale_uniform(f32)`, and `Transform2D::scale_uniform(f32)`.

Apply the same pattern to mutation and parameter types without changing the typed mutation boundary. `SpriteMutation::new().position(...).rotation(...).scale_uniform(...).color_mod(...)`, `TextMutation::new().text(...).color(...)`, `TextOptions::default().align(...).max_width(...).snap(...).filter(...)`, and `PlayParams::default().volume(...).pan(...).group(...).looped()` should read as intent. Builder methods should be simple value setters that consume/return `Self` or mutate `&mut Self`, move owned payloads instead of cloning where possible, remain allocation-free except for intentional `String` ownership, and never touch backend/audio/renderer state. Keep in-place setter methods only if the migration-scope decision preserves them deliberately; otherwise prefer value-returning builders so examples avoid `let mut m` blocks for single updates.

Add direct sprite flip intent with Godot-style `flip_h` / `flip_v` boolean fields/state. `SpriteInit` should include `flip_h: bool` and `flip_v: bool` in its initialization state, with matching builder methods such as `SpriteInit::new(layer).flip_h(true)` and `SpriteInit::new(layer).flip_v(true)`. `SpriteMutation` should carry optional `flip_h` / `flip_v` state and expose matching absolute-state builders such as `SpriteMutation::new().flip_h(true)` and `SpriteMutation::new().flip_v(true)`. Store flip state explicitly in retained sprite state or derive it through a documented composition with scale, but keep the plan `0009` transform order and negative-scale behavior valid: source-local corner minus origin, scale/flip around origin, rotation, translation, then layer transform. If implementation keeps negative scale as the internal representation, examples and docs should still teach direct flip intent for facing direction instead of `set_non_uniform_scale(-1.0, 1.0)`.

Address lower-priority boolean traps where they are visible to ordinary game code or exported through `engine::prelude`. The approved flip API is an intentional exception because `flip_h` / `flip_v` are explicit named 2D sprite states with Godot precedent. Add fluent `PlayParams` methods so examples can avoid struct literals and `looping: bool` field edits; prefer non-boolean methods such as `looped()` / `one_shot()` or a named playback-mode enum over `looping(true)`. Audit host/test-oriented constructors such as `ButtonState::new(is_down, pressed, released)` and `PointerInputSnapshot::new(is_inside, ...)`: if they remain public and prelude-visible, replace them with named constructors/builders or remove them from `engine::prelude`; if they are only host/test seams, make that visibility obvious and keep them out of examples.

Preserve hot-path behavior while refactoring types. Render extraction and GL batching must remain allocation-bounded after warmup. Keep `render_quads_into`-style APIs reusing caller or scratch buffers, avoid per-quad/per-glyph heap allocation, keep text extraction from allocating per text item beyond intentional glyph/layout cache growth, and do not mark render order dirty for pure position/scale/rotation/flip/origin/layer-transform updates unless z/layer/order changes. `Vec2` positions remain vertex payload, not batch keys.

Apply `spec/patterns/split-large-source-files.md`. `crates/engine-core/src/renderer.rs` is already about 950 lines and mixes atlas, layer, sprite, retained item, render extraction, and stats concerns. Before or while changing sprite/renderer public types, split cohesive modules enough to keep the API refactor reviewable, such as moving sprite-facing types/state into a renderer child module and keeping shared extracted render types in a clearly named module. Every new non-trivial Rust source file starts with a `//!` orientation comment. Do not create one-type microfiles.

Update all existing examples rather than adding a new example. Keep `examples/bouncing-sprite`, `sprite-animation`, `text-hud`, and `platform-scene` platform-neutral with `use engine::prelude::*`. Replace tuple state and manual component math with `Vec2`/`UVec2` where that improves readability. `platform-scene` should become the primary proof that layer transforms, player movement, HUD positioning, and facing flips read like game code. Follow `examples/README.md`, `examples/STYLE.md`, and `spec/patterns/platform-neutral-examples.md`; no host-specific example logic, per-example wasm shell, generated wasm-bindgen output, or metadata generator belongs in this plan.

Update `spec/references/game-engine-guide.md` in the same implementation. The guide should stop teaching tuple-heavy `SpriteInit` and `TextInit` struct literals, mutable setup blocks, and negative-scale flip examples as the primary style. Add or revise a short public-API style rule in the guide: game-facing API examples prefer named math/domain types, readable builders, direct intent methods, and clear defaults. Update guide §3.2, §3.3-§3.5, §3.8, §3.10, §3.11, §4, §6 API signatures, and relevant appendix snippets that mention positions, viewport size, transforms, sprite/text initialization, or playback params. Do not edit `spec/constitution.md` unless Phase 4 explicitly turns the style rule into a constitutional amendment; this plan currently proposes guide-level decision alignment only.

Update `spec/backlog.md` only if implementation deliberately defers a meaningful follow-up discovered during the audit. Preserve `Audio Runtime and Playback API` unless implementation explicitly narrows the API portion; this plan only improves `PlayParams` authoring and does not change audio runtime/backend coverage. Other likely preserved backlog items include `Advanced 2D Renderer Features`, `Viewport and Backing-Store Oversampling`, `Advanced Text Rendering`, `Gameplay and World Helpers`, and `Docs Gallery and Example Metadata Generator`. Do not mark any runtime feature complete merely because examples were rewritten with clearer math types.

Out of scope:

- Changing `Game` lifecycle callbacks, host-runner selection, `HostAdapter`, loading semantics, retained renderer ownership, draw ordering, audio backend seams, or asset lifetime rules.
- Adding a scene graph, camera object, physics/collision helper, tilemap helper, animation helper, UI widget API, or fixed-tick simulation.
- Replacing engine-owned `Color` with `glam::Vec4` or replacing semantic pixel rectangles with generic float rectangles.
- Exposing browser, WebGL/OpenGL, native window, mobile, or libretro backend handles in `engine-core`.
- Adding broad backwards-compatibility shims for tuple APIs unless Phase 4 explicitly chooses that migration strategy.
- Adding a new example, wasm gallery, generated docs/examples metadata pipeline, visible browser overlay, or host-specific example fork.

## Child Plans

None. This is a leaf plan.

## Verification

- `cargo fmt --all --check`
- `cargo test -p engine-core`
- `cargo test -p engine-gl`
- `cargo test --workspace`
- `cargo check --workspace`
- `cargo check --target wasm32-unknown-unknown -p engine`
- `cargo check --target wasm32-unknown-unknown -p engine-core`
- `cargo check --target wasm32-unknown-unknown -p engine-wasm`
- `cargo check --target wasm32-unknown-unknown -p bouncing-sprite`
- `cargo check --target wasm32-unknown-unknown -p sprite-animation`
- `cargo check --target wasm32-unknown-unknown -p text-hud`
- `cargo check --target wasm32-unknown-unknown -p platform-scene`
- `cargo check -p engine-native`
- `cargo check -p engine-mobile`
- `cargo check -p engine-libretro`
- `cargo check -p bouncing-sprite --features libretro`
- `cargo check -p sprite-animation --features libretro`
- `cargo check -p text-hud --features libretro`
- `cargo check -p platform-scene --features libretro`
- `cargo check --workspace --features libretro`
- `cargo tree -e features -p engine-core`
- If an Android or iOS Rust target is installed locally, run a representative target-specific mobile compile check such as `cargo check --target aarch64-linux-android -p engine` and `cargo check --target aarch64-linux-android -p platform-scene`; otherwise record the environment limitation.
- Inspect the feature tree to confirm `glam` uses the approved features consistently through `engine-core`, `engine`, host runners, and examples; no wasm SIMD target feature, native CPU-specific libretro feature, `serde`, `mint`, `bytemuck`, `rand`, `fast-math`, or debug assertion feature is required unless Phase 4 approved it.
- Unit tests cover `Transform2D` translation, non-uniform scale, uniform scale, y-down rotation, composition, and point transforms with `Vec2`; sprite init defaults/builders; sprite mutation builders; text init/options/mutation builders with named required fields and `font_size_px`; pointer snapshot inside/outside position and delta behavior with `Vec2`; viewport/game resolution conversion; first-class sprite flip composition around origin; and unchanged retained draw ordering.
- Unit tests or API assertions cover builder hot-path expectations: `PlayParams` remains `Copy` or otherwise heap-free, `SpriteMutation` builders store only `Option` fields and cheap handles, builder construction performs no locking/decoding/backend calls/unbounded work, and text builders allocate only where converting owned text into `String` is intentional.
- Renderer extraction tests prove `Vec2` migration does not change sprite, atlas-region, text, layer-transform, rotation, scale, color, source-rect, or batching-compatible quad output except for expected type names. Adjacent transformed sprites sharing one texture/filter should still batch because transform output remains vertex payload. GL tests prove transformed `Vec2` positions are emitted as vertex data, not batch keys, and no unsafe upload relies on `glam` memory layout.
- Stress tests or private counters for repeated unchanged and camera-moving 1k/10k sprite+glyph frames prove no steady-state heap growth after warmup, no per-text temporary vectors, no render-order sort on transform-only updates, and unchanged contiguous batch counts.
- Example source inspection confirms examples import only `engine::prelude::*`, use `vec2`/`uvec2` and builders instead of tuple-heavy mutable init blocks, use direct `flip_h` / `flip_v` intent in `platform-scene`, preserve metadata and README descriptions, and contain no host-specific game logic.
- Guide/spec inspection confirms `spec/references/game-engine-guide.md` matches the implemented public API signatures and examples; `spec/patterns/readable-game-facing-api.md` remains consistent with the new guide rule; `spec/backlog.md` is updated only for real deferred work; and no unapproved constitution amendment was made.
- Build at least one updated example into the shared wasm shell with `wasm-bindgen`, serve the workspace root, and manually verify behavior did not regress. Prefer `platform-scene` because it exercises input vectors, viewport size, layer transforms, sprite flips, text, and sprite-local transforms:

```bash
cargo build --target wasm32-unknown-unknown -p platform-scene
wasm-bindgen --target web --out-dir examples/wasm/target --out-name wasm_example target/wasm32-unknown-unknown/debug/platform_scene.wasm
python3 -m http.server 3000 --bind 0.0.0.0 --directory .
```
