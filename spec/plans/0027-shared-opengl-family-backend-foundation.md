---
id: 0027
title: Build Shared OpenGL-Family Backend Foundation
layer: framework
locked_decisions:
  - "Implementation scope: should this parent plan build the shared OpenGL-family backend foundation now while keeping native, mobile, and libretro as compile/API seams?"
  - "Shared crate boundary: should `crates/engine-gl` expand from pure batch planning into the internal OpenGL-family submission, capability, layout, state, and resource-policy crate?"
  - "Minimum GL profile: should this plan explicitly supersede `0008.02`'s draw-arrays fallback with a required WebGL1/GLES2-compatible dynamic `u16` indexed-triangle baseline while preserving the approved 4096-quad initial chunk limit?"
  - "Host scratch seam shape: should host renderers use named primitive scratch, batch planner, and batch scratch types instead of allocation-returning helpers in hot paths?"
  - "Resource and lifecycle sharing: should the first shared layer centralize backend-neutral cache/lifecycle policy and fake-device action tests while keeping actual GL handles host-owned?"
  - "Portable repeat policy: should this plan supersede `0013.02`'s sampler-when-legal repeat policy by using shader-mediated repeat as the nearest-filter baseline across OpenGL-family hosts while leaving linear-repeat equivalence deferred?"
  - "Diagnostics API shape: should `RenderStats` remove `extracted_quads` and add `extracted_primitives`, remove `extracted_quads` and add `quad_primitives`/`mesh_primitives`/`primitive_total`, add nested `RenderPrimitiveStats { quads, meshes, total }`, keep `extracted_quads` temporarily as a deprecated compatibility alias, or defer public stats changes and only rename internal stats?"
---

# Build Shared OpenGL-Family Backend Foundation

## Context

The wasm renderer now proves the retained 2D pipeline, but the OpenGL-family code is split unevenly. `crates/engine-gl` contains pure batch planning and vertex expansion, while the wasm backend owns shader source, attribute layout binding, buffer upload policy, texture residency, blend/scissor lowering, context reset cleanup, and most diagnostics. Native desktop, mobile GLES, and libretro GL will need almost the same behavior with different context/surface APIs; if those hosts copy `BrowserGl`, they will drift in texture cache keys, shader semantics, state restoration, upload policy, and reset behavior.

This parent plan follows the framework priorities in guide §2, renderer primitive extraction and stats contract in guide §3.2, sprite/mesh drawing APIs in guide §3.4 and §3.9, draw-order rules in guide §3.8, graphics reset rules in guide §1 "Graphics Reset Rules", host-runner seams in guide §1 "Host Runner Services", viewport/output-scale seam in guide §3.5, blend/clip semantics in guide §3.6 and §3.7, and the host-only primitive extraction example in guide Appendix B. It also applies `spec/patterns/batch-compatible-2d-quads.md` and `spec/patterns/split-large-source-files.md`. Existing plan `0008` and children established contiguous OpenGL-family batching; this plan repairs the architectural gap left after the first wasm-visible implementation.

External/reference research supports the same boundary. Godot's GLES3 renderer shares one GL-family backend across desktop GLES/OpenGL/WebGL-like targets while the platform display owns context creation and default framebuffer details (`spec/references/godot-rendering.md` §3, §6, §8). Miniquad uses a narrow graphics backend seam with WebGL-friendly buffer upload and centralized state caching (`miniquad` commit `4f13d4a`, `src/graphics.rs`, `src/graphics/gl.rs`). Macroquad's `QuadGl` shows useful contiguous batch flushing, but its global context model should not replace this repository's `Game`/`FrameContext` contract (`macroquad` commit `f740d330`, `src/quad_gl.rs`). Libretro GL requires per-frame frontend framebuffer queries and explicit reset/destroy handling rather than assuming default framebuffer ownership (`spec/references/libretro.md` §10; `libretro-core-rs` commit `05b97ca`, `crates/libretro-core/src/hw_render.rs`).

The outcome is an internal foundation, not a public renderer rewrite. Game code still uses one `Game` implementation and the retained renderer API. Host runners continue to own windows, canvases, EGL/surface setup, libretro hardware-render negotiation, GL symbol loading, presentation, and frame pacing. The shared layer should make future host renderers consume the same submission contract and tests instead of rewriting wasm-specific logic.

This is a deliberate architecture-quality detour during the wasm-first roadmap. It does not replace the remaining `0026` wasm runtime polish; it reduces renderer duplication risk before native/mobile/libretro GL work or additional wasm renderer polish multiplies the current WebGL-only backend patterns.

This is a parent plan. It is done only after its child leaf plans are approved and implemented. The parent locks cross-cutting architecture choices; implementation happens in children.

## Locked Decisions

| # | Decision | Choice | Rationale |
|---|---|---|---|
| 1 | Implementation scope: should this parent plan build the shared OpenGL-family backend foundation now while keeping native, mobile, and libretro as compile/API seams? | Foundation now | Reduces renderer duplication risk before sibling GL hosts grow, without claiming native/mobile/libretro visible runtime behavior. |
| 2 | Shared crate boundary: should `crates/engine-gl` expand from pure batch planning into the internal OpenGL-family submission, capability, layout, state, and resource-policy crate? | Expand `engine-gl` | Keeps one internal GL-family contract for shared policies while host crates keep actual contexts and handles. |
| 3 | Minimum GL profile: should this plan explicitly supersede `0008.02`'s draw-arrays fallback with a required WebGL1/GLES2-compatible dynamic `u16` indexed-triangle baseline while preserving the approved 4096-quad initial chunk limit? | Indexed baseline | Matches the current implementation, supports meshes naturally, and preserves the conservative WebGL1/GLES2 chunk cap. |
| 4 | Host scratch seam shape: should host renderers use named primitive scratch, batch planner, and batch scratch types instead of allocation-returning helpers in hot paths? | Named scratch | Makes hot-path reuse explicit for every host renderer and prevents allocation-returning helpers from becoming the default seam. |
| 5 | Resource and lifecycle sharing: should the first shared layer centralize backend-neutral cache/lifecycle policy and fake-device action tests while keeping actual GL handles host-owned? | Shared policy | Shares resource behavior and tests across hosts while preserving platform-owned GL object lifetimes. |
| 6 | Portable repeat policy: should this plan supersede `0013.02`'s sampler-when-legal repeat policy by using shader-mediated repeat as the nearest-filter baseline across OpenGL-family hosts while leaving linear-repeat equivalence deferred? | Shader repeat | Gives WebGL, GLES, desktop GL, and libretro one nearest-filter repeat behavior instead of capability-dependent drift. |
| 7 | Diagnostics API shape: should `RenderStats` remove `extracted_quads` and add `extracted_primitives`, remove `extracted_quads` and add `quad_primitives`/`mesh_primitives`/`primitive_total`, add nested `RenderPrimitiveStats { quads, meshes, total }`, keep `extracted_quads` temporarily as a deprecated compatibility alias, or defer public stats changes and only rename internal stats? | Nested stats | Keeps public diagnostics explicit and extensible without overloading quad terminology for mixed primitive streams. |

## Proposed Approach

Keep this parent as a framework/internal-rendering foundation. Visible native, mobile, and libretro rendering remains out of scope; their crates should still compile honestly and may gain only compile-time seams or tests that consume the new internal contracts. This plan narrows future runtime-host risk without claiming those hosts are product-ready.

Split the implementation into child plans:

- [`0027.01-core-extraction-scratch-seam.md`](0027.01-core-extraction-scratch-seam.md) — add the host primitive scratch seam and move touched renderer extraction code out of the oversized `renderer.rs` monolith.
- [`0027.02-engine-gl-capabilities-layout.md`](0027.02-engine-gl-capabilities-layout.md) — split `engine-gl`, replace vague capabilities with named profile/path/limit types, define the shared vertex/shader contract, and add reusable batch scratch/planner APIs.
- [`0027.03-gl-texture-residency-policy.md`](0027.03-gl-texture-residency-policy.md) — define backend-neutral texture identity, upload revision, sampler key, frame-use, retention, prune, and reset policy without backend handles.
- [`0027.04-gl-frame-target-state-commands.md`](0027.04-gl-frame-target-state-commands.md) — define per-frame target descriptors, semantic draw/state/buffer command plans, repeat policy, and reset/destroy state transitions.
- [`0027.05-gl-recording-device-tests.md`](0027.05-gl-recording-device-tests.md) — add fake/recording tests over semantic plans/actions rather than raw GL calls.
- [`0027.06-wasm-webgl-foundation-integration.md`](0027.06-wasm-webgl-foundation-integration.md) — refactor wasm WebGL code to consume the shared contracts, retain scratch in the actual render path, split mixed WebGL modules, and separate context acquisition from renderer construction.
- [`0027.07-render-diagnostics-docs.md`](0027.07-render-diagnostics-docs.md) — apply the approved `RenderStats` shape, update guide/backlog docs, and run final smoke verification.

Apply `spec/patterns/split-large-source-files.md` before adding behavior. `crates/engine-gl/src/lib.rs` is at the split threshold and should become cohesive modules with `//!` orientation comments. Expected modules include `capabilities.rs`, `texture.rs`, `batch.rs`, `vertex.rs`, `layout.rs`, `shader.rs`, `residency.rs`, `frame_target.rs`, `state.rs`, `commands.rs` or `submission.rs`, and tests. The exact module names may change in child review, but the boundaries must remain clear.

Define sharper resource-policy ownership. `texture.rs` should own stable identity and upload-version concepts such as `TextureIdentity`, `TextureRevision`, `SamplerKey`, `BatchTexture`, and `TextureUploadSource`. `residency.rs` or an equivalent module should own pure policy/action types such as `FrameTextureUse`, `TextureResidencyPolicy`, and `TextureAction::{Create, Upload, Keep, Delete}`. Host integrations keep backend handles in their own maps, for example `HashMap<ResidentTextureKey, WebGlTexture>`, and interpret shared actions into API calls.

Expand `engine-gl` from a pure batch planner into the internal OpenGL-family submission contract while keeping it backend-neutral. It may own pure Rust descriptions, policies, shader templates or shader-generation data, semantic command plans, and recording/fake devices, but it must not depend on `web_sys`, `wasm-bindgen`, windowing crates, EGL crates, native GL loader crates, or libretro crates. Backend-native handles stay in `engine-wasm` or future host crates, never in `engine-core`, retained resources, loader payloads, or game-facing APIs.

Add an API placement rule to prevent more backend leakage. New GL foundation types live in `engine-gl` or `engine_core::host`, not in the `engine_core` root. Host-only helpers are `#[doc(hidden)]` and accessed through `engine_core::host::*`. `crates/engine/src/lib.rs` must not re-export `engine-gl`. This plan prevents new leaks; removing existing root exports such as `RenderPrimitive` or `RendererBackendCaps` is a separate public API cleanup unless the diagnostics child explicitly gates it.

Replace `GlCapabilities { advanced: bool, max_quads_per_batch }` with explicit, named capability/profile data without creating a boolean-heavy mega-struct. Child plans should prefer cohesive pure Rust types and constructors such as `GlCapabilities::webgl1(limits)`, `GlCapabilities::gles2(limits)`, `GlCapabilities::desktop_gl(profile, limits)`, and `GlCapabilities::libretro(context_type, limits)`, backed by enums or structs such as `GlApiProfile`, `GlLimits`, `SubmissionPath`, `IndexCaps`, `SubmissionCaps`, `TextureCaps`, `FramebufferCaps`, `ShaderDialect`, and `SelectedSubmissionPath`. Constructor arguments must be normalized engine-owned values, not host-native or libretro wrapper types, and should avoid boolean traps. Host-owned capability detection feeds normalized pure Rust data into `engine-gl`; `engine-gl` validates required baseline support and rejects missing shader, texture, VBO/EBO, `u16` draw-elements, RGBA upload, blend/scissor, viewport, or buffer-sub-data support before selecting a path.

Keep the required baseline as dynamic `u16` indexed triangles compatible with WebGL1/GLES2. This deliberately supersedes `0008.02`'s planned `draw_arrays` fallback because the implemented wasm path already uses portable indexed submission, meshes require indexed semantics, and a shared indexed baseline avoids per-host divergence. Preserve `0008.02`'s approved 4096-quad initial chunk limit as the default `GlLimits`/baseline cap unless a child plan gates a different number. The child plan must document this supersession and verify that attribute pointer setup, index chunking, the 4096-quad cap, and WebGL1/GLES2 compatibility remain correct. Optional WebGL2/GLES3/desktop/libretro paths may be represented by capabilities but should not become required unless explicitly approved later.

Lock in a named host scratch call sequence instead of raw allocation-returning helpers in hot paths. The preferred shape is:

```rust
let mut primitives = engine_core::host::RenderPrimitiveScratch::default();
let mut batch_scratch = engine_gl::BatchScratch::default();
let planner = engine_gl::BatchPlanner::new(capabilities);

engine_core::host::extract_render_primitives_into(renderer, output, &mut primitives);
let frame = planner.build_frame_into(primitives.as_slice(), &mut batch_scratch);
```

Child review may refine names, but it must preserve the ergonomic contract: host renderers own reusable scratch fields, call `*_into` APIs on the frame hot path, and do not have to remember manual capacity-reset rituals beyond normal `clear`/reuse semantics. Allocation-returning helpers may remain as test/convenience wrappers if they are not used by wasm or future host render loops.

The scratch contract is precise, not a blanket zero-allocation primitive guarantee. `extract_render_primitives_into` reuses the outer primitive collection and any extraction scratch it explicitly owns. Retained mesh extraction may still allocate because `RenderMesh` currently owns vertex/index vectors; allocation tests must distinguish outer primitive-vector reuse and batch-planning reuse from mesh extraction allocation. If mesh extraction zero-allocation is not implemented by a child, add a `Retained Mesh Extraction Allocation` backlog entry or explicitly narrow `Advanced 2D Renderer Features` with that residual risk.

Centralize the shared vertex/shader contract. `engine-gl` should expose `VertexLayout` / `VertexAttribute` descriptors with attribute names, semantic ids, component counts, offsets, stride, and shader dialect expectations. Baseline shader templates or shader-generation data should live in `engine-gl` for at least `GlslEs100` and `Glsl120Compat`; optional `Glsl150Core` or `GlslEs300` variants may be added only when capability validation can select them safely. Host runners compile/link host-side but should not author independent shader semantics. Wasm attribute binding must consume `engine_gl::VertexLayout` descriptors directly rather than duplicating hard-coded names or byte offsets. Tests must prove emitted vertex data, selected shader dialect source, attribute binding, uniforms, precision/version prelude, and fragment-output conventions match each capability profile.

Add a per-frame host-owned frame target descriptor. The shared layer must consume a value such as `GlFrameTarget { physical_size, content_rect_physical, projection_fit, framebuffer_policy, scissor_origin }` and must not store backend framebuffer handles. Libretro host code will query the current frontend framebuffer each `retro_run`, mobile hosts may skip rendering while no surface exists, and iOS/libretro must not assume default framebuffer `0`. Capabilities may describe target ownership constraints, but the current target is frame input.

Centralize backend-neutral resource, state, and lifecycle policy. The shared layer should produce semantic actions such as `SubmissionPlan`, `DrawCommand`, `BlendCommand`, `ScissorCommand`, `BufferUploadPlan`, and `TextureAction` rather than mirroring raw GL calls. Resource policy should support marking frame use, retaining recently reachable resources with a bounded policy such as CPU-mirror reachability plus an explicit N-frame grace window chosen by the resource-policy child, capping sampler/filter variants per resource, and clearing/rebuilding all GPU sidecars after reset. This parent chooses a frame-use/reachability boundary for the first shared layer: without an explicit host invalidation seam, it must not promise prompt deletion on owner-side unload beyond what reachability/prune policy can infer. If a child proposes prompt unload/delete actions, it must add and gate a hidden host resource-invalidation seam. Per-frame image upload count/byte budgeting and reset rebuild pacing remain open in `Image Install and GPU Upload Budgeting` unless a child plan explicitly gates and implements them; this plan may record upload actions and counters, but it must not imply upload work is bounded without implementing a budget.

Add a fake/recording GL-family device for tests. It should consume `engine-gl` semantic plans/actions only, not expose a fake raw-GL trait that mirrors WebGL/OpenGL calls. It should verify command/action order and lifecycle policy without a browser, EGL surface, desktop GL context, or libretro frontend. Test cases should cover buffer growth/subdata planning, texture create/update/prune/delete decisions, filter and revision changes, shader/layout binding data, blend/scissor lowering, changing framebuffers between frames, rendering skipped while a mobile surface is unavailable, reset/destroy transitions, and missing baseline function validation. Wasm-specific proof of no `web_sys` calls after destroy/reset belongs in wasm-local tests or source inspection.

Define a portable repeat policy. If shader-mediated repeat is approved, it supersedes `0013.02`'s sampler-when-legal approach for the currently supported nearest-filter `TextureWrap::Repeat` path and should use `fract`/equivalent repeat across all OpenGL-family hosts while keeping sampler state clamped. Hosts must not opportunistically switch between shader repeat and sampler repeat, even for power-of-two textures, unless a later gated plan changes the policy. Linear-filtered repeat equivalence, manual edge filtering, or true sampler repeat remain future work tracked in `Advanced 2D Renderer Features` unless a child plan gates them. Verification should include negative UVs, UVs above `1.0`, NPOT textures, and an explicit non-claim for linear-repeat equivalence if deferred.

Move WebGL-only orchestration out of the monolithic `BrowserGl::render` shape. The wasm child should split WebGL modules, not just add private methods. Likely modules are `context.rs` for WebGL acquisition, `shader.rs` for compile/link/uniform/attribute lookup, `buffers.rs` for capacity/upload, `frame_target.rs` or `viewport.rs` for output target and projection/scissor setup, and a thin `webgl.rs` orchestrator. `BrowserGl` should initialize from an already acquired `WebGlRenderingContext`, own reusable primitive/batch/vertex/index scratch fields, and call the non-allocating host/GL APIs in its render hot path.

The wasm render sequence should remain thin and explicit: acquire/validate frame target, extract into retained scratch, build batches into retained scratch, bind program/layout from shared descriptors, upload buffers, resolve texture actions, apply semantic state commands, submit draws, collect stats, and prune according to shared policy. `BrowserGl` owns orchestration and WebGL handles; implementation details live in named modules rather than a growing `webgl.rs` dump.

Clean up diagnostics through the diagnostics child only after the shared vocabulary is settled. The locked decision must choose one exact public shape: remove `extracted_quads` and add `extracted_primitives`; remove `extracted_quads` and add `quad_primitives`, `mesh_primitives`, and `primitive_total`; add a nested `RenderPrimitiveStats { quads, meshes, total }`; keep `extracted_quads` temporarily as a deprecated compatibility alias while adding primitive-aware fields; or defer public API changes and only rename internal `BatchStats`. Render stats remain read-only diagnostics, not game-facing batching controls. The diagnostics child must include compile/API checks and guide updates for the chosen shape.

Move core renderer extraction helpers only in the child that touches the host scratch seam. `crates/engine-core/src/renderer.rs` is already over the large-file threshold and contains extraction helpers that belong near `renderer/extract.rs`. The extraction child should move primitive extraction entrypoints, output-context extraction, sprite/mesh extraction, and source texture/UV resolution into cohesive extraction modules while leaving unrelated item lifecycle/resource APIs in `renderer.rs`.

Update docs and tracking artifacts during child implementation:

- Update `spec/references/game-engine-guide.md` to describe the exact host-renderer call sequence in Appendix B, the internal OpenGL-family backend contract, capability baseline, frame target boundary, shader/layout contract, resource/lifecycle policy, primitive-aware diagnostics if approved, and graphics-reset expectations for backend sidecars.
- Appendix B should show startup/renderer-owned fields for `RenderPrimitiveScratch`, `BatchScratch`, `BatchPlanner`, and per-frame `GlFrameTarget`, then show the `extract_*_into` plus `build_frame_into` sequence instead of the allocation-returning `render_primitives_for_host` convenience path.
- Update stale mesh snippets in guide §3.9 if they still show obsolete mesh initialization names while touching mesh/wrap documentation.
- Update `spec/backlog.md` to narrow `Advanced 2D Renderer Features` for shared GL-family foundation work and repeat-policy decisions. Add notes to `Native, Mobile, and Libretro Runtime Host Implementations` that this plan prepares their GL backend foundation but does not implement visible runtimes. Keep `Image Install and GPU Upload Budgeting` open for per-frame upload budgets unless a child explicitly implements them.
- If mesh extraction allocation remains deferred, add a `Retained Mesh Extraction Allocation` backlog entry or update `Advanced 2D Renderer Features` with the residual owned-`RenderMesh` allocation risk and revisit trigger.
- Do not update `spec/roadmap.md` unless implementation materially changes the wasm-first MVP order.

Out of scope:

- Visible native, mobile, or libretro GL runtime implementation, window creation, EGL setup, libretro hardware-render negotiation, mobile manifests, or desktop launchers.
- Public batching controls, public capability knobs, debug overlays, profiler APIs, or game-facing backend types.
- Render threads, command queues across threads, async rendering, save-state behavior, fixed-tick changes, or any amendment to the single `Game::frame` contract.
- New renderer primitives, render targets, custom shaders/materials, texture arrays, non-contiguous reordering, dirty-rect glyph uploads, runtime atlas packing, GPU indexed-palette conversion, or mesh extraction allocation optimization beyond moved module boundaries.
- Retained mesh extraction zero-allocation work. Current mesh extraction may still allocate per frame; if not solved by a child, the implementation must update the backlog and record a verification limitation rather than claiming all primitive extraction is allocation-free.
- Per-frame image upload count/byte budgeting and context-reset rebuild pacing, unless a child plan deliberately gates and implements that narrower scope.
- Requiring WebGL2/GLES3/desktop-core-only APIs unless the minimum-profile locked decision explicitly changes.

## Child Plans

- [`0027.01-core-extraction-scratch-seam.md`](0027.01-core-extraction-scratch-seam.md) — framework host extraction scratch seam and targeted renderer extraction module split.
- [`0027.02-engine-gl-capabilities-layout.md`](0027.02-engine-gl-capabilities-layout.md) — `engine-gl` module split, capabilities, vertex/shader layout, dynamic indexed baseline, and batch scratch/planner.
- [`0027.03-gl-texture-residency-policy.md`](0027.03-gl-texture-residency-policy.md) — texture identity, upload revision, sampler key, frame-use, retention, prune, and reset policy.
- [`0027.04-gl-frame-target-state-commands.md`](0027.04-gl-frame-target-state-commands.md) — per-frame target descriptors, semantic draw/state/buffer command plans, repeat policy, and reset/destroy state transitions.
- [`0027.05-gl-recording-device-tests.md`](0027.05-gl-recording-device-tests.md) — fake/recording tests over semantic plans/actions.
- [`0027.06-wasm-webgl-foundation-integration.md`](0027.06-wasm-webgl-foundation-integration.md) — wasm WebGL module split and integration with the shared host/GL contracts.
- [`0027.07-render-diagnostics-docs.md`](0027.07-render-diagnostics-docs.md) — approved render stats API cleanup, guide/backlog updates, and final smoke verification.

## Verification

Parent-level verification is the roll-up of child verification plus final source/spec inspection:

- `cargo fmt --all --check`
- `cargo test --workspace`
- `cargo test -p engine-gl`
- `cargo check --workspace`
- `cargo check --target wasm32-unknown-unknown -p engine`
- `cargo check --target wasm32-unknown-unknown -p engine-core`
- `cargo check --target wasm32-unknown-unknown -p engine-gl`
- `cargo check --target wasm32-unknown-unknown -p engine-wasm`
- `cargo check -p engine-native`
- `cargo check -p engine-mobile`
- `cargo check -p engine-libretro`
- `cargo check --workspace --features libretro`
- `cargo check -p text-hud --features libretro`
- `cargo check -p sprite-animation --features libretro`
- Optional target checks when toolchains are installed: `cargo check --target aarch64-linux-android -p engine`, `cargo check --target aarch64-linux-android -p text-hud`, and on macOS `cargo check --target aarch64-apple-ios -p engine`. If unavailable, record the environment limitation and do not claim target-specific mobile compile verification.
- Optional target checks should also cover changed/seam crates where supported, such as `cargo check --target aarch64-linux-android -p engine-gl`, `cargo check --target aarch64-linux-android -p engine-mobile`, and corresponding iOS checks for `engine-gl` / `engine-mobile` on macOS.
- Wasm integration must prove the actual browser path can use the WebGL1/GLES2 indexed baseline. Prefer an explicit WebGL1 context request or test-only capability override during smoke verification; if the browser only provides WebGL2 during manual smoke, record that limitation and rely on unit/fake baseline tests for WebGL1 proof.
- Tests prove the wasm render path owns and uses retained primitive/batch/vertex/index scratch fields, no longer calls allocation-returning helpers in the hot path, and reaches zero outer-extraction/planning allocations after warmup for repeated static 1k/10k primitive scenes covered by this plan. If retained mesh extraction allocation remains deferred, tests must not claim mesh zero-allocation extraction and must label any expected mesh allocation counts.
- Tests prove the capability descriptor selects the WebGL1/GLES2 indexed baseline by default, validates required baseline functions before use, rejects missing required baseline support with a host-visible diagnostic path, and only enables optional paths when explicit capability flags allow them.
- Tests prove the shared vertex layout descriptor matches emitted vertex data, selected shader dialect source, wasm attribute binding offsets, uniforms, precision/version prelude, and fragment-output conventions.
- Tests prove fallback batching preserves contiguous draw order, the preserved 4096-quad default chunk limit, texture/filter/blend/clip/path splits, per-primitive color data, mesh index limits, and the approved primitive-aware stats shape.
- Fake-device tests prove buffer growth/subdata planning, bounded texture residency decisions, texture revision updates, sampler/filter changes, resource prune/delete through frame-use/reachability policy, grace retention, reset rebuild, changing frame targets, unavailable-surface skip behavior, missing required function handling, and reset/destroy transitions.
- Fake-device tests for residency assert resident texture counts, texture creates/deletes, sampler/filter variants, and upload actions after empty frames, hidden layers, explicit unloads, filter flips, many glyph pages, and reset. They also record uploaded bytes/counts for many newly ready textures and reset rebuilds without treating those as budgeted pass/fail limits unless a child implements budgeting.
- Fake-device or private-counter stress tests report draw calls, texture binds, texture creates/deletes, resident texture counts, sampler/filter state changes, buffer uploads, uploaded bytes, state changes, buffer recreations, and allocation counts for same-texture sprites, interleaved textures, many clips/blends, and mesh scenes; expected counts should be asserted where deterministic and mesh allocation residuals must be labeled if deferred.
- Tests or source inspection prove `TextureWrap::Repeat` semantics are identical across the approved nearest-filter baseline and do not silently switch between shader repeat and sampler repeat by host.
- Wasm tests or private hooks prove stable second frames do not reupload unchanged textures, hidden/empty frames do not immediately evict all hot textures, bitmap font revision bumps update in place where possible, and filter changes do not draw with stale sampler state.
- Source inspection confirms `engine-gl` has no `web_sys`, DOM, EGL, desktop-windowing, libretro, or backend-native GL handle dependencies; `engine-core` still contains only pure renderer data and host seams.
- Source inspection confirms new GL foundation types are not exported from `engine::prelude`, `crates/engine/src/lib.rs` does not re-export `engine-gl`, and new host-only helpers live under `engine_core::host` or `engine-gl` rather than the `engine_core` root.
- Source inspection or a small compile check confirms normal game code using `use engine::prelude::*;` cannot name new GL foundation types, while host-runner code accesses them only through `engine_core::host::*` or `engine_gl::*`.
- Source inspection confirms `BrowserGl::render` is split into phase/module helpers, WebGL context acquisition is separated from renderer construction, WebGL handles remain wasm-local, and no public batching controls or game-facing backend types were added.
- Manual wasm smoke after implementation uses concrete commands modeled after `0008.03`: build `text-hud`, `sprite-animation`, and `mesh-basics` for `wasm32-unknown-unknown`, run `wasm-bindgen --target web --out-dir examples/wasm/target --out-name wasm_example ...`, serve with `python3 -m http.server 3000 --bind 0.0.0.0 --directory .`, open `http://localhost:3000/examples/wasm/`, and verify visuals, ordering, blend/clip behavior, repeat behavior where present, and browser console diagnostics.
