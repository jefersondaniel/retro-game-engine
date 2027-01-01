+++
title = "Platform Scene"
description = "Shows layers, resident and streamed audio controls, and a fixed HUD."
template = "example.html"
[extra]
generated_by = "docs-generator"
package = "platform-scene"
wasm = true
+++

Shows layers, resident and streamed audio controls, and a fixed HUD.

## What To Expect

A small platform scene scrolls around the player, keeps a HUD fixed, starts music after movement, and plays resident effects.

## Controls

- Arrow Left/Right moves the player
- Space jumps
- P pauses or resumes active music/loop playback
- Collect the gem to trigger a resident loop-region fixture

## What This Teaches

- Named actions across portable player controls
- World-layer camera transform and fixed HUD layer
- Sprite source/flip mutation plus resident and streamed audio

## Portable Source

The shared `Game` implementation uses `engine::prelude::*`. Host launchers and generated web artifacts package that same game code; they do not fork gameplay logic.

## Run In Browser

<div class="example-runner" data-example="platform-scene">
  <canvas id="engine-canvas" tabindex="0" aria-label="Platform Scene canvas"></canvas>
</div>

Focus the canvas for keyboard controls. Click, tap or press a key to enable audio before testing a sound effect. Runtime diagnostics are reported in the developer console.

## Run It From The Repository

This example lives in the engine's repository, with its files under `examples/`. To run it on your machine, clone the repository and run the commands in its folder. There, `cargo rge` runs the repository's own copy of `rge-cli`, so it needs no install. To make a game of your own, follow the [Quick Start](@/quick-start/_index.md) instead.

```bash
git clone https://github.com/jefersondaniel/retro-game-engine.git
cd retro-game-engine
cargo run -p platform-scene --features native
cargo build -p platform-scene --features libretro --lib
cargo rge apk -p platform-scene --run
cargo rge ios -p platform-scene --run
cargo rge web -p platform-scene --serve
```

For the browser, `cargo rge web --serve` builds the example with its files into `target/rge-web/<package>/` and serves it at `http://127.0.0.1:3000/`. It needs the `wasm-bindgen` CLI at the version the repository's `Cargo.lock` pins, and prints the line that installs it when it is missing.

For libretro, load `target/debug/libplatform_scene.so` in RetroArch on Linux, with an empty `.rge` file at the repository's top folder as the content: the examples load their files by paths such as `examples/assets/...` from there. See [Libretro](@/advanced/libretro.md) for frontend launch, Flatpak access, other operating systems and controls.

For Android, connect a device with USB debugging enabled; `cargo rge apk --run` packages the example with its files, installs and starts the APK through `adb`, and `adb logcat -s engine` shows host reports. See [Android app support](@/advanced/android.md) for requirements and touch and Back key behavior.

For iOS, run `cargo rge ios --run` on a Mac with Xcode; it builds the app into `target/rge-ios/<package>/`, then boots an iOS Simulator, installs, and launches it. See [iOS app support](@/advanced/ios.md) for physical devices, touch, and console output.

## Troubleshooting

- `wasm-bindgen` missing or another version: run the `cargo install` line `cargo rge web` prints.
- Asset 404s in the browser: the example's `[package.metadata.rge]` must list the folder its paths start with.
- Silent browser audio: click, tap, or press a key on the page first. Looping music requested earlier starts then; one-shot sounds requested before the unlock are dropped, so trigger them again.
## Source Files

Start with the expanded shared `Game` implementation. The page turns each rendered source section into an accessible disclosure when JavaScript is available; without JavaScript, all syntax-highlighted source remains visible.

### Source File: Shared game logic (start here)

`examples/platform-scene/src/lib.rs`

```rust
//! Shows layers, resident and streamed audio controls, and a fixed HUD.

#![allow(dead_code)]

use engine::prelude::*;

const WIDTH: u32 = 640;
const HEIGHT: u32 = 360;
const PLAYER_IDLE_PATH: &str =
    "examples/assets/kenney-new-platformer-pack/sprites/characters/default/character_beige_idle.png";
const PLAYER_WALK_A_PATH: &str =
    "examples/assets/kenney-new-platformer-pack/sprites/characters/default/character_beige_walk_a.png";
const PLAYER_WALK_B_PATH: &str =
    "examples/assets/kenney-new-platformer-pack/sprites/characters/default/character_beige_walk_b.png";
const PLAYER_JUMP_PATH: &str =
    "examples/assets/kenney-new-platformer-pack/sprites/characters/default/character_beige_jump.png";
const PLAYER_SPRITE_WIDTH: f32 = 128.0;
const PLAYER_SPRITE_HEIGHT: f32 = 128.0;
const GROUND_TILE_SIZE: f32 = 64.0;
const GROUND_TILE_COUNT: usize = 14;
const GROUND_START_X: f32 = -120.0;
const GROUND_END_X: f32 = GROUND_START_X + GROUND_TILE_COUNT as f32 * GROUND_TILE_SIZE;
const GROUND_TOP_Y: f32 = 270.0;
const PLAYER_SPEED: f32 = 180.0;
const PLAYER_JUMP_SPEED: f32 = -360.0;
const PLAYER_GRAVITY: f32 = 900.0;
const WALK_FRAME_SECONDS: f32 = 0.16;
const GROUND_LEFT_PATH: &str =
    "examples/assets/kenney-new-platformer-pack/sprites/tiles/default/terrain_grass_cloud_left.png";
const GROUND_MIDDLE_PATH: &str =
    "examples/assets/kenney-new-platformer-pack/sprites/tiles/default/terrain_grass_cloud_middle.png";
const GROUND_RIGHT_PATH: &str =
    "examples/assets/kenney-new-platformer-pack/sprites/tiles/default/terrain_grass_cloud_right.png";
const GEM_PATH: &str =
    "examples/assets/kenney-new-platformer-pack/sprites/tiles/default/gem_red.png";
const GEM_SPRITE_SIZE: f32 = 64.0;
const GEM_POSITION: Vec2 = vec2(455.0, 202.0);
const JUMP_SOUND_PATH: &str = "examples/assets/kenney-new-platformer-pack/sounds/sfx_jump.ogg";
const COIN_SOUND_PATH: &str = "examples/assets/audio-formats/kenney-sfx-coin.wav";
const LOOP_FIXTURE_PATH: &str = "examples/assets/kenney-new-platformer-pack/sounds/sfx_magic.ogg";
const LOOP_FIXTURE_INTRO_END_SECONDS: f32 = 0.05;
const LOOP_FIXTURE_LOOP_END_SECONDS: f32 = 0.24;
const LOOP_FIXTURE_VOLUME: f32 = 0.12;
const MUSIC_PATH: &str = "examples/assets/komiku-poupi-adventures/adventure.mp3";
const STREAMED_MUSIC_VOLUME: f32 = 0.55;
const AUDIO_START_DELAY_SECONDS: f32 = 0.25;
const FONT_PATH: &str = "examples/assets/kenney-fonts/Fonts/Kenney Pixel.ttf";

const MOVE_LEFT: &str = "move_left";
const MOVE_RIGHT: &str = "move_right";
const JUMP: &str = "jump";
const TOGGLE_AUDIO_PAUSE: &str = "toggle_audio_pause";

const KEYBOARD_BINDINGS: &[KeyboardBinding] = &[
    KeyboardBinding::player(KeyboardKey::ArrowLeft, PlayerId::P1, PlayerButton::Left),
    KeyboardBinding::player(KeyboardKey::ArrowRight, PlayerId::P1, PlayerButton::Right),
    KeyboardBinding::player(KeyboardKey::Space, PlayerId::P1, PlayerButton::A),
    KeyboardBinding::player(KeyboardKey::KeyP, PlayerId::P1, PlayerButton::B),
];

const ACTION_BINDINGS: &[ActionBinding] = &[
    ActionBinding::player(MOVE_LEFT, PlayerId::P1, PlayerButton::Left),
    ActionBinding::player(MOVE_LEFT, PlayerId::P2, PlayerButton::Left),
    ActionBinding::player(MOVE_RIGHT, PlayerId::P1, PlayerButton::Right),
    ActionBinding::player(MOVE_RIGHT, PlayerId::P2, PlayerButton::Right),
    ActionBinding::player(JUMP, PlayerId::P1, PlayerButton::A),
    ActionBinding::player(JUMP, PlayerId::P2, PlayerButton::A),
    ActionBinding::player(TOGGLE_AUDIO_PAUSE, PlayerId::P1, PlayerButton::B),
    ActionBinding::player(TOGGLE_AUDIO_PAUSE, PlayerId::P2, PlayerButton::B),
];

struct PlayerSprites {
    idle: Image,
    walk_a: Image,
    walk_b: Image,
    jump: Image,
}

pub struct PlatformScene {
    world_layer: LayerId,
    _hud_layer: LayerId,
    player: ItemId,
    player_sprites: PlayerSprites,
    jump_sound: Sound,
    coin_sound: Sound,
    loop_fixture: Sound,
    music: Sound,
    gem: ItemId,
    gem_collected: bool,
    music_started: bool,
    music_handle: Option<PlaybackHandle>,
    loop_fixture_handle: Option<PlaybackHandle>,
    audio_paused: bool,
    music_start_timer: Option<f32>,
    position: Vec2,
    velocity: Vec2,
    facing_left: bool,
    on_ground: bool,
    time: f32,
}

impl Game for PlatformScene {
    fn config() -> GameConfig {
        GameConfig {
            title: "Platform Scene",
            internal_resolution: uvec2(WIDTH, HEIGHT),
            input: InputConfig::default()
                .with_player_count(2)
                .with_keyboard(KEYBOARD_BINDINGS)
                .with_actions(ACTION_BINDINGS),
            ..GameConfig::default()
        }
    }

    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        ctx.renderer.set_clear_color(Color::rgb(0.10, 0.16, 0.24));
        let viewport = ctx.renderer.viewport();

        let ground_left = ctx.assets.load_image(GROUND_LEFT_PATH);
        let ground_middle = ctx.assets.load_image(GROUND_MIDDLE_PATH);
        let ground_right = ctx.assets.load_image(GROUND_RIGHT_PATH);
        let player_sprites = PlayerSprites {
            idle: ctx.assets.load_image(PLAYER_IDLE_PATH),
            walk_a: ctx.assets.load_image(PLAYER_WALK_A_PATH),
            walk_b: ctx.assets.load_image(PLAYER_WALK_B_PATH),
            jump: ctx.assets.load_image(PLAYER_JUMP_PATH),
        };
        let gem_image = ctx.assets.load_image(GEM_PATH);
        let jump_sound = ctx.assets.load_audio(JUMP_SOUND_PATH);
        let coin_sound = ctx.assets.load_audio(COIN_SOUND_PATH);
        let loop_fixture = ctx.assets.load_audio(LOOP_FIXTURE_PATH);
        let music = ctx.assets.load_audio(MUSIC_PATH);
        let font = ctx.assets.load_ttf(FONT_PATH);

        let world_layer = ctx.renderer.create_layer(LayerConfig { priority: 0 })?;
        let hud_layer = ctx.renderer.create_layer(LayerConfig { priority: 100 })?;

        for index in 0..GROUND_TILE_COUNT {
            let tile = if index == 0 {
                ground_left
            } else if index == GROUND_TILE_COUNT - 1 {
                ground_right
            } else {
                ground_middle
            };
            ctx.renderer.create_sprite(
                SpriteSource::Image(tile),
                SpriteInit::new(world_layer).position(vec2(
                    GROUND_START_X + index as f32 * GROUND_TILE_SIZE,
                    GROUND_TOP_Y,
                )),
            )?;
        }

        let player = ctx.renderer.create_sprite(
            SpriteSource::Image(player_sprites.idle),
            SpriteInit::new(world_layer)
                .position(vec2(160.0, GROUND_TOP_Y))
                .origin(vec2(PLAYER_SPRITE_WIDTH / 2.0, PLAYER_SPRITE_HEIGHT)),
        )?;

        let gem = ctx.renderer.create_sprite(
            SpriteSource::Image(gem_image),
            SpriteInit::new(world_layer)
                .position(GEM_POSITION)
                .origin(vec2(GEM_SPRITE_SIZE / 2.0, GEM_SPRITE_SIZE / 2.0))
                .scale(vec2(1.5, 0.75)),
        )?;

        ctx.renderer.create_text(
            TextInit::new(font, hud_layer)
                .text("HUD: Move starts MP3; gem starts loop; P pauses")
                .font_size_px(36)
                .position(vec2(16.0, viewport.size.y as f32 - 32.0)),
        )?;

        Ok(Self {
            world_layer,
            _hud_layer: hud_layer,
            player,
            player_sprites,
            jump_sound,
            coin_sound,
            loop_fixture,
            music,
            gem,
            gem_collected: false,
            music_started: false,
            music_handle: None,
            loop_fixture_handle: None,
            audio_paused: false,
            music_start_timer: None,
            position: vec2(160.0, GROUND_TOP_Y),
            velocity: Vec2::ZERO,
            facing_left: false,
            on_ground: true,
            time: 0.0,
        })
    }

    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        let dt = ctx.dt.as_secs_f32().min(0.05);
        self.time += dt;

        let horizontal = axis(ctx, MOVE_LEFT, MOVE_RIGHT);
        if !self.music_started
            && self.music_start_timer.is_none()
            && (horizontal != 0.0 || ctx.input.action(JUMP).pressed())
        {
            self.music_start_timer = Some(0.0);
        }
        if let Some(timer) = &mut self.music_start_timer {
            *timer += dt;
        }
        if !self.music_started
            && self
                .music_start_timer
                .is_some_and(|timer| timer >= AUDIO_START_DELAY_SECONDS)
            && ctx.audio.sound_status(self.music)? == ResourceStatus::Ready
        {
            self.start_music(ctx.audio)?;
            self.music_start_timer = None;
        }
        if ctx.input.action(TOGGLE_AUDIO_PAUSE).pressed() {
            self.toggle_audio_pause(ctx.audio)?;
        }
        self.velocity.x = horizontal * PLAYER_SPEED;
        if ctx.input.action(JUMP).pressed() && self.on_ground {
            self.velocity.y = PLAYER_JUMP_SPEED;
            self.on_ground = false;
            ctx.audio.play(self.jump_sound, PlayParams::default())?;
        }

        self.velocity.y += PLAYER_GRAVITY * dt;
        self.position += self.velocity * dt;
        self.position.x = self.position.x.clamp(GROUND_START_X, GROUND_END_X);
        if self.position.y >= GROUND_TOP_Y {
            self.position.y = GROUND_TOP_Y;
            self.velocity.y = 0.0;
            self.on_ground = true;
        }

        let viewport = ctx.renderer.viewport();
        let camera = Transform2D::translation(vec2(
            viewport.size.x as f32 * 0.5 - self.position.x,
            viewport.size.y as f32 * 0.65 - self.position.y,
        ));
        ctx.renderer.set_layer_transform(self.world_layer, camera)?;

        if self.velocity.x < 0.0 {
            self.facing_left = true;
        } else if self.velocity.x > 0.0 {
            self.facing_left = false;
        }
        let player_image = if !self.on_ground {
            self.player_sprites.jump
        } else if horizontal != 0.0 {
            let frame = (self.time / WALK_FRAME_SECONDS) as u32;
            if frame % 2 == 0 {
                self.player_sprites.walk_a
            } else {
                self.player_sprites.walk_b
            }
        } else {
            self.player_sprites.idle
        };

        let player = SpriteMutation::new()
            .source(SpriteSource::Image(player_image))
            .position(self.position)
            .flip_h(self.facing_left);
        ctx.renderer.update_sprite(self.player, player)?;

        if !self.gem_collected && self.position.distance(GEM_POSITION) < 56.0 {
            self.gem_collected = true;
            ctx.audio.play(self.coin_sound, PlayParams::default())?;
            let loop_region =
                LoopRegion::seconds(LOOP_FIXTURE_INTRO_END_SECONDS..LOOP_FIXTURE_LOOP_END_SECONDS)?;
            self.start_loop_fixture(ctx.audio, loop_region)?;
        }

        ctx.renderer
            .update_sprite(self.gem, SpriteMutation::new().rotation(self.time * 1.5))
    }
}

impl PlatformScene {
    fn start_music(&mut self, audio: &mut Audio) -> anyhow::Result<()> {
        if audio.sound_status(self.music)? != ResourceStatus::Ready {
            return Ok(());
        }
        let handle = audio.play(
            self.music,
            PlayParams::default().volume(STREAMED_MUSIC_VOLUME).looped(),
        )?;
        if self.audio_paused {
            audio.pause(handle)?;
        }
        self.music_started = true;
        self.music_handle = Some(handle);
        Ok(())
    }

    fn start_loop_fixture(
        &mut self,
        audio: &mut Audio,
        loop_region: LoopRegion,
    ) -> anyhow::Result<()> {
        let handle = audio.play(
            self.loop_fixture,
            PlayParams::default()
                .volume(LOOP_FIXTURE_VOLUME)
                .loop_region(loop_region),
        )?;
        if self.audio_paused {
            audio.pause(handle)?;
        }
        self.loop_fixture_handle = Some(handle);
        Ok(())
    }

    fn toggle_audio_pause(&mut self, audio: &mut Audio) -> anyhow::Result<()> {
        if self.music_handle.is_none() && self.loop_fixture_handle.is_none() {
            return Ok(());
        }

        if self.audio_paused {
            if let Some(handle) = self.music_handle {
                audio.resume(handle)?;
            }
            if let Some(handle) = self.loop_fixture_handle {
                audio.resume(handle)?;
            }
        } else {
            if let Some(handle) = self.music_handle {
                audio.pause(handle)?;
            }
            if let Some(handle) = self.loop_fixture_handle {
                audio.pause(handle)?;
            }
        }
        self.audio_paused = !self.audio_paused;
        Ok(())
    }
}

fn axis(ctx: &FrameContext<'_>, negative: &str, positive: &str) -> f32 {
    let mut axis = 0.0;
    if ctx.input.action(negative).is_down() {
        axis -= 1.0;
    }
    if ctx.input.action(positive).is_down() {
        axis += 1.0;
    }
    axis
}

engine::run!(PlatformScene);

```

### Source File: Thin native wrapper

`examples/platform-scene/src/main.rs`

```rust
//! Native launcher for the shared platform-scene example.

engine::run!(platform_scene::PlatformScene);

```
