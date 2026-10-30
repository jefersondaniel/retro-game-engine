+++
title = "Clear Color"
description = "Clears the output to a fixed color."
template = "example.html"
[extra]
generated_by = "docs-generator"
package = "clear-color"
wasm = true
+++

Clears the output to a fixed color.

## What To Expect

A window or canvas clears to a fixed dark blue color. No input or assets are required.

## What This Teaches

- The complete `Game` lifecycle with no retained items
- Logical resolution and clear color
- One shared game implementation with a thin native wrapper

## Portable Source

The shared `Game` implementation uses only `engine::prelude::*`. Host launchers and generated web artifacts package that same game code; they do not fork gameplay logic.

## Run In Browser

<div class="example-runner" data-example="clear-color">
  <canvas id="engine-canvas" tabindex="0" aria-label="Clear Color canvas"></canvas>
  <p class="runner-note">Gallery artifacts are generated for deployment. Locally, build them with <code>./scripts/build_wasm_gallery.sh clear-color</code> or use the shared shell commands below.</p>
</div>

Runtime diagnostics are reported in the developer console.

## Local Commands

```bash
cargo run -p clear-color --features native
cargo build -p clear-color --features libretro --lib
scripts/android/build_apk.sh -p clear-color --assets examples/assets --run
scripts/ios/build_app.sh -p clear-color --assets examples/assets --run
cargo build --target wasm32-unknown-unknown -p clear-color --lib
wasm-bindgen --target web --out-dir examples/wasm/target --out-name wasm_example target/wasm32-unknown-unknown/debug/clear_color.wasm
python3 -m http.server 3000 --bind 0.0.0.0 --directory .
```

For wasm, open `http://localhost:3000/examples/wasm/` after serving the workspace root. Serving the root keeps paths such as `/examples/assets/...` valid.

For libretro, load `target/debug/libclear_color.so` in RetroArch on Linux. Use an `.rge` marker at the workspace root so example assets resolve. See [Libretro platform support](/advanced/libretro/) for frontend launch, Flatpak access, other operating systems and controls.

For Android, connect a device with USB debugging enabled; the script installs and starts the APK through `adb`, and `adb logcat -s engine` shows host reports. See [Android app support](/advanced/android/) for requirements and touch and Back key behavior.

For iOS, run the script on a Mac with Xcode; it builds the app, then boots the iOS Simulator, installs, and launches it. See [iOS app support](/advanced/ios/) for physical devices, touch, and console output.

## Troubleshooting

- Missing `wasm_example.js`: run the wasm build and `wasm-bindgen` commands above.
- Asset 404s: serve the workspace root, not only the shell directory.
- Missing `python3`: use an equivalent static server that serves the workspace root.
## Source Files

Start with the expanded shared `Game` implementation. The page turns each rendered source section into an accessible disclosure when JavaScript is available; without JavaScript, all syntax-highlighted source remains visible.

### Source File: Shared game logic (start here)

`examples/clear-color/src/lib.rs`

```rust
//! Clears the output to a fixed color.

#![allow(dead_code)]

use engine::prelude::*;

pub struct ClearColor;

impl Game for ClearColor {
    fn config() -> GameConfig {
        GameConfig {
            title: "Clear Color",
            internal_resolution: uvec2(640, 360),
            ..GameConfig::default()
        }
    }

    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        ctx.renderer.set_clear_color(Color::rgb(0.08, 0.11, 0.18));
        Ok(Self)
    }

    fn frame(&mut self, _ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        Ok(())
    }
}

engine::run!(ClearColor);

```

### Source File: Thin native wrapper

`examples/clear-color/src/main.rs`

```rust
//! Native launcher for the shared clear-color example.

engine::run!(clear_color::ClearColor);

```
