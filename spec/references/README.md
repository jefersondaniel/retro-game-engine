# References Index

This directory holds long-form reference documents distilled from external
codebases and from this project's own design contract. Each file is a
navigable, citation-heavy map that future agents can consult when designing
or implementing a feature — they are *not* tutorials, and they are *not*
decision records (those live under [`../adr/`](../adr/README.md)).

When you add a new reference, append a one-line entry to the table below and
a short summary below it.

## Index

| File | Subject | Why it matters here |
|---|---|---|
| [`game-engine-guide.md`](./game-engine-guide.md) | This engine's own public-API contract and usage guide | The authoritative source of truth for what the framework exposes to game authors across all three hosts. |
| [`godot-rendering.md`](./godot-rendering.md) | Godot 4.x rendering internals (OpenGL/GLES3) | Reference architecture for a portable, RID-based 2D renderer with a clean game-thread ↔ render-thread seam. |
| [`macroquad.md`](./macroquad.md) | `macroquad` / `miniquad` / `quad-snd` internals | Closest-in-spirit Rust precedent: small, single-threaded, portable to native + mobile + wasm with one rendering backend. |
| [`libretro.md`](./libretro.md) | Authoring libretro cores with `libretro-core-rs` | Spec and idioms for the libretro host target — one of the engine’s three supported hosts. |
| [`bevy-examples.md`](./bevy-examples.md) | Bevy's examples + documentation pipeline | Concrete patterns for organising in-repo examples, runnable WASM galleries, and versioned prose docs. |
| [`indexed-sprite-measurements.md`](./indexed-sprite-measurements.md) | Indexed sprite memory, upload, and draw measurements on three low-end Android GPUs | The evidence behind ADR 0030's GPU palettes, index atlases, tiles, and resident budget. |
| [`gpu-mali.md`](./gpu-mali.md) | Arm Mali from Utgard to 5th Gen: tiling, memory, buffer updates, driver differences | What a renderer change costs on the Mali GPUs in cheap devices, with each claim labelled by how it is known. |
| [`gpu-adreno-powervr.md`](./gpu-adreno-powervr.md) | Qualcomm Adreno, Imagination PowerVR, and Apple's GPUs | The same questions for the other mobile GPU families; pair it with `gpu-mali.md` before relying on one vendor's advice. |
| [`arm-cpus.md`](./arm-cpus.md) | ARM CPU cores: caches, memory speed, 32-bit vs 64-bit, scheduling, fair measurement | What CPU-side work and reading GPU-visible memory cost on low-end cores, and how to measure on a device. |
| [`geometry-upload-measurements.md`](./geometry-upload-measurements.md) | How buffer update strategies behave on Mali-450, Mali-T720 and Adreno 308 | The evidence behind ADR 0052's per-run buffers. |
| [`draw-order-measurements.md`](./draw-order-measurements.md) | What one order change costs beside a large scene, on Mali-450, Mali-T720 and Adreno 308, before and after per-layer draw order |
| [`layer-rebuild-measurements.md`](./layer-rebuild-measurements.md) | Where rebuilding a large layer spends its time on Mali-450, Mali-T720 and Adreno 308, how to profile it, and what fixes gained | The evidence behind `renderer/item_store.rs`, glyph preparation per layer, and the open choices in issues #43 and #45 |

---

## File summaries

### `game-engine-guide.md`

The engine's **own** practical usage guide and public-API reference.
Defines the user-facing `Game` trait (`config`, `loaders`, `new`, `frame`,
`on_graphics_reset`), the `engine::run!` macro, the internal `HostAdapter`
seam, and the three reference host runners (`engine::native`,
`engine::wasm`, `engine::libretro`). Encodes
already-decided choices — `anyhow`/`thiserror` errors, owner-scoped store-backed
asset handles vs. owner-tagged ID-based runtime items, retained-mode renderer, GPU
palette lookup for indexed images, single-threaded game thread, no fixed-tick
loop, no save-state support.

**Use it when**: deciding any public-API shape, changing the framework
boundary, or resolving "what does the engine promise users?" disputes. Keep
it in sync with the code; `../principles.md` and `../adr/` hold the rationale
and take precedence when they disagree.

### `godot-rendering.md`

A deep dive into Godot 4.x rendering internals (commit `fa6cad2`),
organised as a three-tier stack: `RenderingServer` (RID-typed API) →
`RendererCanvasRender` / GLES3 driver → backend buffers. Covers the
threaded server wrapper and CmdQueueMT pattern, the RID system, the 2D
canvas pipeline (CanvasItem → Commands → batches), the GLES3 driver
layout, 2D batching strategy, TTF + bitmap font rendering, and
portability across desktop, mobile, and WebAssembly (WebGL2).

**Use it when**: designing the renderer's command/queue model, choosing
how to batch 2D draws, designing the asset-handle / RID equivalent, or
deciding how the game thread talks to the GL thread.

### `macroquad.md`

A side-by-side internals reference for `macroquad`, `miniquad`, and
`quad-snd`. Macroquad is the closest-in-spirit Rust precedent for this
engine: small, single-threaded, portable to desktop + Android + iOS +
wasm with one rendering backend and one event loop. Covers the
miniquad platform layer (X11 / Wayland / Windows / macOS / Android / iOS
/ WebAssembly backends, `EventHandler` trait, request channel),
miniquad's graphics abstraction, macroquad's global-context +
single-thread invariant, the `#[macroquad::main]` proc macro, the
`next_frame().await` manual executor, coroutines, the 2D renderer,
audio, input, and asset loading — plus a "build a similar engine"
recipe and a list of known pitfalls.

**Use it when**: deciding the platform-backend split, the proc-macro
entry point per host, how to handle context-reset on mobile/web, how
to model audio without `Send`/`Sync`, or where to draw the line
between "framework" and "game-side helper."

### `libretro.md`

Authoring guide for libretro cores in Rust using
[`libretro-core-rs`](https://github.com/jefersondaniel/libretro-core-rs)
— the workspace that wraps the C ABI behind a single safe `Core` trait
and `libretro::export_core!` macro. Indexes the upstream book and
rustdoc, lists the two workspace crates (`libretro-core`,
`libretro-diagnostics`), and walks the subsystems an
`engine-libretro` host runner has to drive: environment commands,
input devices, audio batching, video (software + GL), memory and
savestate hooks, disk and VFS, and frontend services.

**Use it when**: implementing or modifying the `engine::libretro` host
runner, designing the loader path for synchronous libretro frames, or
deciding how the engine surfaces libretro-only features (savestates,
netplay) without leaking them into the cross-platform `Game` API.

### `bevy-examples.md`

A 13-section reference (citing
[`bevyengine/bevy`](https://github.com/bevyengine/bevy) at `3cc7161`
and [`bevyengine/bevy-website`](https://github.com/bevyengine/bevy-website)
at `98b5d77`) for organising examples and documentation in a
multi-target game engine. Covers the three-bucket split (in-repo
examples vs. Quick Start vs. Book), the `examples/` folder layout, the
dual `[[example]]` / `[package.metadata.example.<name>]` Cargo block,
file-level conventions (skeleton, naming, two-tier minimal vs.
`_guide.rs`), cross-platform mechanics (mobile sub-crate, `no_std`,
`cfg`, `required-features`), CI/QA gates (`bevy_ci_testing`, banned
internal imports, screenshot diffs), the WASM pipeline (entry script,
WebGL2 vs WebGPU split, Cloudflare Pages hosting), the Zola site
structure under `learn/`, `file_code_block` + `// ANCHOR:` shortcodes,
rustdoc / docs.rs integration, per-PR release-content drafts, and a
recipe phased into day-one minimum, six-month plan, and pre-1.0 goals.

**Use it when**: setting up the `examples/` directory and its README
generator, designing the WASM examples gallery, choosing a docs
site generator, writing CI gates for examples, or planning the docs
versioning story for a release.

### `indexed-sprite-measurements.md`

Measurements from `tools/indexed-sprite-bench` on Mali-450 (Utgard), Mali-T720,
and Adreno 308: CPU conversion and RGBA memory before ADR 0030, shader and
atlas layout comparisons, and the engine's frame times, draws, and uploads
after each step of the indexed sprite work. **Use it when**: changing the
indexed path, the sprite shader, texture residency, or atlas layout, to
compare against the recorded numbers.

### `gpu-mali.md`, `gpu-adreno-powervr.md`, `arm-cpus.md`

Research on the hardware the engine supports, from vendor guides, driver source
and published benchmarks. Every important claim is labelled documented,
source-verified, measured, or inferred, because closed drivers can only be
observed from outside; each file ends with what it could not verify. **Use them
when**: a renderer or performance decision depends on how a GPU or CPU behaves,
and before trusting advice that was only tested on a fast device. Measure on the
devices before relying on them: `geometry-upload-measurements.md` settles some of
their open questions and corrects one assumption they started from.

### `geometry-upload-measurements.md`

Frame costs of partial updates, whole-store replacement and per-run buffers on
three low-end Android GPUs, with the method and raw tables. **Use it when**:
changing how geometry reaches the GPU, or to compare a later change against the
recorded numbers.

---

## Conventions for new references

- **One subject per file.** A reference is a single distilled source — an
  upstream codebase, a spec, or one of our own load-bearing contracts.
  Multi-source comparisons belong in an ADR's context or a PR description, not here.
- **Pin upstream sources to a commit SHA** at the top of the file.
  Citations rot fast; a frozen SHA in a GitHub blob URL stays valid.
- **Cite file paths**, ideally with line numbers, so a reader can jump
  straight to the source. The existing four files all model this.
- **End with a recipe / "adapt for this engine" section** that maps the
  upstream patterns onto this workspace's three-host layout.
- **Update this index** in the same change that adds the file.
