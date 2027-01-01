+++
title = "Blend and Clip"
description = "Demonstrates blend modes, clipping, and color effects on items and layers."
template = "example.html"
[extra]
generated_by = "docs-generator"
package = "blend-clip"
wasm = true
+++

Demonstrates blend modes, clipping, and color effects on items and layers.

## What To Expect

Rows of sprites, text, and a mesh compare blend modes, color transforms, and clipping regions.

## What This Teaches

- Per-item blend modes and custom weights
- Flash, grayscale, and invert color transforms
- Layer and item clips in local/screen spaces

## Portable Source

The shared `Game` implementation uses `engine::prelude::*`. Host launchers and generated web artifacts package that same game code; they do not fork gameplay logic.

## Run In Browser

<div class="example-runner" data-example="blend-clip">
  <canvas id="engine-canvas" tabindex="0" aria-label="Blend and Clip canvas"></canvas>
</div>

Runtime diagnostics are reported in the developer console.

## Run It From The Repository

This example lives in the engine's repository, with its files under `examples/`. To run it on your machine, clone the repository and run the commands in its folder. There, `cargo rge` runs the repository's own copy of `rge-cli`, so it needs no install. To make a game of your own, follow the [Quick Start](@/quick-start/_index.md) instead.

```bash
git clone https://github.com/jefersondaniel/retro-game-engine.git
cd retro-game-engine
cargo run -p blend-clip --features native
cargo build -p blend-clip --features libretro --lib
cargo rge apk -p blend-clip --run
cargo rge ios -p blend-clip --run
cargo rge web -p blend-clip --serve
```

For the browser, `cargo rge web --serve` builds the example with its files into `target/rge-web/<package>/` and serves it at `http://127.0.0.1:3000/`. It needs the `wasm-bindgen` CLI at the version the repository's `Cargo.lock` pins, and prints the line that installs it when it is missing.

For libretro, load `target/debug/libblend_clip.so` in RetroArch on Linux, with an empty `.rge` file at the repository's top folder as the content: the examples load their files by paths such as `examples/assets/...` from there. See [Libretro](@/advanced/libretro.md) for frontend launch, Flatpak access, other operating systems and controls.

For Android, connect a device with USB debugging enabled; `cargo rge apk --run` packages the example with its files, installs and starts the APK through `adb`, and `adb logcat -s engine` shows host reports. See [Android app support](@/advanced/android.md) for requirements and touch and Back key behavior.

For iOS, run `cargo rge ios --run` on a Mac with Xcode; it builds the app into `target/rge-ios/<package>/`, then boots an iOS Simulator, installs, and launches it. See [iOS app support](@/advanced/ios.md) for physical devices, touch, and console output.

## Troubleshooting

- `wasm-bindgen` missing or another version: run the `cargo install` line `cargo rge web` prints.
- Asset 404s in the browser: the example's `[package.metadata.rge]` must list the folder its paths start with.
## Source Files

Start with the expanded shared `Game` implementation. The page turns each rendered source section into an accessible disclosure when JavaScript is available; without JavaScript, all syntax-highlighted source remains visible.

### Source File: Shared game logic (start here)

`examples/blend-clip/src/lib.rs`

```rust
//! Demonstrates blend modes, clipping, and color effects on items and layers.

#![allow(dead_code)]

use engine::prelude::*;

const WIDTH: u32 = 640;
const HEIGHT: u32 = 360;
const FONT_PATH: &str = "examples/assets/kenney-fonts/Fonts/Kenney Pixel.ttf";

pub struct BlendClip {
    clipped_bar: ItemId,
    clipped_text: ItemId,
    layer: LayerId,
}

impl Game for BlendClip {
    fn config() -> GameConfig {
        GameConfig {
            title: "Blend and Clip",
            internal_resolution: uvec2(WIDTH, HEIGHT),
            ..GameConfig::default()
        }
    }

    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        ctx.renderer.set_clear_color(Color::rgb(0.03, 0.03, 0.06));
        let pixel = ctx
            .renderer
            .create_image(ImageData::rgba8(1, 1, vec![255, 255, 255, 255])?)?;
        let layer = ctx.renderer.create_layer(LayerConfig { priority: 0 })?;
        let group_layer = ctx.renderer.create_layer(LayerConfig { priority: 10 })?;
        let font = ctx.assets.load_ttf(FONT_PATH);
        ctx.renderer.set_layer_clip(
            group_layer,
            LayerClip::screen_xywh(380.0, 40.0, 180.0, 116.0)?,
        )?;

        for (index, (label, label_x, mode, color)) in [
            (
                "Alpha",
                40.0,
                BlendMode::Alpha,
                Color::rgba(0.3, 0.75, 1.0, 0.62),
            ),
            (
                "Add + flash",
                140.0,
                BlendMode::Add,
                Color::rgba(0.2, 0.9, 0.4, 0.58),
            ),
            (
                "Subtract + invert",
                240.0,
                BlendMode::Subtract,
                Color::rgba(0.9, 0.2, 0.2, 0.55),
            ),
            (
                "Multiply + gray",
                340.0,
                BlendMode::Multiply,
                Color::rgba(1.0, 0.75, 0.2, 0.85),
            ),
            (
                "Custom weights",
                440.0,
                BlendMode::alpha_src_dst_u8(128, 128),
                Color::rgba(1.0, 0.2, 0.9, 0.9),
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let color_transform = match index {
                1 => ColorTransform::flash(Color::rgb(0.2, 0.35, 0.05)),
                2 => ColorTransform::inverted(),
                3 => ColorTransform::grayscale(0.7),
                _ => ColorTransform::identity(),
            };
            ctx.renderer.create_text(
                TextInit::new(font, layer)
                    .text(label)
                    .font_size_px(16)
                    .position(vec2(label_x, 34.0))
                    .color(Color::rgba(0.82, 0.88, 1.0, 0.95)),
            )?;
            ctx.renderer.create_sprite(
                SpriteSource::Image(pixel),
                SpriteInit::new(layer)
                    .position(vec2(label_x, 58.0))
                    .scale(vec2(110.0, 72.0))
                    .color_mod(Color::rgba(0.1, 0.1, 0.18, 1.0)),
            )?;
            ctx.renderer.create_sprite(
                SpriteSource::Image(pixel),
                SpriteInit::new(layer)
                    .position(vec2(label_x + 28.0, 74.0 + index as f32 * 3.0))
                    .scale(vec2(95.0, 62.0))
                    .rotation(0.25)
                    .color_mod(color)
                    .color_transform(color_transform)
                    .blend(mode),
            )?;
        }

        let clipped_bar = ctx.renderer.create_sprite(
            SpriteSource::Image(pixel),
            SpriteInit::new(layer)
                .position(vec2(60.0, 210.0))
                .scale(vec2(220.0, 34.0))
                .color_mod(Color::rgb(0.95, 0.72, 0.2))
                .clip(ItemClip::screen_xywh(60.0, 210.0, 132.0, 34.0)?),
        )?;

        ctx.renderer.create_sprite(
            SpriteSource::Image(pixel),
            SpriteInit::new(group_layer)
                .position(vec2(352.0, 56.0))
                .scale(vec2(110.0, 80.0))
                .color_mod(Color::rgba(0.2, 0.8, 1.0, 0.7)),
        )?;
        ctx.renderer.create_mesh(
            MeshInit::new(
                group_layer,
                MeshSource::Image(pixel),
                MeshGeometry::indexed_triangles(
                    vec![
                        MeshVertex::new(
                            vec2(476.0, 52.0),
                            Vec2::ZERO,
                            Color::rgba(1.0, 0.4, 0.2, 0.85),
                        ),
                        MeshVertex::new(
                            vec2(606.0, 78.0),
                            Vec2::ZERO,
                            Color::rgba(1.0, 0.4, 0.2, 0.85),
                        ),
                        MeshVertex::new(
                            vec2(508.0, 174.0),
                            Vec2::ZERO,
                            Color::rgba(1.0, 0.4, 0.2, 0.85),
                        ),
                    ],
                    vec![0, 1, 2],
                )?,
            )
            .blend(BlendMode::Add),
        )?;

        ctx.renderer.create_sprite(
            SpriteSource::Image(pixel),
            SpriteInit::new(layer)
                .position(vec2(36.0, 264.0))
                .scale(vec2(568.0, 46.0))
                .color_mod(Color::rgb(0.42, 0.05, 0.12)),
        )?;
        ctx.renderer.create_sprite(
            SpriteSource::Image(pixel),
            SpriteInit::new(layer)
                .position(vec2(36.0, 287.0))
                .scale(vec2(568.0, 23.0))
                .color_mod(Color::rgb(0.04, 0.14, 0.36)),
        )?;
        let clipped_text = ctx.renderer.create_text(
            TextInit::new(font, layer)
                .text("ADD BLEND TEXT: clips clear after 3 seconds")
                .font_size_px(28)
                .position(vec2(44.0, 278.0))
                .color(Color::rgba(0.45, 0.85, 1.0, 0.95))
                .color_transform(ColorTransform::flash(Color::rgb(0.05, 0.1, 0.25)))
                .blend(BlendMode::Add)
                .clip(ItemClip::screen_xywh(36.0, 264.0, 344.0, 46.0)?),
        )?;

        Ok(Self {
            clipped_bar,
            clipped_text,
            layer: group_layer,
        })
    }

    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        // Fade the group layer to black and back, then to white and back.
        // Its additive triangle fades with it, and the layer is never rebuilt.
        let cycle = (ctx.frame % 480) as f32 / 240.0;
        let (target, phase) = if cycle < 1.0 {
            (Color::BLACK, cycle)
        } else {
            (Color::WHITE, cycle - 1.0)
        };
        let amount = 1.0 - (phase * 2.0 - 1.0).abs();
        ctx.renderer
            .set_layer_color(self.layer, LayerColor::fade_to(target, amount))?;

        if ctx.frame == 180 {
            ctx.renderer
                .update_sprite(self.clipped_bar, SpriteMutation::new().clear_clip())?;
            ctx.renderer
                .update_text(self.clipped_text, TextMutation::new().clear_clip())?;
            ctx.renderer.clear_layer_clip(self.layer)?;
        }
        Ok(())
    }
}

engine::run!(BlendClip);

```

### Source File: Thin native wrapper

`examples/blend-clip/src/main.rs`

```rust
//! Native launcher for the shared blend-clip example.

engine::run!(blend_clip::BlendClip);

```
