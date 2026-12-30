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

## Networking

Examples that connect players.

Example | Description
--- | ---
[`two-player-link`](./two-player-link) | Links two games over WebRTC and shows both side by side.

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

Build any wasm-capable example for the browser and serve it:

```bash
cargo rge web -p clear-color --serve
```

Open `http://127.0.0.1:3000/`. `cargo rge` is this repository's alias for its `rge-cli` (`.cargo/config.toml`); it needs the `wasm-bindgen` CLI at the version `Cargo.lock` pins. The export, in `target/rge-web/<package>/`, holds the page, the bindgen output and the example's assets at their repository paths (`examples/assets/...`), as `[package.metadata.rge]` lists them. Browser runtime diagnostics are written to the developer console. [`wasm/`](./wasm/README.md) keeps a shared page for building by hand.

## Libretro Cores

Build a libretro-capable example from its shared game library:

```bash
cargo build -p clear-color --features libretro --lib
```

Load the generated core with an `.rge` marker at the workspace root so example
asset paths resolve. Follow [Libretro packaging](./libretro/README.md) for
RetroArch launch commands, Flatpak access, controls and architecture requirements.

## Android Apps

Package an Android-capable example as a development-signed APK, then install
and start it on a device connected with USB debugging:

```bash
rustup target add thumbv7neon-linux-androideabi aarch64-linux-android
cargo rge apk -p clear-color --run
adb logcat -s engine
```

`cargo rge apk` needs the Android SDK, an NDK, and a JDK; it bundles the
example's `[package.metadata.rge]` assets. The first finger acts as the
pointer, and Back arrives as `SystemButton::Back`; examples do not quit on
Back, so leave them with Home. See
[Android app support](../docs/content/advanced/android.md) for details.

## iOS Apps

On a Mac with Xcode, build an iOS-capable example as an app bundle, then
install and launch it in the iOS Simulator:

```bash
rustup target add aarch64-apple-ios aarch64-apple-ios-sim
cargo rge ios -p clear-color --run
```

The first finger acts as the pointer. Physical devices need signing; see
[iOS app support](../docs/content/advanced/ios.md) for details.
