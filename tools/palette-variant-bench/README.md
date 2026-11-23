# palette-variant-bench

Time and memory of making palette variants. It needs no GPU or window, so it
runs from `adb shell` on any Android device, on a desktop, and under Node.

Unlike `indexed-sprite-bench`, it depends only on `engine-core`, which is what
lets it build for Wasm.

## Running

From the repository root:

```sh
M=tools/palette-variant-bench/Cargo.toml
export CARGO_TARGET_DIR=$PWD/target

# Android
scripts/android/cargo.sh build --release --target thumbv7neon-linux-androideabi --manifest-path $M
adb push target/thumbv7neon-linux-androideabi/release/palette-variant-bench /data/local/tmp/
adb shell /data/local/tmp/palette-variant-bench

# Desktop
cargo run --release --manifest-path $M

# Wasm, under the V8 that Chrome uses (needs `rustup target add wasm32-wasip1`)
cargo build --release --target wasm32-wasip1 --manifest-path $M
node --no-warnings tools/palette-variant-bench/run-wasi.mjs \
    target/wasm32-wasip1/release/palette-variant-bench.wasm
```

Keep a device cold and idle. To compare two versions of the engine, build the
same benchmark against each. 32-bit Android numbers recorded before
[ADR 0089](../../spec/adr/0089-32-bit-arm-builds-assume-neon.md) were built for
`armv7-linux-androideabi`, which `scripts/android/cargo.sh` still accepts:
build that triple to compare with them.

## Reading it

Times are per call. 1,400 images of 32 x 32 make 2,800 variants. Read the
second 256-colour `built per call` line, as the first runs a little slower.

| Line | What it does |
|---|---|
| `built per call` | Two palettes shared by every image, with `from_colors` called for each variant |
| `built once` | The same, with each palette built once and cloned |
| `all different` | Every palette is new, so each call takes a row and writes it |
| `asked again` | The same image and palette again: a cache hit, with a clone and with an equal palette built separately |
| `update` | `update_palette_variant` to a row other variants hold, then to a row it has to write |
| `drawing` | CPU extraction of a frame of 1,000 sprites; no GPU runs |

`kept` counts live heap bytes across the case, so it also includes the images'
atlas pages and the palette pages, not only what variants hold.
