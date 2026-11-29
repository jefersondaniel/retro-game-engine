+++
title = "Text HUD"
description = "Renders and updates HUD text from a Kenney TTF font."
template = "example.html"
[extra]
generated_by = "docs-generator"
package = "text-hud"
wasm = true
+++

Renders and updates HUD text from a Kenney TTF font.

## What To Expect

HUD labels render from one TTF font; the score updates periodically, and one label moves with fractional positioning and starts blinking after three seconds.

## What This Teaches

- Pending TTF font use in retained text
- Alignment, wrapping, filtering, and text snapping
- Updating text content, position, and visibility without recreating the item

## Portable Source

The shared `Game` implementation uses only `engine::prelude::*`. Host launchers and generated web artifacts package that same game code; they do not fork gameplay logic.

## Run In Browser

<div class="example-runner" data-example="text-hud">
  <canvas id="engine-canvas" tabindex="0" aria-label="Text HUD canvas"></canvas>
  <p class="runner-note">Gallery artifacts are generated for deployment. Locally, build them with <code>./scripts/build_wasm_gallery.sh text-hud</code> or use the shared shell commands below.</p>
</div>

Runtime diagnostics are reported in the developer console.

## Local Commands

```bash
cargo run -p text-hud --features native
cargo build -p text-hud --features libretro --lib
scripts/android/build_apk.sh -p text-hud --assets examples/assets --run
scripts/ios/build_app.sh -p text-hud --assets examples/assets --run
cargo build --target wasm32-unknown-unknown -p text-hud --lib
wasm-bindgen --target web --out-dir examples/wasm/target --out-name wasm_example target/wasm32-unknown-unknown/debug/text_hud.wasm
python3 -m http.server 3000 --bind 0.0.0.0 --directory .
```

For wasm, open `http://localhost:3000/examples/wasm/` after serving the workspace root. Serving the root keeps paths such as `/examples/assets/...` valid.

For libretro, load `target/debug/libtext_hud.so` in RetroArch on Linux. Use an `.rge` marker at the workspace root so example assets resolve. See [Libretro](@/advanced/libretro.md) for frontend launch, Flatpak access, other operating systems and controls.

For Android, connect a device with USB debugging enabled; the script installs and starts the APK through `adb`, and `adb logcat -s engine` shows host reports. See [Android app support](@/advanced/android.md) for requirements and touch and Back key behavior.

For iOS, run the script on a Mac with Xcode; it builds the app, then boots the iOS Simulator, installs, and launches it. See [iOS app support](@/advanced/ios.md) for physical devices, touch, and console output.

## Troubleshooting

- Missing `wasm_example.js`: run the wasm build and `wasm-bindgen` commands above.
- Asset 404s: serve the workspace root, not only the shell directory.
- Missing `python3`: use an equivalent static server that serves the workspace root.
## Source Files

Start with the expanded shared `Game` implementation. The page turns each rendered source section into an accessible disclosure when JavaScript is available; without JavaScript, all syntax-highlighted source remains visible.

### Source File: Shared game logic (start here)

`examples/text-hud/src/lib.rs`

```rust
//! Renders and updates HUD text from a Kenney TTF font.

#![allow(dead_code)]

use std::time::Duration;

use engine::prelude::*;

const WIDTH: u32 = 640;
const HEIGHT: u32 = 360;
const FONT_PATH: &str = "examples/assets/kenney-fonts/Fonts/Kenney Pixel.ttf";

pub struct TextHud {
    score_text: ItemId,
    prompt_text: ItemId,
    smooth_text: ItemId,
    elapsed: Duration,
    total_time: f32,
    score: u32,
}

impl Game for TextHud {
    fn config() -> GameConfig {
        GameConfig {
            title: "Text HUD",
            internal_resolution: uvec2(WIDTH, HEIGHT),
            ..GameConfig::default()
        }
    }

    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        ctx.renderer.set_clear_color(Color::rgb(0.04, 0.05, 0.08));

        let font = ctx.assets.load_ttf(FONT_PATH);
        let hud_layer = ctx.renderer.create_layer(LayerConfig { priority: 100 })?;

        let score_text = ctx.renderer.create_text(
            TextInit::new(font, hud_layer)
                .text("Score: 0000")
                .font_size_px(32)
                .position(vec2(24.0, 24.0))
                .color(Color::rgb(1.0, 0.92, 0.42)),
        )?;

        let prompt_text = ctx.renderer.create_text(
            TextInit::new(font, hud_layer)
                .text("TTF letters are prepared once and reused.")
                .font_size_px(20)
                .position(vec2(WIDTH as f32 * 0.5, 92.0))
                .color(Color::rgb(0.72, 0.86, 1.0))
                .options(
                    TextOptions::default()
                        .align(TextAlign::Center)
                        .max_width(420.0)
                        .filter(TextureFilter::Nearest),
                ),
        )?;

        let smooth_text = ctx.renderer.create_text(
            TextInit::new(font, hud_layer)
                .text("TextSnap::Never keeps this label moving smoothly.")
                .font_size_px(16)
                .position(vec2(64.25, 160.5))
                .color(Color::rgb(0.9, 0.72, 1.0))
                .options(TextOptions::default().snap(TextSnap::Never)),
        )?;

        Ok(Self {
            score_text,
            prompt_text,
            smooth_text,
            elapsed: Duration::ZERO,
            total_time: 0.0,
            score: 0,
        })
    }

    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        self.elapsed += ctx.dt.min(Duration::from_millis(100));
        self.total_time += ctx.dt.as_secs_f32().min(0.1);
        let smooth_x = 64.25 + (self.total_time * 2.0).sin() * 18.5;
        ctx.renderer.update_text(
            self.smooth_text,
            TextMutation::new().position(vec2(smooth_x, 160.5)),
        )?;

        if self.elapsed >= Duration::from_millis(250) {
            self.elapsed = Duration::ZERO;
            self.score = self.score.wrapping_add(25);

            ctx.renderer.update_text(
                self.score_text,
                TextMutation::new().text(format!("Score: {:04}", self.score % 10_000)),
            )?;
        }

        // A blinking label: hidden items keep their place and cost nothing to
        // draw, so toggling `visible` beats destroying and recreating text.
        let blink_on = (self.total_time * 2.0).fract() < 0.5;
        ctx.renderer.update_text(
            self.smooth_text,
            TextMutation::new().visible(blink_on || self.total_time < 3.0),
        )?;

        if ctx.frame == 180 {
            ctx.renderer.update_text(
                self.prompt_text,
                TextMutation::new()
                    .text("The same retained text item updates without reloading the font."),
            )?;
        }

        Ok(())
    }
}

engine::run!(TextHud);

```

### Source File: Thin native wrapper

`examples/text-hud/src/main.rs`

```rust
//! Native launcher for the shared text-hud example.

engine::run!(text_hud::TextHud);

```
