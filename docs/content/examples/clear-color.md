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

The shared `Game` implementation uses `engine::prelude::*`. Host launchers and generated web artifacts package that same game code; they do not fork gameplay logic.

## Run In Browser

<div class="example-runner" data-example="clear-color">
  <canvas id="engine-canvas" tabindex="0" aria-label="Clear Color canvas"></canvas>
</div>

Runtime diagnostics are reported in the developer console.

## Run It From The Repository

This example lives in the engine's repository, with its files under `examples/`. To run it on your machine, clone the repository and run the commands in its folder. There, `cargo rge` runs the repository's own copy of `rge-cli`, so it needs no install. To make a game of your own, follow the [Quick Start](@/quick-start/_index.md) instead.

```bash
git clone https://github.com/jefersondaniel/retro-game-engine.git
cd retro-game-engine
cargo run -p clear-color --features native
cargo build -p clear-color --features libretro --lib
cargo rge apk -p clear-color --run
cargo rge ios -p clear-color --run
cargo rge web -p clear-color --serve
```

For the browser, `cargo rge web --serve` builds the example with its files into `target/rge-web/<package>/` and serves it at `http://127.0.0.1:3000/`. It needs the `wasm-bindgen` CLI at the version the repository's `Cargo.lock` pins, and prints the line that installs it when it is missing.

For libretro, load `target/debug/libclear_color.so` in RetroArch on Linux, with an empty `.rge` file at the repository's top folder as the content: the examples load their files by paths such as `examples/assets/...` from there. See [Libretro](@/advanced/libretro.md) for frontend launch, Flatpak access, other operating systems and controls.

For Android, connect a device with USB debugging enabled; `cargo rge apk --run` packages the example with its files, installs and starts the APK through `adb`, and `adb logcat -s engine` shows host reports. See [Android app support](@/advanced/android.md) for requirements and touch and Back key behavior.

For iOS, run `cargo rge ios --run` on a Mac with Xcode; it builds the app into `target/rge-ios/<package>/`, then boots an iOS Simulator, installs, and launches it. See [iOS app support](@/advanced/ios.md) for physical devices, touch, and console output.

## Troubleshooting

- `wasm-bindgen` missing or another version: run the `cargo install` line `cargo rge web` prints.
- Asset 404s in the browser: the example's `[package.metadata.rge]` must list the folder its paths start with.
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
