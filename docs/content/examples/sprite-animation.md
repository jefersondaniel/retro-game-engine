+++
title = "Sprite Animation"
description = "Animates a sprite by cycling hard-coded sprite regions from a Kenney sprite sheet."
template = "example.html"
[extra]
generated_by = "docs-generator"
package = "sprite-animation"
wasm = true
+++

Animates a sprite by cycling hard-coded sprite regions from a Kenney sprite sheet.

## What To Expect

A character sprite cycles through three frames from one sprite sheet without recreating the retained item.

## What This Teaches

- Creating a sprite sheet and validated regions
- Time-based animation with bounded `dt`
- Changing a sprite through source mutation

## Portable Source

The shared `Game` implementation uses `engine::prelude::*`. Host launchers and generated web artifacts package that same game code; they do not fork gameplay logic.

## Run In Browser

<div class="example-runner" data-example="sprite-animation">
  <canvas id="engine-canvas" tabindex="0" aria-label="Sprite Animation canvas"></canvas>
</div>

Runtime diagnostics are reported in the developer console.

## Run It From The Repository

This example lives in the engine's repository, with its files under `examples/`. To run it on your machine, clone the repository and run the commands in its folder. There, `cargo rge` runs the repository's own copy of `rge-cli`, so it needs no install. To make a game of your own, follow the [Quick Start](@/quick-start/_index.md) instead.

```bash
git clone https://github.com/jefersondaniel/retro-game-engine.git
cd retro-game-engine
cargo run -p sprite-animation --features native
cargo build -p sprite-animation --features libretro --lib
cargo rge apk -p sprite-animation --run
cargo rge ios -p sprite-animation --run
cargo rge web -p sprite-animation --serve
```

For the browser, `cargo rge web --serve` builds the example with its files into `target/rge-web/<package>/` and serves it at `http://127.0.0.1:3000/`. It needs the `wasm-bindgen` CLI at the version the repository's `Cargo.lock` pins, and prints the line that installs it when it is missing.

For libretro, load `target/debug/libsprite_animation.so` in RetroArch on Linux, with an empty `.rge` file at the repository's top folder as the content: the examples load their files by paths such as `examples/assets/...` from there. See [Libretro](@/advanced/libretro.md) for frontend launch, Flatpak access, other operating systems and controls.

For Android, connect a device with USB debugging enabled; `cargo rge apk --run` packages the example with its files, installs and starts the APK through `adb`, and `adb logcat -s engine` shows host reports. See [Android app support](@/advanced/android.md) for requirements and touch and Back key behavior.

For iOS, run `cargo rge ios --run` on a Mac with Xcode; it builds the app into `target/rge-ios/<package>/`, then boots an iOS Simulator, installs, and launches it. See [iOS app support](@/advanced/ios.md) for physical devices, touch, and console output.

## Troubleshooting

- `wasm-bindgen` missing or another version: run the `cargo install` line `cargo rge web` prints.
- Asset 404s in the browser: the example's `[package.metadata.rge]` must list the folder its paths start with.
## Source Files

Start with the expanded shared `Game` implementation. The page turns each rendered source section into an accessible disclosure when JavaScript is available; without JavaScript, all syntax-highlighted source remains visible.

### Source File: Shared game logic (start here)

`examples/sprite-animation/src/lib.rs`

```rust
//! Animates a sprite by cycling hard-coded sprite regions from a Kenney sprite sheet.

#![allow(dead_code)]

use std::time::Duration;

use engine::prelude::*;

const WIDTH: u32 = 640;
const HEIGHT: u32 = 360;
const SHEET_PATH: &str =
    "examples/assets/kenney-new-platformer-pack/spritesheets/spritesheet-characters-default.png";

const FRAME_RECTS: &[(u32, u32, u32, u32)] = &[
    // character_yellow_idle, character_yellow_walk_a, character_yellow_walk_b.
    (774, 645, 128, 128),
    (129, 774, 128, 128),
    (258, 774, 128, 128),
];

pub struct SpriteAnimation {
    _sprite_sheet: SpriteSheet,
    frames: Vec<SpriteRegion>,
    sprite: ItemId,
    frame_index: usize,
    frame_time: Duration,
}

impl Game for SpriteAnimation {
    fn config() -> GameConfig {
        GameConfig {
            title: "Sprite Animation",
            internal_resolution: uvec2(WIDTH, HEIGHT),
            ..GameConfig::default()
        }
    }

    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        ctx.renderer.set_clear_color(Color::rgb(0.06, 0.05, 0.10));

        let sheet = ctx.assets.load_image(SHEET_PATH);
        let sprite_sheet = ctx.renderer.create_sprite_sheet(sheet)?;
        let frames = FRAME_RECTS
            .iter()
            .map(|&(x, y, width, height)| {
                let rect = SpriteRegionRect::new(x, y, width, height)?;
                ctx.renderer.sprite_region(&sprite_sheet, rect)
            })
            .collect::<anyhow::Result<Vec<_>>>()?;

        let layer = ctx.renderer.create_layer(LayerConfig { priority: 0 })?;
        let sprite = ctx.renderer.create_sprite(
            SpriteSource::SpriteRegion(frames[0]),
            SpriteInit::new(layer).position(vec2(256.0, 116.0)),
        )?;

        Ok(Self {
            _sprite_sheet: sprite_sheet,
            frames,
            sprite,
            frame_index: 0,
            frame_time: Duration::ZERO,
        })
    }

    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        self.frame_time += ctx.dt.min(Duration::from_millis(100));
        if self.frame_time >= Duration::from_millis(160) {
            self.frame_time = Duration::ZERO;
            self.frame_index = (self.frame_index + 1) % self.frames.len();

            ctx.renderer.update_sprite(
                self.sprite,
                SpriteMutation::new()
                    .source(SpriteSource::SpriteRegion(self.frames[self.frame_index])),
            )?;
        }

        Ok(())
    }
}

engine::run!(SpriteAnimation);

```

### Source File: Thin native wrapper

`examples/sprite-animation/src/main.rs`

```rust
//! Native launcher for the shared sprite-animation example.

engine::run!(sprite_animation::SpriteAnimation);

```
