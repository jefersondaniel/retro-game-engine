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

The flag starts moving diagonally. Click near the middle of the canvas and release. Let the flag reach an edge. The game reverses one direction of travel and asks for a sound. At a corner it reverses both directions and still asks for just one sound.

## Controls

- Tap Right and release. The flag keeps moving horizontally. Release before the edge so the next frame can keep the bounce.
- Tap Space with no arrow held. The flag keeps its pace. Tap Right again to apply the faster speed. Repeat to slow down.
- Hold the mouse button and drag. Each frame the game centers the flag on the pointer, then moves it a small step. Release to let it travel on its own.

## What This Teaches

- In [the shared source](#source-files), find `create_sprite` in `new`. Keep the returned ID so `update_sprite` can move that same flag each frame. See [Draw sprites](@/concepts/atlases-sprites.md) and [`SpriteMutation`](@/reference/sprite-mutation.md).
- Follow `speed` in `frame`. Space changes it once per press. Only a nonzero direction copies that speed into `velocity`. Compare [pressed and held buttons](@/concepts/input.md).
- Find `max`. The position marks the top left of the flag, so its rightmost position is the screen width minus the flag width. The game waits for image dimensions before testing edges.

## Portable Source

The shared `Game` implementation uses `engine::prelude::*`. Host launchers and generated web artifacts package that same game code; they do not fork gameplay logic.

## Run In Browser

<div class="example-runner" data-example="bouncing-sprite">
  <canvas id="engine-canvas" tabindex="0" aria-label="Bouncing Sprite canvas"></canvas>
</div>

Focus the canvas for keyboard controls. Click, tap or press a key to enable audio before testing a sound effect. Runtime diagnostics are reported in the developer console.

## Run It From The Repository

This example lives in the engine's repository, with its files under `examples/`. To run it on your machine, clone the repository and run the commands in its folder. There, `cargo rge` runs the repository's own copy of `rge-cli`, so it needs no install. To make a game of your own, follow the [Quick Start](@/quick-start/_index.md) instead.

```bash
git clone https://github.com/jefersondaniel/retro-game-engine.git
cd retro-game-engine
cargo run -p bouncing-sprite --features native
cargo build -p bouncing-sprite --features libretro --lib
cargo rge apk -p bouncing-sprite --run
cargo rge ios -p bouncing-sprite --run
cargo rge web -p bouncing-sprite --serve
```

For the browser, `cargo rge web --serve` builds the example with its files into `target/rge-web/<package>/` and serves it at `http://127.0.0.1:3000/`. It needs the `wasm-bindgen` CLI at the version the repository's `Cargo.lock` pins, and prints the line that installs it when it is missing.

For libretro, load `target/debug/libbouncing_sprite.so` in RetroArch on Linux, with an empty `.rge` file at the repository's top folder as the content: the examples load their files by paths such as `examples/assets/...` from there. See [Libretro](@/advanced/libretro.md) for frontend launch, Flatpak access, other operating systems and controls.

For Android, connect a device with USB debugging enabled; `cargo rge apk --run` packages the example with its files, installs and starts the APK through `adb`, and `adb logcat -s engine` shows host reports. See [Android app support](@/advanced/android.md) for requirements and touch and Back key behavior.

For iOS, run `cargo rge ios --run` on a Mac with Xcode; it builds the app into `target/rge-ios/<package>/`, then boots an iOS Simulator, installs, and launches it. See [iOS app support](@/advanced/ios.md) for physical devices, touch, and console output.

## Troubleshooting

- `wasm-bindgen` missing or another version: run the `cargo install` line `cargo rge web` prints.
- Asset 404s in the browser: the example's `[package.metadata.rge]` must list the folder its paths start with.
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
