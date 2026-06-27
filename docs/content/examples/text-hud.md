+++
title = "Text HUD"
description = "Renders and updates HUD text from a Kenney TTF font."
template = "example.html"
[extra]
package = "text-hud"
wasm = true
native = true
mobile = false
libretro = false
+++

Renders and updates HUD text from a Kenney TTF font.

## Host Support

| Host | Status |
|---|---|
| Web / wasm | Supported by current verification |
| Native desktop | Supported by current verification |
| Mobile | Not a visible runtime yet: The mobile host runner is compile-only in plan 0006. |
| Libretro | Not a visible runtime yet: The libretro host runner is compile-only in plan 0006. |

## Run In Browser

<div class="example-runner" data-example="text-hud">
  <canvas id="engine-canvas" tabindex="0" aria-label="Text HUD canvas"></canvas>
  <p class="runner-note">Gallery artifacts are generated for deployment. Locally, build them with `./scripts/build_wasm_gallery.sh text-hud` or use the shared shell commands below.</p>
</div>

Browser audio and keyboard input require a user gesture. Click or focus the canvas before testing controls. Runtime diagnostics are reported in the developer console.

## Local Commands

```bash
cargo run -p text-hud --features native
cargo build --target wasm32-unknown-unknown -p text-hud --lib
wasm-bindgen --target web --out-dir examples/wasm/target --out-name wasm_example target/wasm32-unknown-unknown/debug/text_hud.wasm
python3 -m http.server 3000 --bind 0.0.0.0 --directory .
```

For wasm, open `http://localhost:3000/examples/wasm/` after serving the workspace root. Serving the root keeps paths such as `/examples/assets/...` valid.

## Troubleshooting

- Missing `wasm_example.js`: run the wasm build and `wasm-bindgen` commands above.
- Asset 404s: serve the workspace root, not only the shell directory.
- Silent browser audio: interact with the page/canvas and trigger the sound again; pre-unlock sounds are suppressed rather than queued.
- Mobile and libretro entries are compile seams until those runtimes have visible verification.

## Source Tabs

The shared `Game` implementation is listed first. Thin host wrappers and helper modules are separated so game logic is not confused with packaging code.

### Source Tab: Shared game logic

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
                .text("TTF glyphs are cached into reusable atlas pages.")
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

### Source Tab: Thin native wrapper

`examples/text-hud/src/main.rs`

```rust
//! Native launcher for the shared text-hud example.

engine::run!(text_hud::TextHud);

```
