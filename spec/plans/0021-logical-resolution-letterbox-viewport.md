---
id: 0021
title: Logical-resolution letterbox viewport
layer: framework
locked_decisions:
  - "Plan layer and host obligation: framework Projection contract with wasm-visible runtime plus native/mobile/libretro compile seams, or wasm host-runner-only policy"
  - "Game-facing projection configuration: add a direct GameConfig::projection field vs keep projection host-side on ViewportConfig only"
  - "Projection mode names and default: Projection::{Letterbox, IntegerScale, Stretch} with Letterbox default vs alternative naming/default"
  - "Host-runner projection helper API: expose named core helpers ViewportConfig::fit_to_physical_output, project_presentation_pointer, and project_logical_clip_to_physical_scissor vs keep projection math wasm-private"
  - "Pointer behavior in letterbox bars: treat bars as outside the logical pointer area vs preserve raw canvas button state with no logical position"
  - "Canvas fill / RequestOutputSize semantics: override plan-0009 decisions #7/#8 with the per-host semantics table in this plan vs preserve CSS-only behavior"
  - "IntegerScale below logical output size: fractional fallback vs crop at scale 1 vs no-content rect"
  - "Letterbox bar color source: reuse Renderer::clear_color vs a new dedicated bar color"
---

# Logical-resolution letterbox viewport

## Context

Games that target a fixed internal resolution, such as 320x240 or 640x480, need the rendered content to scale to the available output surface with predictable bars and need pointer input mapped back into that logical space. The engine does not do this today: logical space, WebGL drawing-buffer size, and canvas CSS size are effectively 1:1. The wasm vertex shader receives `u_resolution` from the drawing buffer, WebGL clears and draws the full framebuffer, the canvas backing store and CSS size are initialized to the internal resolution, and pointer mapping assumes the whole CSS rect maps uniformly to logical space.

This plan adds a focused logical-resolution projection contract. It is motivated by fixed-resolution games, including M.U.G.E.N-style `localcoord`, but it is a generic engine capability. The visible runtime implementation remains wasm-first because the roadmap currently prioritizes the browser MVP; native, mobile, and libretro must still compile honestly and carry the same framework configuration so future host renderers cannot silently ignore the projection choice.

Guide background at drafting time: guide §3.5 said the renderer owned one construction-time singleton viewport and game code never created runtime viewport resources. `Projection` did not exist in code yet: current `ViewportConfig` was only `{ size: UVec2 }`, while guide §3.5 already sketched `Projection::PixelPerfect`. This plan reconciled the guide with code, kept the viewport construction-fixed, and did not introduce runtime-settable logical size. Plan `0024` later supersedes only that construction-fixed/runtime-size limitation while preserving the singleton non-resource viewport model.

The previous plan `0009` locked wasm output as logical CSS scaling and `RequestOutputSize` as presentation/CSS-only. This plan reopens that approved behavior because letterboxing requires separating logical renderer size from physical drawing-buffer size. The implementation must update plan `0009`'s decision table and the guide in the same change after the user approves the new output semantics.

Backlog/roadmap handling: this slice narrows the canvas-scaling portion of roadmap **Wasm Runtime Basics** and preserves backlog **Viewport and Backing-Store Oversampling**: it does scale-to-fit but explicitly not high-DPI or `devicePixelRatio` oversampling. Parent plan `0026` later supersedes that deferral for wasm; child plan `0026.02` owns private DPR backing-store sizing while `0026.03` owns and consumes framework text output-scale and snapping. This plan also updates **Native, Mobile, and Libretro Runtime Host Implementations** so those hosts are required to honor the framework projection contract when their visible renderers are implemented.

## Locked Decisions

| # | Decision | Choice | Rationale |
|---|---|---|---|
| 1 | Plan layer and host obligation: framework `Projection` contract with wasm-visible runtime plus native/mobile/libretro compile seams, or wasm host-runner-only policy | Framework contract | Keeps projection a portable game-facing contract while matching the roadmap's wasm-visible MVP and preserving honest compile/API seams for sibling hosts. |
| 2 | Game-facing projection configuration: add a direct `GameConfig::projection` field vs keep projection host-side on `ViewportConfig` only | `GameConfig::projection` | Projection is game intent, so one `Game` source should choose it without host-specific setup. |
| 3 | Projection mode names and default: `Projection::{Letterbox, IntegerScale, Stretch}` with `Letterbox` default vs alternative naming/default | `Projection::{Letterbox, IntegerScale, Stretch}`, default `Letterbox` | Names the visual/default fit first, uses mechanism-specific `IntegerScale`, and deliberately replaces the guide's sketched `PixelPerfect` name. |
| 4 | Host-runner projection helper API: expose named core helpers `ViewportConfig::fit_to_physical_output`, `project_presentation_pointer`, and `project_logical_clip_to_physical_scissor` vs keep projection math wasm-private | Shared core helpers | Shared named helpers keep render, pointer, and scissor math aligned across wasm now and future host renderers. |
| 5 | Pointer behavior in letterbox bars: treat bars as outside the logical pointer area vs preserve raw canvas button state with no logical position | Logical outside | Matches `PointerInputSnapshot`'s logical-position model and prevents bar-only clicks from triggering game pointer actions. |
| 6 | Canvas fill / `RequestOutputSize` semantics: override plan-0009 decisions #7/#8 with the per-host semantics table in this plan vs preserve CSS-only behavior | Override with table | Required to decouple logical viewport from physical drawing buffer while documenting host-specific presentation behavior. |
| 7 | `IntegerScale` below logical output size: fractional fallback vs crop at scale 1 vs no-content rect | Fractional fallback | Keeps the full logical scene visible in tiny outputs and avoids scale-zero or divide-by-zero cases. |
| 8 | Letterbox bar color source: reuse `Renderer::clear_color` vs a new dedicated bar color | Reuse `Renderer::clear_color` | Avoids new public API; a distinct bar color can be planned later if examples show a need. |

Recommended choices for the gate:

- Keep this as `framework`: add a public `Projection` contract and shared host-runner math in `engine-core`; implement visible runtime behavior in wasm; make native/mobile/libretro pass the same configuration through their compile seams and record visible runtime behavior as unavailable until those host renderers exist.
- Add projection to game-facing config as a direct field: `GameConfig { internal_resolution: uvec2(320, 240), projection: Projection::Letterbox, ..Default::default() }`. Do not add `OutputConfig` in this slice; a follow-up can consolidate output policy if more fields arrive.
- Use `Projection::{Letterbox, IntegerScale, Stretch}` with `Letterbox` as the default, deliberately renaming the guide's sketched `PixelPerfect` to `IntegerScale`. Document that `IntegerScale` means integer scaling when at least 1x fits and follows decision #7 below for smaller outputs.
- Expose host-runner-facing projection helpers from `engine-core` with the concrete names in decision #4 and named input/output types, but do not add them to the prelude or make examples call them directly.
- Treat bars as outside the logical pointer area: `is_inside == false`, `position == None`, `delta == Vec2::ZERO`, and logical pointer actions do not fire from bar-only presses. If raw host button state over bars is needed later, add a separate host/input diagnostic surface.
- Override plan `0009`: logical viewport remains construction-fixed in this plan; host presentation and backing-store semantics are host-runner-owned and documented per target; wasm fills the container and changes backing store only from observed output-size changes. Plan `0024` later supersedes the construction-fixed limitation with a separate renderer logical-viewport API while keeping `RequestOutputSize` presentation-only.
- For `IntegerScale` when the physical output is smaller than logical size, fall back to fractional letterbox fit instead of producing zero scale or cropping. This keeps the full logical scene visible in tiny windows.
- Reuse `Renderer::clear_color` for bars in this slice.

## Proposed Approach

`engine-core` public contract and shared math:

- Move `ViewportConfig` out of the already-large `crates/engine-core/src/renderer.rs` into a new `crates/engine-core/src/renderer/viewport.rs` with a `//!` orientation comment. Define `Projection` next to it and re-export through `renderer.rs` and `crates/engine-core/src/lib.rs`. Keep `ViewportConfig` `Copy + Eq` and construction-time only.
- If decision #2 chooses game-facing configuration, add `pub projection: Projection` to `GameConfig` with default `Projection::Letterbox`, and make every host runner construct `RendererConfig.viewport` from `GameConfig { internal_resolution, projection, .. }`. The teaching example must show this call site. If the user instead chooses host-side-only projection, remove the public game-facing choice from this plan and keep wasm behavior as a host default.
- If decision #4 chooses shared helpers, add named host-runner-facing types and methods rather than ambiguous same-typed parameter lists: `ViewportConfig::fit_to_physical_output(physical_output_size: UVec2) -> ProjectionFit`, `project_presentation_pointer(input: PointerProjectionInput) -> Option<Vec2>`, and `project_logical_clip_to_physical_scissor(input: ScissorProjectionInput) -> Option<PhysicalScissorRect>`. Avoid `Projection::fit(logical: UVec2, physical: UVec2)` because swapped sizes compile.
- Use platform-neutral units in the shared helper types. A concrete shape is `PointerProjectionInput { presentation_position: Vec2, presentation_rect: PresentationRect, physical_output_size: UVec2, viewport: ViewportConfig }` and `ScissorProjectionInput { logical_clip: RenderClipRect, fit: ProjectionFit, physical_output_size: UVec2 }`. Wasm owns the DOM/CSS extraction wrapper; `engine-core` names presentation and physical output, not canvas or CSS.
- Define `ProjectionFit` fields with units in their names, such as `content_origin_physical: IVec2`, `content_size_physical: UVec2`, and `logical_to_physical_scale: Vec2`. It is not `Eq` because `Stretch` can use unequal floating scales. Define zero-size output behavior explicitly: fit returns an empty physical content size and pointer projection returns `None`.
- Put logical-clip to physical-scissor conversion in shared math or a shared GL/backend helper rather than leaving it wasm-private. Rounding rule: transform logical min/max to physical space, `floor` min, `ceil` max, clamp to the content rect and physical output bounds, and return `None` for zero-size intersections.
- Implement decision #7's smaller-than-logical `IntegerScale` policy in the pure fit helper with unit tests. Do not allow scale `0` or divide-by-zero in inverse pointer mapping.

`engine-wasm` output sizing and rendering:

- Add a named canvas output state/helper in `browser.rs` or a small wasm module, such as `CanvasOutputState`. It owns the last applied drawing-buffer size, observed container/client size, and dirty state. Runtime calls one intent-revealing method before rendering; host effects must not duplicate sizing logic.
- Observe size changes with a minimal in-scope strategy, such as `ResizeObserver` where available plus resize/layout dirty flags, instead of unconditional `getBoundingClientRect()` reads in every `requestAnimationFrame`. Idle frames must not read layout or rewrite `canvas.width`/`height`.
- Apply backing-store/CSS mutations only for changed observed sizes and at most once per RAF tick. Clamp drawing-buffer dimensions to WebGL-reported limits and an internal pixel budget, skip no-op sizes, and report transition diagnostics for clamped or invalid sizes. This remains host-runner policy, not game API.
- Cache WebGL output limits at context creation and refresh them only after graphics/context reset. Resize handling uses cached limits and must not call WebGL `getParameter` on the resize hot path.
- Compute projection from the logical `ViewportConfig` and current drawing-buffer size. Disable scissor or set a full-frame scissor before clearing the whole framebuffer with the bar color, then set `u_resolution` to the logical viewport size and draw content through the projected content rect. No new shader uniform is required beyond changing the meaning of the existing resolution uniform.
- Keep projection/content clipping as frame-global state, not a render batch key. Batch `clip: None` means content rect only when projection creates bars. Batch clips intersect `content_rect_physical` with the projected item/layer clip scissor. This preserves contiguous batching and prevents unclipped sprites from drawing into bars.
- Refactor `BrowserGl::render` enough to keep it orchestration-oriented. Add a small internal `ProjectedFrame` or `FrameViewport` helper so viewport/scissor setup, projected clip conversion, and draw-batch application do not become loose offset/scale plumbing inside the main render loop.

`engine-wasm` pointer input:

- Replace `logical_pointer_position` with a thin DOM/event wrapper plus a pure projection call. The wrapper uses cached presentation rect data from `CanvasOutputState`; pointer handlers may refresh layout only through a dirty fallback path, not unconditionally per pointer event. The pure helper converts presentation position to physical output coordinates before applying the same `ViewportConfig::fit_to_physical_output` result used for rendering.
- Apply decision #5 consistently to `PointerInputSnapshot` and pointer actions with this recommended state table:

| Case | `is_inside` | `position` | `delta` | `primary` / pointer action |
|---|---|---|---|---|
| Move in content, no button | `true` | logical position | logical delta | unchanged/up |
| Move in bar, no button | `false` | `None` | `Vec2::ZERO` | unchanged/up |
| Press starts in content | `true` | logical position | logical delta | `pressed` then held down; pointer action fires |
| Press starts in bar | `false` | `None` | `Vec2::ZERO` | suppressed until release; no pointer action fires |
| Drag content-started press into bar | `false` | `None` | `Vec2::ZERO` | remains logically held so release cannot get lost |
| Release in bar after content-started press | `false` | `None` | `Vec2::ZERO` | `released`; pointer action release fires |
| Drag bar-started press into content | `true` | logical position | logical delta from first logical point | remains suppressed until release; no late press fires |
| Canvas leave/cancel with logical press active | `false` | `None` | `Vec2::ZERO` | synthesize release once |

If the user chooses the raw-button alternative in decision #5, replace this table with raw canvas button semantics before implementation.
- While touching the handlers, add a small private state helper such as `set_pointer_position` so repeated pointer event closures do not each hand-roll position/inside bookkeeping.

Cross-host documentation and seams:

- Update guide §1 host effects and §3.5 viewport with this per-host output table, refined only for wording during implementation:

| Host | `RequestOutputSize` interpretation | Physical backing store | Projection recompute | Visible runtime status |
|---|---|---|---|---|
| wasm | Updates the engine-owned desired CSS presentation size when the canvas is engine-created or unconstrained; authored page/container CSS may override it. Backing store changes only after observed presentation size changes. | Canvas drawing buffer follows the observed presentation size, clamped to cached WebGL limits and the internal pixel budget. DPR oversampling is deferred by this plan, then superseded by parent plan `0026` and child `0026.02`. | Before render when observed physical output changes, after graphics reset, and on startup. | Implemented by this plan. |
| native | Future host maps the request to a best-effort window client-size request; it never mutates the logical viewport. | Drawable/backbuffer follows platform resize events. | After platform drawable-size changes and graphics reset. | Compile/API seam in this plan; visible runtime deferred. |
| mobile | Best-effort/no-op presentation hint because OS lifecycle owns surface size; host may log unsupported requests once. | Drawable follows OS surface/lifecycle callbacks. | After surface changes and graphics reset. | Compile/API seam in this plan; visible runtime deferred. |
| libretro | Ignore `RequestOutputSize`; the frontend owns presentation size. Do not bake host letterbox bars into submitted video unless a future libretro plan obtains a frontend physical size without double-letterboxing. | Future host submits the logical framebuffer and reports geometry/aspect from the logical viewport; frontend scaling owns final bars/stretch. | On startup and any future geometry/aspect update. | Compile/API seam in this plan; visible runtime deferred. |

- For native/mobile/libretro seams, ensure the code path stores or forwards projection configuration rather than dropping it. Do not add new game callbacks or blocking output-size queries.
- Update plan `0009` locked decisions #7/#8 to say they were superseded by plan `0021`, after user approval. Do not silently edit old decisions without this plan's gate.
- Update `spec/roadmap.md` to narrow the canvas-scaling part of Wasm Runtime Basics. Update `spec/backlog.md` to preserve high-DPI/backing-store oversampling and record the native/mobile/libretro projection runtime obligation.

Example and docs:

- Add a neutral teaching example, recommended name `examples/logical-viewport`, as implementation scope rather than only a verification step. It imports only `engine::prelude::*`, has one shared `Game` impl, starts with a `//!` summary matching `[package.metadata.example].description`, and records host metadata with comments for unsupported hosts.
- The example should use a small fixed logical resolution, visible edge/corner markers, and a HUD showing logical pointer coordinates or "outside logical viewport" over bars. It should demonstrate the chosen game-facing projection config if decision #2 adds one.
- Update workspace membership, `examples/README.md`, and `examples/wasm/README.md` with the new package and exact wasm smoke commands. Generated wasm-bindgen output remains under ignored `examples/wasm/target/`.

Out of scope:

- High-DPI or `devicePixelRatio` oversampling, physical-pixel snapping, font oversampling, and output-scale-driven glyph cache invalidation. The wasm DPR portion is later superseded by parent plan `0026` and child `0026.02`; framework text output-scale and snapping are later consumed by child `0026.03`.
- Runtime-settable logical viewport size, viewport resources, multiple viewports, render targets, cameras, or helper-layer coordinate systems.
- Superseded by plan `0024` for runtime-settable singleton logical viewport size/projection only; viewport resources, multiple viewports, render targets, cameras, and helper-layer coordinate systems remain out of scope here and deferred.
- Focus/unfocus policy, panic/error overlays, asset-load diagnostics, audio-unlock messaging, gamepad support, text input/IME, advanced pointer/touch/cursor features, and full wasm gallery work beyond the new example docs.
- Native, mobile, or libretro visible runtime implementation beyond honest compile/API seams and documented obligations.

## Verification

- `cargo fmt --all --check`
- `cargo test -p engine-core` with pure projection tests for letterbox wide/tall fits, stretch unequal X/Y scale, `IntegerScale` normal and smaller-than-logical cases, zero physical size, fractional fallback or chosen small-output policy, bar offsets, content size, CSS-to-physical pointer mapping, bar returns, edges, and non-square aspect ratios.
- `cargo test --workspace` with wasm/native-build tests for projected scissor conversion: logical clip fully inside content, clip overlapping bars, fractional scale rounding, non-integer offsets, zero-size intersections, alternating clipped/unclipped batches, and `clip: None` preserving content scissor.
- `cargo check --workspace`
- Cross-target seams: `cargo check --target wasm32-unknown-unknown -p engine`, `cargo check --target wasm32-unknown-unknown -p engine-core`, `cargo check --target wasm32-unknown-unknown -p engine-wasm`, `cargo check --target wasm32-unknown-unknown -p logical-viewport`, `cargo check -p engine-native`, `cargo check -p engine-mobile`, `cargo check -p engine-libretro`, and `cargo check --workspace --features libretro`.
- Example checks: `cargo check -p logical-viewport`; if examples use libretro feature conventions, `cargo check -p logical-viewport --features libretro`; when Android/iOS targets are installed, run explicit target checks for `engine-core`, `engine`, `engine-mobile`, and `logical-viewport`, otherwise record those targets as unavailable rather than implied by package checks.
- Add implementation-visible test or debug counters, private to `engine-wasm`, for layout reads, canvas size writes, backing-store mutations, cached WebGL limit queries, effective scissor changes, and render batch counts. Browser output checks must cite those counters or console diagnostics: idle frames do not call layout-reading APIs and do not rewrite canvas dimensions; clean pointermove storms do not read layout; dirty pointer fallback reads are bounded; rapid resize coalesces to at most one backing-store mutation per RAF; oversized containers clamp without unbounded canvas dimensions; resize frames update once per changed size; rapid resize does not call WebGL limit queries after initialization/reset.
- Render checks: adjacent compatible unclipped sprites keep the same batch count under `Letterbox`, `IntegerScale`, and `Stretch`; projection does not add per-frame allocations beyond existing extraction/batching behavior where observable; no texture/buffer recreation happens on idle frames; a clipped frame followed by an unclipped letterboxed frame or resize clears bars correctly and does not apply per-sprite scissor changes.
- Manual wasm smoke from `examples/wasm/README.md`: build `logical-viewport`, run `wasm-bindgen`, serve the workspace root, resize the window/container, confirm centered content with bars, no drawing into bars, correct logical pointer coordinates in content, and outside-logical behavior over bars. Also smoke `examples/bouncing-sprite` as a game-like regression target rather than using `platform-scene` as a viewport test bed.
- Spec sync checks: guide §1 and §3.5 match implemented output/projection semantics; plan `0009` records supersession of decisions #7/#8; roadmap/backlog updates preserve deferred high-DPI oversampling and native/mobile/libretro runtime obligations; examples remain platform-neutral with metadata and README entries.

## Gate Notes

Gated 2026-06-04 after review reopened the original four decisions and added locked decisions for game-facing configuration, host obligations, helper API exposure, expanded pointer semantics, output sizing, and `IntegerScale` edge behavior. User accepted all recommended choices above. Implementation-ready.
