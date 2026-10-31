+++
title = "Bouncing Sprite"
description = "Loads shared Kenney sprite and audio assets for an interactive bounce demo."
template = "example.html"
[extra]
generated_by = "docs-generator"
package = "bouncing-sprite"
wasm = true
+++

Loads shared Kenney sprite and audio assets for an interactive bounce demo.

## What To Expect

A flag sprite moves and bounces inside the logical viewport. A jump sound plays when it reaches an edge.

## Controls

- Arrow keys change movement direction
- Space toggles between slow and fast movement
- Hold the primary pointer button to move the sprite under the pointer

## What This Teaches

- Submit-and-forget image and sound loading
- Creating and mutating one retained sprite
- Direct player and logical pointer snapshots

## Portable Source

The shared `Game` implementation uses only `engine::prelude::*`. Host launchers and generated web artifacts package that same game code; they do not fork gameplay logic.

## Run In Browser

<div class="example-runner" data-example="bouncing-sprite">
  <canvas id="engine-canvas" tabindex="0" aria-label="Bouncing Sprite canvas"></canvas>
  <p class="runner-note">Gallery artifacts are generated for deployment. Locally, build them with <code>./scripts/build_wasm_gallery.sh bouncing-sprite</code> or use the shared shell commands below.</p>
</div>

Click or focus the canvas before testing controls or audio. Runtime diagnostics are reported in the developer console.

## Local Commands

```bash
cargo run -p bouncing-sprite --features native
cargo build -p bouncing-sprite --features libretro --lib
scripts/android/build_apk.sh -p bouncing-sprite --assets examples/assets --run
scripts/ios/build_app.sh -p bouncing-sprite --assets examples/assets --run
cargo build --target wasm32-unknown-unknown -p bouncing-sprite --lib
wasm-bindgen --target web --out-dir examples/wasm/target --out-name wasm_example target/wasm32-unknown-unknown/debug/bouncing_sprite.wasm
python3 -m http.server 3000 --bind 0.0.0.0 --directory .
```

For wasm, open `http://localhost:3000/examples/wasm/` after serving the workspace root. Serving the root keeps paths such as `/examples/assets/...` valid.

For libretro, load `target/debug/libbouncing_sprite.so` in RetroArch on Linux. Use an `.rge` marker at the workspace root so example assets resolve. See [Libretro platform support](/advanced/libretro/) for frontend launch, Flatpak access, other operating systems and controls.

For Android, connect a device with USB debugging enabled; the script installs and starts the APK through `adb`, and `adb logcat -s engine` shows host reports. See [Android app support](/advanced/android/) for requirements and touch and Back key behavior.

For iOS, run the script on a Mac with Xcode; it builds the app, then boots the iOS Simulator, installs, and launches it. See [iOS app support](/advanced/ios/) for physical devices, touch, and console output.

## Troubleshooting

- Missing `wasm_example.js`: run the wasm build and `wasm-bindgen` commands above.
- Asset 404s: serve the workspace root, not only the shell directory.
- Missing `python3`: use an equivalent static server that serves the workspace root.
- Silent browser audio: click, tap, or press a key on the page first. Looping music requested earlier starts then; one-shot sounds requested before the unlock are dropped, so trigger them again.
## Source Files

Start with the expanded shared `Game` implementation. The page turns each rendered source section into an accessible disclosure when JavaScript is available; without JavaScript, all syntax-highlighted source remains visible.

### Source File: Shared game logic (start here)

`examples/bouncing-sprite/src/lib.rs`

```rust
//! Loads shared Kenney sprite and audio assets for an interactive bounce demo.

#![allow(dead_code)]

use engine::prelude::*;

const WIDTH: u32 = 640;
const HEIGHT: u32 = 360;
const SPRITE_PATH: &str =
    "examples/assets/kenney-new-platformer-pack/sprites/tiles/default/flag_yellow_a.png";
const JUMP_SOUND_PATH: &str = "examples/assets/kenney-new-platformer-pack/sounds/sfx_jump.ogg";
const KEYBOARD_BINDINGS: &[KeyboardBinding] = &[
    KeyboardBinding::player(KeyboardKey::ArrowLeft, PlayerId::P1, PlayerButton::Left),
    KeyboardBinding::player(KeyboardKey::ArrowRight, PlayerId::P1, PlayerButton::Right),
    KeyboardBinding::player(KeyboardKey::ArrowUp, PlayerId::P1, PlayerButton::Up),
    KeyboardBinding::player(KeyboardKey::ArrowDown, PlayerId::P1, PlayerButton::Down),
    KeyboardBinding::player(KeyboardKey::Space, PlayerId::P1, PlayerButton::A),
];

pub struct BouncingSprite {
    image: Image,
    jump_sound: Sound,
    sprite: ItemId,
    position: Vec2,
    velocity: Vec2,
    scale: f32,
    speed: f32,
}

impl Game for BouncingSprite {
    fn config() -> GameConfig {
        GameConfig {
            title: "Bouncing Sprite",
            internal_resolution: uvec2(WIDTH, HEIGHT),
            input: InputConfig::default().with_keyboard(KEYBOARD_BINDINGS),
            ..GameConfig::default()
        }
    }

    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        ctx.renderer.set_clear_color(Color::rgb(0.04, 0.07, 0.12));

        let image = ctx.assets.load_image(SPRITE_PATH);
        let jump_sound = ctx.assets.load_audio(JUMP_SOUND_PATH);
        let layer = ctx.renderer.create_layer(LayerConfig { priority: 0 })?;
        let sprite = ctx.renderer.create_sprite(
            SpriteSource::Image(image),
            SpriteInit::new(layer).position(vec2(48.0, 48.0)),
        )?;

        Ok(Self {
            image,
            jump_sound,
            sprite,
            position: vec2(48.0, 48.0),
            velocity: vec2(110.0, 82.0),
            scale: 1.0,
            speed: 140.0,
        })
    }

    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        let dt = ctx.dt.as_secs_f32().min(0.05);

        let p1 = ctx.input.players().p1();
        if p1.a().pressed() {
            self.speed = if self.speed < 200.0 { 260.0 } else { 140.0 };
        }

        let direction = vec2(
            player_axis(p1.left(), p1.right()),
            player_axis(p1.up(), p1.down()),
        );
        if direction != Vec2::ZERO {
            self.velocity = direction.normalize() * self.speed;
        }

        if ctx.input.pointer().primary().is_down() {
            if let Some(position) = ctx.input.pointer().position() {
                let (sprite_width, sprite_height) = ctx
                    .renderer
                    .image_dimensions(self.image)?
                    .unwrap_or((16, 16));
                let sprite_size = vec2(sprite_width as f32, sprite_height as f32);
                self.position = position - sprite_size * self.scale * 0.5;
            }
        }

        self.position += self.velocity * dt;

        if let Some((sprite_width, sprite_height)) = ctx.renderer.image_dimensions(self.image)? {
            let max = vec2(
                WIDTH as f32 - sprite_width as f32 * self.scale,
                HEIGHT as f32 - sprite_height as f32 * self.scale,
            );
            let mut bounced = false;

            if self.position.x <= 0.0 || self.position.x >= max.x {
                self.position.x = self.position.x.clamp(0.0, max.x.max(0.0));
                self.velocity.x = -self.velocity.x;
                bounced = true;
            }
            if self.position.y <= 0.0 || self.position.y >= max.y {
                self.position.y = self.position.y.clamp(0.0, max.y.max(0.0));
                self.velocity.y = -self.velocity.y;
                bounced = true;
            }
            if bounced {
                ctx.audio.play(self.jump_sound, PlayParams::default())?;
            }
        }

        ctx.renderer.update_sprite(
            self.sprite,
            SpriteMutation::new()
                .position(self.position)
                .scale_uniform(self.scale),
        )
    }
}

fn player_axis(negative: ButtonState, positive: ButtonState) -> f32 {
    let mut axis = 0.0;
    if negative.is_down() {
        axis -= 1.0;
    }
    if positive.is_down() {
        axis += 1.0;
    }
    axis
}

engine::run!(BouncingSprite);

```

### Source File: Thin native wrapper

`examples/bouncing-sprite/src/main.rs`

```rust
//! Native launcher for the shared bouncing-sprite example.

engine::run!(bouncing_sprite::BouncingSprite);

```
