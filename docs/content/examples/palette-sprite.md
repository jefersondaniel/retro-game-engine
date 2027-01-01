+++
title = "Palette Sprite"
description = "Draws a sprite from in-memory indexed pixels with swappable palettes."
template = "example.html"
[extra]
generated_by = "docs-generator"
package = "palette-sprite"
wasm = true
+++

Draws a sprite from in-memory indexed pixels with swappable palettes.

## What To Expect

A large pixel-art pattern switches between cool and warm palettes every 600 ms.

## What This Teaches

- In-memory indexed image data
- Palette variants and index-zero transparency
- Swapping a retained sprite source

## Portable Source

The shared `Game` implementation uses `engine::prelude::*`. Host launchers and generated web artifacts package that same game code; they do not fork gameplay logic.

## Run In Browser

<div class="example-runner" data-example="palette-sprite">
  <canvas id="engine-canvas" tabindex="0" aria-label="Palette Sprite canvas"></canvas>
</div>

Runtime diagnostics are reported in the developer console.

## Run It From The Repository

This example lives in the engine's repository, with its files under `examples/`. To run it on your machine, clone the repository and run the commands in its folder. There, `cargo rge` runs the repository's own copy of `rge-cli`, so it needs no install. To make a game of your own, follow the [Quick Start](@/quick-start/_index.md) instead.

```bash
git clone https://github.com/jefersondaniel/retro-game-engine.git
cd retro-game-engine
cargo run -p palette-sprite --features native
cargo build -p palette-sprite --features libretro --lib
cargo rge apk -p palette-sprite --run
cargo rge ios -p palette-sprite --run
cargo rge web -p palette-sprite --serve
```

For the browser, `cargo rge web --serve` builds the example with its files into `target/rge-web/<package>/` and serves it at `http://127.0.0.1:3000/`. It needs the `wasm-bindgen` CLI at the version the repository's `Cargo.lock` pins, and prints the line that installs it when it is missing.

For libretro, load `target/debug/libpalette_sprite.so` in RetroArch on Linux, with an empty `.rge` file at the repository's top folder as the content: the examples load their files by paths such as `examples/assets/...` from there. See [Libretro](@/advanced/libretro.md) for frontend launch, Flatpak access, other operating systems and controls.

For Android, connect a device with USB debugging enabled; `cargo rge apk --run` packages the example with its files, installs and starts the APK through `adb`, and `adb logcat -s engine` shows host reports. See [Android app support](@/advanced/android.md) for requirements and touch and Back key behavior.

For iOS, run `cargo rge ios --run` on a Mac with Xcode; it builds the app into `target/rge-ios/<package>/`, then boots an iOS Simulator, installs, and launches it. See [iOS app support](@/advanced/ios.md) for physical devices, touch, and console output.

## Troubleshooting

- `wasm-bindgen` missing or another version: run the `cargo install` line `cargo rge web` prints.
- Asset 404s in the browser: the example's `[package.metadata.rge]` must list the folder its paths start with.
## Source Files

Start with the expanded shared `Game` implementation. The page turns each rendered source section into an accessible disclosure when JavaScript is available; without JavaScript, all syntax-highlighted source remains visible.

### Source File: Shared game logic (start here)

`examples/palette-sprite/src/lib.rs`

```rust
//! Draws a sprite from in-memory indexed pixels with swappable palettes.

#![allow(dead_code)]

use std::time::Duration;

use engine::prelude::*;

const SIZE: u32 = 16;

pub struct PaletteSprite {
    sprite: ItemId,
    variants: [PaletteVariant; 2],
    active: usize,
    elapsed: Duration,
}

impl Game for PaletteSprite {
    fn config() -> GameConfig {
        GameConfig {
            title: "Palette Sprite",
            internal_resolution: uvec2(320, 180),
            ..GameConfig::default()
        }
    }

    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        ctx.renderer.set_clear_color(Color::rgb(0.04, 0.05, 0.09));

        let indexed = ctx.renderer.create_indexed_image(IndexedImageData::new(
            SIZE,
            SIZE,
            checker_indices(),
        )?)?;
        let cool = ctx.renderer.palette_variant(
            indexed,
            Palette::from_colors(vec![
                Color::rgba(0.0, 0.0, 0.0, 0.0),
                Color::rgb(0.20, 0.76, 1.00),
                Color::rgb(0.95, 0.95, 1.00),
            ])?,
            MaskPolicy::Index0Transparent,
        )?;
        let warm = ctx.renderer.palette_variant(
            indexed,
            Palette::from_colors(vec![
                Color::rgba(0.0, 0.0, 0.0, 0.0),
                Color::rgb(1.00, 0.44, 0.18),
                Color::rgb(1.00, 0.92, 0.35),
            ])?,
            MaskPolicy::Index0Transparent,
        )?;

        let layer = ctx.renderer.create_layer(LayerConfig { priority: 0 })?;
        let sprite = ctx.renderer.create_sprite(
            SpriteSource::PaletteVariant(cool),
            SpriteInit::new(layer)
                .position(vec2(128.0, 58.0))
                .scale_uniform(4.0),
        )?;

        Ok(Self {
            sprite,
            variants: [cool, warm],
            active: 0,
            elapsed: Duration::ZERO,
        })
    }

    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        self.elapsed += ctx.dt.min(Duration::from_millis(100));
        if self.elapsed >= Duration::from_millis(600) {
            self.elapsed = Duration::ZERO;
            self.active = (self.active + 1) % self.variants.len();
            ctx.renderer.update_sprite(
                self.sprite,
                SpriteMutation::new()
                    .source(SpriteSource::PaletteVariant(self.variants[self.active])),
            )?;
        }
        Ok(())
    }
}

fn checker_indices() -> Vec<u8> {
    let mut indices = Vec::with_capacity((SIZE * SIZE) as usize);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let border = x == 0 || y == 0 || x == SIZE - 1 || y == SIZE - 1;
            let diagonal = x == y || x + y == SIZE - 1;
            let fill = ((x / 4) + (y / 4)) % 2 == 0;
            indices.push(if border || diagonal {
                2
            } else if fill {
                1
            } else {
                0
            });
        }
    }
    indices
}

engine::run!(PaletteSprite);

```

### Source File: Thin native wrapper

`examples/palette-sprite/src/main.rs`

```rust
//! Native launcher for the shared palette-sprite example.

engine::run!(palette_sprite::PaletteSprite);

```
