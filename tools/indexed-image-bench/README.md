# indexed-image-bench

Time of creating many indexed images in a row, the way a game that decodes its
own image format loads a large set: what the decoder's writes cost, and what
the renderer's call costs, with and without the two ways to make that call
cheaper ([ADR 0091](../../spec/adr/0091-indexed-images-from-a-lent-buffer-with-a-known-largest-index.md)).
It needs no GPU or window, so it runs from `adb shell` on any Android device,
on a desktop, and under Node. Images are synthetic.

Like `palette-variant-bench`, it depends only on `engine-core`, which is what
lets it build for Wasm.

## Running

From the repository root:

```sh
M=tools/indexed-image-bench/Cargo.toml
export CARGO_TARGET_DIR=$PWD/target

# Android
scripts/android/cargo.sh build --release --target thumbv7neon-linux-androideabi --manifest-path $M
adb push target/thumbv7neon-linux-androideabi/release/indexed-image-bench /data/local/tmp/
adb shell /data/local/tmp/indexed-image-bench [ROUNDS]

# Desktop
cargo run --release --manifest-path $M

# Wasm, under the V8 that Chrome uses (needs `rustup target add wasm32-wasip1`);
# add RUSTFLAGS="-C target-feature=+simd128" for the SIMD build
cargo build --release --target wasm32-wasip1 --manifest-path $M
node --no-warnings tools/palette-variant-bench/run-wasi.mjs \
    target/wasm32-wasip1/release/indexed-image-bench.wasm
```

`ROUNDS` defaults to 5; one more round runs first to warm up and is dropped.
Each case decodes and creates 16 MiB of indices and keeps them until it ends,
so a run peaks at about 75 MB resident (measured on a desktop). Keep a device
cold and idle. The `found fresh` lines make the calls a game made before the
view and the given largest index existed, so they stand for the old cost.

## Reading it

Times are nanoseconds per pixel, the median of the rounds, at four sizes from
a small sprite (128 x 64, about 8 thousand pixels) to a full-screen picture
(1024 x 1024). Cases run interleaved within each round.

| Column | Values |
|---|---|
| `place` | `atlas`: `create_indexed_image_in` into one atlas with default pages; `own`: `create_indexed_image`, a texture of its own |
| `largest` | `found`: the renderer reads every pixel for the largest index; `given`: the decoder gives it with `with_largest_index` |
| `buffer` | `fresh`: a new `Vec` per image, handed over as `IndexedImageData`; `reused`: one buffer, lent for each image as an `IndexedImageView` |
| `decode` | Writing the image's indices into its buffer: rows copied from a pattern |
| `create` | The renderer's call, `IndexedImageData::new` or `IndexedImageView::new` included |

`found` against `given` is the largest-index scan. `fresh` against `reused`
shows in `decode`, where the first write to memory the allocator just took
from the system is the cost, and only where the allocator gives freed buffers
of that size back to the system: desktop glibc and the Wasm allocator reuse
them, so there the two agree. The `atlas` lines also include writing the page
and its gutters and making and growing pages, which neither option changes.
