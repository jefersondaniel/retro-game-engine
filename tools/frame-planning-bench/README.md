# frame-planning-bench

Time of each stage of the CPU planning every GL host runs per frame, between
the game's `Renderer` and the GL calls. It needs no GPU or window, so it runs
from `adb shell` on any Android device, on a desktop, and under Node, and it
is meant for measuring changes to that planning on a slow core.

`src/host.rs` runs what `engine-wasm`'s `BrowserGl::render` and
`engine-glow`'s `render` run for a cleared frame, in their order, and stops
only where they call GL: it applies no buffer or texture action and submits
nothing, then commits the frame as if every action had applied, and takes the
GPU's fence as passed at once. It plans with the WebGL1/GLES2 baseline the web
host uses. Not covered: the offscreen image (logical render resolutions,
`ClearMode::Never`), repeated frames, and everything on the GPU side (uploads,
the hosts' command walk, presenting).

## Running

From the repository root:

```sh
M=tools/frame-planning-bench/Cargo.toml
export CARGO_TARGET_DIR=$PWD/target

# Android
scripts/android/cargo.sh build --release --target thumbv7neon-linux-androideabi --manifest-path $M
adb push target/thumbv7neon-linux-androideabi/release/frame-planning-bench /data/local/tmp/
adb shell /data/local/tmp/frame-planning-bench

# Desktop
cargo run --release --manifest-path $M

# Wasm, under the V8 that Chrome uses (needs `rustup target add wasm32-wasip1`)
cargo build --release --target wasm32-wasip1 --manifest-path $M
node --no-warnings tools/frame-planning-bench/run-wasi.mjs \
    target/wasm32-wasip1/release/frame-planning-bench.wasm
```

An argument sets the frames measured per scene (3,000 by default). Keep a
device cold and idle. To compare two versions of the engine, build the same
benchmark against each. 32-bit Android numbers recorded before
[ADR 0089](../../spec/adr/0089-32-bit-arm-builds-assume-neon.md) were built for
`armv7-linux-androideabi`, which `scripts/android/cargo.sh` still accepts:
build that triple to compare with them.

The lock file starts from the workspace's, so the tool builds with the
dependency versions the engine is tested with.

## Scenes

Built from the game-facing API only, with images made in code
(`src/scenes.rs`):

| Scene | What it is |
|---|---|
| `static` | Ten layers of one sprite each; nothing changes, like a menu |
| `busy` | Shaped like a 2D fight scene: seven backgrounds of one large sprite that scroll every frame, three hidden layers, five palette-variant sprites that animate through 35 indexed images with two shared palettes, two foreground sprites, and a HUD of 109 atlas sprites and 40 glyphs from three bitmap font pages, in several `AlphaSrcDst` weights and four clips, where a timer and two bars change every frame |
| `busy-steady` | The same scene, warmed up the same way, then only the backgrounds scroll: the fixed per-frame cost without rebuilds |
| `churn` | The busy scene with a resident budget of nothing, so every texture a frame stops drawing is evicted, and a sprite that takes a new image every 8 frames while the old one is unloaded: uploads, evictions and freed textures on most frames, the residency plan's slow path |
| `many-layers` | Shaped like a game with many layers between its busy moments: 80 layers, of which 40 are hidden, 12 hold only hidden items, 3 hold no items and 10 hold only sprites far off-screen; 12 draw and never change, five of them scrolling and two fading every frame; 3 are rebuilt every frame with 35 quads between them. About 80 textures are resident, drawn once while every layer showed at the start |
| `many-layers-x4` | The same with four times the layers that draw nothing (275 layers): what a frame costs per layer that draws nothing |
| `many-layers-mixed-filters` | `many-layers` with every other atlas image sampled linearly: one atlas page drawn with two filters, which sets its sampler every frame |

Each scene prints its shape from its last frame (runs, batches, draws,
quads, resident textures), then per frame on average: runs, runs rebuilt and
reused, quads written (those of rebuilt runs), draws, the textures the draws
sample and the resident ones, texture uploads and actions; then how many
draws, untinted draws and program switches it had per frame, with the
switches it would have without untinted programs (ADR 0086).

## Reading it

Times are nanoseconds per frame, over the measured frames, after 300 frames
of warm-up per scene and half a second of busy frames before the first.

| Stage | What it times |
|---|---|
| `begin` | Texture budget, frame target, freed textures, `begin_render_frame` (draw order, text preparation, the run list) |
| `runs` | `LayerRunCache::build_frame`: reuse checks, then extraction and batching of the runs that changed |
| `submission` | `SubmissionPlanner::plan_frame_into` |
| `residency` | `TextureResidency::plan_submission_drawable_batches_into` |
| `commit` | Committing geometry and texture actions, reporting the submission and its fence, clearing frame scratch |
| `planning` | The sum of the stages above, per frame |
| `game update` | The scene's own changes before the frame; not planning |

Built with `--features probes`, each scene also splits `runs` into the
parts of rebuilding a run, timed inside the engine
(`engine_core::planning_probe`): `extraction` of the run's items into
primitives, of which `text layout` and the `layer scan` (whether the layer
bakes its transform) are parts;
`batching` and writing the vertices, where that is a pass of its own; and
`placement` of the rebuilt run in the frame's geometry and batches. Where
`LayerRunCache` batches a run as it is extracted, `extraction` includes
batching, and `batching` times only the prewarm primitives. `rest` is what no probe covers: the reuse
checks of the runs kept, prewarm and the frame's stats. The last column of
those rows is calls per frame. The probes read the clock twice per rebuilt
run and per text item, so compare the stages themselves in builds without
them.

`allocs/frame` counts heap allocations and reallocations per frame. Every
stage's time includes one reading of the clock, whose cost the `clock` line
gives. The struct sizes are of the hot structs planning walks, without what
they point to; the private ones come from `#[doc(hidden)]` constants in
`engine-gl`.
