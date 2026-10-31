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
    --target armv7-linux-androideabi --manifest-path tools/indexed-sprite-bench/Cargo.toml
adb push target/armv7-linux-androideabi/release/indexed-sprite-bench /data/local/tmp/
adb shell /data/local/tmp/indexed-sprite-bench [SET_DUMP]
adb shell /data/local/tmp/indexed-sprite-bench scene STAGE_DUMP HUD_DUMP CHARACTER_DUMP
```

Without a dump the set mode uses a synthetic set shaped like a 720p
character. The scene mode needs three dumps and composes one game frame: big
stage sprites, small HUD pieces with many palettes, and two characters.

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
