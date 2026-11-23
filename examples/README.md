# Examples

Examples are small, platform-neutral crates that teach the public `engine::prelude::*` API. Host-specific files are wrappers only; they should not fork game logic.

This README is generated from per-example `[package.metadata.example]` blocks. To update it, run:

```bash
cargo run -p docs-generator -- generate
```

## Basics

Small examples that introduce one engine concept at a time.

Example | Description
--- | ---
[`background-worker`](./background-worker) | Simulates bouncing balls in a background worker and draws its newest snapshot.
[`blend-clip`](./blend-clip) | Demonstrates blend modes, clipping, and color effects on items and layers.
[`bouncing-sprite`](./bouncing-sprite) | Loads shared Kenney sprite and audio assets for an interactive bounce demo.
[`clear-color`](./clear-color) | Clears the output to a fixed color.
[`custom-loader-sprite-sheet`](./custom-loader-sprite-sheet) | Loads Kenney TextureAtlas XML through an example-owned custom loader.
[`logical-viewport`](./logical-viewport) | Demonstrates runtime logical viewport changes, projection, and pointer mapping.
[`mesh-basics`](./mesh-basics) | Draws textured meshes from image, sprite-region, and palette-variant sources, and a card turned in perspective.
[`pcm-stream`](./pcm-stream) | Synthesizes a tone in game code and plays it through a PCM stream.
[`palette-sprite`](./palette-sprite) | Draws a sprite from in-memory indexed pixels with swappable palettes.
[`platform-scene`](./platform-scene) | Shows layers, resident and streamed audio controls, and a fixed HUD.
[`sprite-animation`](./sprite-animation) | Animates a sprite by cycling hard-coded sprite regions from a Kenney sprite sheet.
[`text-hud`](./text-hud) | Renders and updates HUD text from a Kenney TTF font.

Native examples run through an explicit Cargo feature. Each native launcher is a thin wrapper that calls the same public `engine::run!(ExampleGame)` macro as library-style targets:

```bash
cargo run -p clear-color --features native
```

If startup fails before a window appears, inspect the reported host error rather than treating a successful compile as visible runtime proof.

For maintainer smoke coverage, run:

```bash
./scripts/smoke_native_desktop.sh
./scripts/verify_production_desktop.sh
```

## Web Smoke Test

Build any wasm-capable example into the shared static shell:

```bash
cargo build --target wasm32-unknown-unknown -p clear-color --lib
wasm-bindgen --target web --out-dir examples/wasm/target --out-name wasm_example target/wasm32-unknown-unknown/debug/clear_color.wasm
python3 -m http.server 3000 --bind 0.0.0.0 --directory .
```

Open `http://localhost:3000/examples/wasm/`.

The shared shell imports generated `examples/wasm/target/wasm_example.js`, which is ignored build output. Serve the workspace root so root-relative asset paths such as `/examples/assets/...` resolve. Browser runtime diagnostics are written to the developer console.

## Libretro Cores

Build a libretro-capable example from its shared game library:

```bash
cargo build -p clear-color --features libretro --lib
```

Load the generated core with an `.rge` marker at the workspace root so example
asset paths resolve. Follow [Libretro packaging](./libretro/README.md) for
RetroArch launch commands, Flatpak access, controls and architecture requirements.

## Android Apps

Package an Android-capable example as a debug-signed APK, then install and
start it on a device connected with USB debugging:

```bash
rustup target add thumbv7neon-linux-androideabi aarch64-linux-android
scripts/android/build_apk.sh -p clear-color --assets examples/assets --run
adb logcat -s engine
```

The script needs the Android SDK, an NDK, and a Java runtime. The first finger
acts as the pointer, and Back arrives as `SystemButton::Back`; examples do not
quit on Back, so leave them with Home. See
[Android app support](../docs/content/advanced/android.md) for details.

## iOS Apps

On a Mac with Xcode, build an iOS-capable example as an app bundle, then
install and launch it in the iOS Simulator:

```bash
rustup target add aarch64-apple-ios aarch64-apple-ios-sim
scripts/ios/build_app.sh -p clear-color --assets examples/assets --run
```

The first finger acts as the pointer. Physical devices need signing; see
[iOS app support](../docs/content/advanced/ios.md) for details.
