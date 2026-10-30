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

The shared `Game` implementation uses only `engine::prelude::*`. Host launchers and generated web artifacts package that same game code; they do not fork gameplay logic.

## Run In Browser

<div class="example-runner" data-example="palette-sprite">
  <canvas id="engine-canvas" tabindex="0" aria-label="Palette Sprite canvas"></canvas>
  <p class="runner-note">Gallery artifacts are generated for deployment. Locally, build them with <code>./scripts/build_wasm_gallery.sh palette-sprite</code> or use the shared shell commands below.</p>
</div>

Runtime diagnostics are reported in the developer console.

## Local Commands

```bash
cargo run -p palette-sprite --features native
cargo build -p palette-sprite --features libretro --lib
scripts/android/build_apk.sh -p palette-sprite --assets examples/assets --run
scripts/ios/build_app.sh -p palette-sprite --assets examples/assets --run
cargo build --target wasm32-unknown-unknown -p palette-sprite --lib
wasm-bindgen --target web --out-dir examples/wasm/target --out-name wasm_example target/wasm32-unknown-unknown/debug/palette_sprite.wasm
python3 -m http.server 3000 --bind 0.0.0.0 --directory .
```

For wasm, open `http://localhost:3000/examples/wasm/` after serving the workspace root. Serving the root keeps paths such as `/examples/assets/...` valid.

For libretro, load `target/debug/libpalette_sprite.so` in RetroArch on Linux. Use an `.rge` marker at the workspace root so example assets resolve. See [Libretro platform support](/advanced/libretro/) for frontend launch, Flatpak access, other operating systems and controls.

For Android, connect a device with USB debugging enabled; the script installs and starts the APK through `adb`, and `adb logcat -s engine` shows host reports. See [Android app support](/advanced/android/) for requirements and touch and Back key behavior.

For iOS, run the script on a Mac with Xcode; it builds the app, then boots the iOS Simulator, installs, and launches it. See [iOS app support](/advanced/ios/) for physical devices, touch, and console output.

## Troubleshooting

- Missing `wasm_example.js`: run the wasm build and `wasm-bindgen` commands above.
- Asset 404s: serve the workspace root, not only the shell directory.
- Missing `python3`: use an equivalent static server that serves the workspace root.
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
