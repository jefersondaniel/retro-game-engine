# indexed-sprite-bench

On-device measurements for the Palette Variant Memory Footprint spike
(`spec/backlog.md`): CPU conversion, texture upload, draw cost of RGBA versus
an index texture with a palette lookup shader, atlas batching, and texture
residency policies.

It is a plain Android executable (an EGL pbuffer, no window), kept out of the
engine workspace so it never joins the wasm, libretro, or docs builds. Its GL
code mirrors the engine's GLES2-level path (`LUMINANCE` index textures,
`texture2D`, no GLES3-only features), so its numbers transfer to that baseline.

## Running

```sh
CARGO_TARGET_DIR=$PWD/target scripts/android/cargo.sh build --release \
    --target thumbv7neon-linux-androideabi --manifest-path tools/indexed-sprite-bench/Cargo.toml
adb push target/thumbv7neon-linux-androideabi/release/indexed-sprite-bench /data/local/tmp/
adb shell /data/local/tmp/indexed-sprite-bench [SET_DUMP]
adb shell /data/local/tmp/indexed-sprite-bench scene STAGE_DUMP HUD_DUMP CHARACTER_DUMP
adb shell /data/local/tmp/indexed-sprite-bench engine CHARACTER_DUMP [STAGE_DUMP HUD_DUMP]
adb shell /data/local/tmp/indexed-sprite-bench seam [FRAMES] [LAYERS]
```

32-bit Android numbers recorded before
[ADR 0089](../../spec/adr/0089-32-bit-arm-builds-assume-neon.md) were built for
`armv7-linux-androideabi`, which `scripts/android/cargo.sh` still accepts:
build that triple to compare with them.

The seam mode (`src/seam.rs`, ADR 0062) times full-screen layers of a linear
image as wide as the largest texture, repeated across, through each way of
writing the repeat program's seam blend, against the repeat program without
it, and compiles the engine's own programs as GLSL ES 1.00 to time start-up.
It needs no dump.

The engine mode runs the engine's own renderer (`engine_core::Renderer` and
`engine_glow::GlowRenderer`) offscreen, so it measures engine changes from a
single binary over `adb`, without packaging an app. It reports resource creation time,
per-frame render time, uploads, deferrals, draw calls, and a hash of the last
frame.

Without a dump the set mode uses a synthetic set shaped like a 720p
character. The scene mode needs three dumps and composes one game frame: big
stage sprites, small HUD pieces with many palettes, and two characters.

Environment switches:

- `BENCH_SHADER=minimal|engine|engine-direct`: the fragment shader family.
  `minimal` only fetches; `engine` is the engine's sprite shader (computed
  coordinate and ColorTransform math); `engine-direct` is the same math
  sampling the varying directly.
- `BENCH_MAX_TEXTURE=2048`: engine mode only; lower the renderer's maximum
  texture size so larger images draw as tiles, as on GPUs with that limit.
- `BENCH_CAPTURE=/data/local/tmp/frame.rgba`: engine mode only; also write
  the last frame's raw RGBA pixels, to diff two runs.
- `SCENE_SCALE=1`: draw the scene 1:1 on whole pixels, where nearest sampling
  has no ties, so the printed output hashes compare runs pixel for pixel.

The bench builds for API 22 (`ANDROID_API=22`) and uses a GLES 2.0 context,
so it also runs on Utgard (Mali-400/450) devices. With several
devices attached, select one with `ANDROID_SERIAL`.

## Dump format (`IDXS` v1, little endian)

Game data is never committed here; a converter outside the repository writes
dumps from a game's own files.

```
"IDXS" u32 version=1
u32 palette_count, per palette: u32 color_count, color_count x [r g b a] u8
u32 sprite_count,  per sprite:  u16 width, u16 height, u16 palette, width*height u8 indices
u32 action_count,  per action:  u32 frame_count, per frame: i32 sprite (-1 none), u16 ticks
```

Index 0 is transparent. Actions drive the residency simulation (60 ticks per
second).
