+++
title = "Logical Viewport"
description = "Demonstrates runtime logical viewport changes, projection, and pointer mapping."
template = "example.html"
[extra]
generated_by = "docs-generator"
package = "logical-viewport"
wasm = true
+++

Demonstrates runtime logical viewport changes, projection, and pointer mapping.

## What To Expect

A framed scene and HUD report the active logical viewport and pointer coordinates while projection modes change.

## Controls

- Press V to cycle logical viewport modes
- Move the pointer across projected content and letterbox bars
- Resize the window or browser area to observe fitting

## What This Teaches

- Runtime logical viewport mutation
- Letterbox and integer-scale projection
- Inside-only logical pointer mapping and next-frame input timing

## Portable Source

The shared `Game` implementation uses only `engine::prelude::*`. Host launchers and generated web artifacts package that same game code; they do not fork gameplay logic.

## Run In Browser

<div class="example-runner" data-example="logical-viewport">
  <canvas id="engine-canvas" tabindex="0" aria-label="Logical Viewport canvas"></canvas>
  <p class="runner-note">Gallery artifacts are generated for deployment. Locally, build them with <code>./scripts/build_wasm_gallery.sh logical-viewport</code> or use the shared shell commands below.</p>
</div>

Click or focus the canvas before testing controls or audio. Runtime diagnostics are reported in the developer console.

## Local Commands

```bash
cargo run -p logical-viewport --features native
cargo build -p logical-viewport --features libretro --lib
scripts/android/build_apk.sh -p logical-viewport --assets examples/assets --run
scripts/ios/build_app.sh -p logical-viewport --assets examples/assets --run
cargo build --target wasm32-unknown-unknown -p logical-viewport --lib
wasm-bindgen --target web --out-dir examples/wasm/target --out-name wasm_example target/wasm32-unknown-unknown/debug/logical_viewport.wasm
python3 -m http.server 3000 --bind 0.0.0.0 --directory .
```

For wasm, open `http://localhost:3000/examples/wasm/` after serving the workspace root. Serving the root keeps paths such as `/examples/assets/...` valid.

For libretro, load `target/debug/liblogical_viewport.so` in RetroArch on Linux. Use an `.rge` marker at the workspace root so example assets resolve. See [Libretro platform support](/advanced/libretro/) for frontend launch, Flatpak access, other operating systems and controls.

For Android, connect a device with USB debugging enabled; the script installs and starts the APK through `adb`, and `adb logcat -s engine` shows host reports. See [Android app support](/advanced/android/) for requirements and touch and Back key behavior.

For iOS, run the script on a Mac with Xcode; it builds the app, then boots the iOS Simulator, installs, and launches it. See [iOS app support](/advanced/ios/) for physical devices, touch, and console output.

## Troubleshooting

- Missing `wasm_example.js`: run the wasm build and `wasm-bindgen` commands above.
- Asset 404s: serve the workspace root, not only the shell directory.
- Missing `python3`: use an equivalent static server that serves the workspace root.
## Source Files

Start with the expanded shared `Game` implementation. The page turns each rendered source section into an accessible disclosure when JavaScript is available; without JavaScript, all syntax-highlighted source remains visible.

### Source File: Shared game logic (start here)

`examples/logical-viewport/src/lib.rs`

```rust
//! Demonstrates runtime logical viewport changes, projection, and pointer mapping.

#![allow(dead_code)]

use engine::prelude::*;

const WIDTH: u32 = 320;
const HEIGHT: u32 = 180;
const FONT_PATH: &str = "examples/assets/kenney-fonts/Fonts/Kenney Pixel.ttf";
const TOGGLE_VIEWPORT: &str = "toggle_viewport";

const KEYBOARD_BINDINGS: &[KeyboardBinding] = &[KeyboardBinding::player(
    KeyboardKey::KeyV,
    PlayerId::P1,
    PlayerButton::A,
)];
const ACTION_BINDINGS: &[ActionBinding] = &[ActionBinding::player(
    TOGGLE_VIEWPORT,
    PlayerId::P1,
    PlayerButton::A,
)];

#[derive(Clone, Copy)]
struct ViewportMode {
    label: &'static str,
    viewport: ViewportConfig,
}

fn viewport_modes() -> [ViewportMode; 2] {
    [
        ViewportMode {
            label: "320x180 Letterbox",
            viewport: ViewportConfig::letterbox(uvec2(WIDTH, HEIGHT)),
        },
        ViewportMode {
            label: "426x240 IntegerScale",
            viewport: ViewportConfig::integer_scale(uvec2(426, 240)),
        },
    ]
}

pub struct LogicalViewport {
    mode: usize,
    top: ItemId,
    bottom: ItemId,
    left: ItemId,
    right: ItemId,
    corners: [ItemId; 4],
    center: ItemId,
    pointer_text: ItemId,
    status_text: ItemId,
    status: String,
    last_pointer_text: String,
    last_status_text: String,
}

impl Game for LogicalViewport {
    fn config() -> GameConfig {
        GameConfig {
            title: "Logical Viewport",
            internal_resolution: uvec2(WIDTH, HEIGHT),
            projection: Projection::Letterbox,
            input: InputConfig::default()
                .with_keyboard(KEYBOARD_BINDINGS)
                .with_actions(ACTION_BINDINGS),
            ..GameConfig::default()
        }
    }

    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        ctx.renderer.set_clear_color(Color::rgb(0.03, 0.04, 0.07));

        let pixel = ctx
            .renderer
            .create_image(ImageData::rgba8(1, 1, vec![255, 255, 255, 255])?)?;
        let layer = ctx.renderer.create_layer(LayerConfig { priority: 0 })?;
        let hud_layer = ctx.renderer.create_layer(LayerConfig { priority: 10 })?;

        let top = add_rect(
            ctx,
            pixel,
            layer,
            vec2(0.0, 0.0),
            vec2(WIDTH as f32, 4.0),
            Color::rgb(0.95, 0.30, 0.28),
        )?;
        let bottom = add_rect(
            ctx,
            pixel,
            layer,
            vec2(0.0, HEIGHT as f32 - 4.0),
            vec2(WIDTH as f32, 4.0),
            Color::rgb(0.95, 0.30, 0.28),
        )?;
        let left = add_rect(
            ctx,
            pixel,
            layer,
            vec2(0.0, 0.0),
            vec2(4.0, HEIGHT as f32),
            Color::rgb(0.30, 0.70, 1.00),
        )?;
        let right = add_rect(
            ctx,
            pixel,
            layer,
            vec2(WIDTH as f32 - 4.0, 0.0),
            vec2(4.0, HEIGHT as f32),
            Color::rgb(0.30, 0.70, 1.00),
        )?;

        let mut corners = Vec::new();
        for (position, color) in [
            (vec2(12.0, 12.0), Color::rgb(1.00, 0.88, 0.18)),
            (
                vec2(WIDTH as f32 - 28.0, 12.0),
                Color::rgb(0.34, 1.00, 0.52),
            ),
            (
                vec2(12.0, HEIGHT as f32 - 28.0),
                Color::rgb(0.95, 0.42, 1.00),
            ),
            (
                vec2(WIDTH as f32 - 28.0, HEIGHT as f32 - 28.0),
                Color::rgb(0.28, 0.95, 1.00),
            ),
        ] {
            corners.push(add_rect(
                ctx,
                pixel,
                layer,
                position,
                vec2(16.0, 16.0),
                color,
            )?);
        }
        let corners = corners
            .try_into()
            .expect("logical viewport example creates exactly four corners");

        let center = add_rect(
            ctx,
            pixel,
            layer,
            vec2(WIDTH as f32 * 0.5 - 20.0, HEIGHT as f32 * 0.5 - 20.0),
            vec2(40.0, 40.0),
            Color::rgba(1.0, 1.0, 1.0, 0.18),
        )?;

        let font = ctx.assets.load_ttf(FONT_PATH);
        let status_text = ctx.renderer.create_text(
            TextInit::new(font, hud_layer)
                .text("Mode: 320x180 Letterbox | press V to toggle")
                .font_size_px(14)
                .position(vec2(WIDTH as f32 * 0.5, 16.0))
                .color(Color::rgb(0.76, 0.92, 1.0))
                .options(
                    TextOptions::default()
                        .align(TextAlign::Center)
                        .max_width(WIDTH as f32 - 20.0),
                ),
        )?;
        let pointer_text = ctx.renderer.create_text(
            TextInit::new(font, hud_layer)
                .text("Pointer: outside logical viewport")
                .font_size_px(18)
                .position(vec2(WIDTH as f32 * 0.5, HEIGHT as f32 - 28.0))
                .color(Color::rgb(1.0, 0.96, 0.72))
                .options(
                    TextOptions::default()
                        .align(TextAlign::Center)
                        .max_width(300.0),
                ),
        )?;

        Ok(Self {
            mode: 0,
            top,
            bottom,
            left,
            right,
            corners,
            center,
            pointer_text,
            status_text,
            status: "press V to toggle logical viewport".to_string(),
            last_pointer_text: String::new(),
            last_status_text: String::new(),
        })
    }

    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        if ctx.input.action(TOGGLE_VIEWPORT).pressed() {
            let modes = viewport_modes();
            let next_mode = (self.mode + 1) % modes.len();
            let next = modes[next_mode];
            match ctx.renderer.set_logical_viewport(next.viewport) {
                Ok(()) => {
                    self.mode = next_mode;
                    self.status = format!(
                        "mode: {}; render updates now, pointer sample updates next frame",
                        next.label
                    );
                    self.apply_layout(ctx, next.viewport.size)?;
                }
                Err(error) => {
                    self.status = format!("viewport change rejected: {error}");
                }
            }
        }

        let mode = viewport_modes()[self.mode];
        let max = ctx.renderer.max_logical_viewport_size();
        let status_text = format!(
            "Mode: {} | max {}x{} | {}",
            mode.label, max.x, max.y, self.status
        );
        if status_text != self.last_status_text {
            ctx.renderer.update_text(
                self.status_text,
                TextMutation::new().text(status_text.clone()),
            )?;
            self.last_status_text = status_text;
        }

        let text = match ctx.input.pointer().position() {
            Some(position) => format!("Pointer: x={:.1}, y={:.1}", position.x, position.y),
            None => "Pointer: outside logical viewport".to_string(),
        };
        if text != self.last_pointer_text {
            ctx.renderer
                .update_text(self.pointer_text, TextMutation::new().text(text.clone()))?;
            self.last_pointer_text = text;
        }
        Ok(())
    }
}

impl LogicalViewport {
    fn apply_layout(&self, ctx: &mut FrameContext<'_>, size: UVec2) -> anyhow::Result<()> {
        let width = size.x as f32;
        let height = size.y as f32;
        ctx.renderer.update_sprite(
            self.top,
            SpriteMutation::new()
                .position(vec2(0.0, 0.0))
                .scale(vec2(width, 4.0)),
        )?;
        ctx.renderer.update_sprite(
            self.bottom,
            SpriteMutation::new()
                .position(vec2(0.0, height - 4.0))
                .scale(vec2(width, 4.0)),
        )?;
        ctx.renderer.update_sprite(
            self.left,
            SpriteMutation::new()
                .position(vec2(0.0, 0.0))
                .scale(vec2(4.0, height)),
        )?;
        ctx.renderer.update_sprite(
            self.right,
            SpriteMutation::new()
                .position(vec2(width - 4.0, 0.0))
                .scale(vec2(4.0, height)),
        )?;
        for (corner, position) in self.corners.into_iter().zip([
            vec2(12.0, 12.0),
            vec2(width - 28.0, 12.0),
            vec2(12.0, height - 28.0),
            vec2(width - 28.0, height - 28.0),
        ]) {
            ctx.renderer
                .update_sprite(corner, SpriteMutation::new().position(position))?;
        }
        ctx.renderer.update_sprite(
            self.center,
            SpriteMutation::new().position(vec2(width * 0.5 - 20.0, height * 0.5 - 20.0)),
        )?;
        let text_options = TextOptions::default()
            .align(TextAlign::Center)
            .max_width((width - 20.0).max(20.0));
        ctx.renderer.update_text(
            self.status_text,
            TextMutation::new()
                .position(vec2(width * 0.5, 16.0))
                .options(text_options),
        )?;
        ctx.renderer.update_text(
            self.pointer_text,
            TextMutation::new()
                .position(vec2(width * 0.5, height - 28.0))
                .options(text_options),
        )?;
        Ok(())
    }
}

fn add_rect(
    ctx: &mut FrameContext<'_>,
    pixel: Image,
    layer: LayerId,
    position: Vec2,
    size: Vec2,
    color: Color,
) -> anyhow::Result<ItemId> {
    ctx.renderer.create_sprite(
        SpriteSource::Image(pixel),
        SpriteInit::new(layer)
            .position(position)
            .scale(size)
            .color_mod(color),
    )
}

engine::run!(LogicalViewport);

```

### Source File: Thin native wrapper

`examples/logical-viewport/src/main.rs`

```rust
//! Native launcher for the shared logical-viewport example.

engine::run!(logical_viewport::LogicalViewport);

```
