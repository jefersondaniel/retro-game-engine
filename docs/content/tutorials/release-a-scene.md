+++
title = "Change screens"
weight = 4
template = "page.html"
+++

Real games have more than one screen: a title screen, levels, a game-over
screen. In this tutorial the coin game from
[Score and sound](@/tutorials/add-text-and-sound.md) gets a title screen. Enter
starts the level; Escape goes back to the title, which shows the best score.

You will also free a level's pictures and sounds when the player leaves it.
A small game can skip that and keep everything loaded. A game with many
levels, or one running on phones with little memory, frees each level's
files when it ends, so memory does not grow with every level played.

## The Plan

The engine has no built-in idea of screens or scenes; a plain Rust `enum`
does the job. Each screen is a struct that:

- **creates** what it shows when the game switches to it;
- **updates** it every frame while it is showing;
- **releases** it when the game switches away.

Things every screen uses, such as the font, belong to the game itself and
live for the whole run.

## Model The Screens

<!-- BEGIN COMPILED: scene-screens -->

```rust
/// The screen the game is showing. Each variant owns everything that screen
/// put on display or loaded.
enum Screen {
    Title(TitleScreen),
    Level(Level),
}

/// The whole game: the current screen, plus what every screen shares.
pub struct SceneOwnershipGame {
    /// Both screens draw text with this font, so the game keeps it for its
    /// whole run instead of loading it again on every screen change.
    font: Font,
    screen: Screen,
    /// The best score so far, shown on the title screen.
    best: u32,
}
```
<!-- END COMPILED: scene-screens -->

`Screen` holds exactly one screen at a time, and that screen owns everything
it created. The font sits outside it: loading it once and sharing it is
cheaper than loading it again on every switch.

## Switch Screens

Two new bindings: Enter is player 1's Start button, and Escape is the system
Back button (the same button as Back on Android).

<!-- BEGIN COMPILED: scene-replace -->

```rust
    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        match &mut self.screen {
            Screen::Title(title) => {
                if ctx.input.players().p1().start().pressed() {
                    title.release(ctx)?;
                    self.screen = Screen::Level(Level::create(ctx, self.font)?);
                }
            }
            Screen::Level(level) => {
                level.frame(ctx)?;
                if ctx.input.system().back().pressed() {
                    self.best = self.best.max(level.score);
                    level.release(ctx)?;
                    self.screen = Screen::Title(TitleScreen::create(ctx, self.font, self.best)?);
                }
            }
        }
        Ok(())
    }
```
<!-- END COMPILED: scene-replace -->

- **The title screen** waits for Start. When pressed, it releases itself and
  the game creates the level.
- **The level** runs its gameplay, as in the last tutorial, and checks Back.
  When pressed, the game remembers the best score, releases the level, and
  creates a new title screen.
- **Release comes before replacing.** Once `self.screen` holds the new
  screen, the old one is gone, along with the IDs needed to free its
  things.

## Free A Screen's Things

The title screen only has text on one layer, so destroying that layer is
enough: destroying a layer also removes every item on it.

The level has more to free:

<!-- BEGIN COMPILED: scene-release -->

```rust
    /// Free everything this level created or loaded. The shared font is not
    /// the level's, so it stays.
    fn release(&self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        // Remove what is on screen: destroying a layer removes its items.
        ctx.renderer.destroy_layer(self.world)?;
        ctx.renderer.destroy_layer(self.hud)?;
        // Free the loaded files. Unloading a sound also stops it playing,
        // so the music ends here.
        ctx.renderer.destroy_sprite_sheet(self.sprite_sheet)?;
        ctx.renderer.unload_image(self.sheet)?;
        ctx.renderer.unload_image(self.coin_image)?;
        ctx.audio.unload_sound(self.coin_sound)?;
        ctx.audio.unload_sound(self.music)?;
        Ok(())
    }
```
<!-- END COMPILED: scene-release -->

There are two kinds of things to free:

- **What is on screen:** destroying the level's two layers removes the
  character, the coin, and the score text.
- **What was loaded:** `unload_image` and `unload_sound` free the files'
  memory. Unloading the music also stops it, so the level's music ends when
  the player leaves.

The font is missing from this list on purpose: it belongs to the game, and
the title screen keeps using it.

If the player enters the level again, `Level::create` loads the files again.
That is fine for small files; a game that switches often between the same
screens can keep shared files in the game struct, like the font.

## Run It

Put the game together in your `my-game` folder from the
[Quick Start](@/quick-start/_index.md). Replace `src/lib.rs` with
[the complete game](#the-complete-game) at the end of this page, and add the
line that names it as your game at the end of the file:

```rust
engine::run!(SceneOwnershipGame);
```

Change `src/main.rs` to name the same type:

```rust
engine::run!(my_game::SceneOwnershipGame);
```

Then run it from your game's folder, on the desktop or in the browser:

```bash
cargo run --features native
cargo rge web --serve
```

The title screen appears. Press Enter to play: the level starts with its
music. Collect some coins, then press Escape: the music stops, and the title
shows your best score.

Things to try:

- Add a third screen, `GameOver`, shown after 10 coins.
- Keep the music playing across screens: load and play it in `new`, keep its
  `Sound` in `SceneOwnershipGame`, and remove it from `Level`.
- Free the level's pictures in one call: create an atlas in `Level::create`
  with `ctx.renderer.create_atlas()?`, load the coin with
  `ctx.assets.load_image_in(atlas, ...)`, and replace its `unload_image` with
  `ctx.renderer.destroy_atlas(atlas)?`. With many pictures, an atlas also
  draws them faster ([Sprite sheets and atlases](@/concepts/sprite-sheets-atlases.md)).

## What You Learned

- Screens are your own enum; each screen creates, updates, and releases its
  own things.
- Destroying a layer removes everything on it.
- Unloading frees a file's memory, and unloading a sound stops it.
- Things every screen shares belong to the game struct.

Your game can now walk, animate, collect, score, and switch screens. Next,
[Scroll a bigger level](@/tutorials/scroll-a-level.md) makes the level wider
than the screen and keeps it cheap to draw. Read
[Freeing resources](@/concepts/resource-lifetime.md) for more about what to
free and when.

## The Complete Game

<!-- BEGIN COMPILED: scene-game -->

```rust
use engine::prelude::*;

const SCREEN: Vec2 = Vec2::new(640.0, 360.0);
const CHARACTER_SIZE: f32 = 128.0;
const GROUND_Y: f32 = SCREEN.y - CHARACTER_SIZE - 40.0;
const WALK_SPEED: f32 = 200.0;
const FRAME_TIME: f32 = 0.15;
const COIN_SIZE: f32 = 64.0;
const COIN_Y: f32 = GROUND_Y + 50.0;
const COIN_SPOTS: [f32; 6] = [80.0, 460.0, 220.0, 540.0, 20.0, 360.0];

const KEYBOARD_BINDINGS: &[KeyboardBinding] = &[
    KeyboardBinding::player(KeyboardKey::ArrowLeft, PlayerId::P1, PlayerButton::Left),
    KeyboardBinding::player(KeyboardKey::ArrowRight, PlayerId::P1, PlayerButton::Right),
    // New: Enter starts the game, Escape goes back to the title.
    KeyboardBinding::player(KeyboardKey::Enter, PlayerId::P1, PlayerButton::Start),
    KeyboardBinding::system(KeyboardKey::Escape, SystemButton::Back),
];

/// The screen the game is showing. Each variant owns everything that screen
/// put on display or loaded.
enum Screen {
    Title(TitleScreen),
    Level(Level),
}

/// The whole game: the current screen, plus what every screen shares.
pub struct SceneOwnershipGame {
    /// Both screens draw text with this font, so the game keeps it for its
    /// whole run instead of loading it again on every screen change.
    font: Font,
    screen: Screen,
    /// The best score so far, shown on the title screen.
    best: u32,
}

impl Game for SceneOwnershipGame {
    fn config() -> GameConfig {
        GameConfig {
            title: "Change screens",
            internal_resolution: uvec2(640, 360),
            input: InputConfig::default().with_keyboard(KEYBOARD_BINDINGS),
            ..GameConfig::default()
        }
    }

    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        let font = ctx.assets.load_ttf("assets/fonts/kenney_pixel.ttf");
        let screen = Screen::Title(TitleScreen::create(ctx, font, 0)?);
        Ok(Self {
            font,
            screen,
            best: 0,
        })
    }

    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        match &mut self.screen {
            Screen::Title(title) => {
                if ctx.input.players().p1().start().pressed() {
                    title.release(ctx)?;
                    self.screen = Screen::Level(Level::create(ctx, self.font)?);
                }
            }
            Screen::Level(level) => {
                level.frame(ctx)?;
                if ctx.input.system().back().pressed() {
                    self.best = self.best.max(level.score);
                    level.release(ctx)?;
                    self.screen = Screen::Title(TitleScreen::create(ctx, self.font, self.best)?);
                }
            }
        }
        Ok(())
    }
}

/// The title screen: a few lines of text on their own layer.
struct TitleScreen {
    layer: LayerId,
}

impl TitleScreen {
    fn create(ctx: &mut FrameContext<'_>, font: Font, best: u32) -> anyhow::Result<Self> {
        ctx.renderer.set_clear_color(Color::rgb(0.10, 0.12, 0.20));
        let layer = ctx.renderer.create_layer(LayerConfig { priority: 100 })?;
        let lines = [
            ("Coin Walk", 64, 110.0),
            ("Press Enter to play", 32, 200.0),
            (&*format!("Best score: {best}"), 32, 240.0),
        ];
        for (text, size, y) in lines {
            ctx.renderer.create_text(
                TextInit::new(font, layer)
                    .text(text)
                    .font_size_px(size)
                    .position(vec2(SCREEN.x / 2.0, y))
                    .options(TextOptions::default().align(TextAlign::Center)),
            )?;
        }
        Ok(Self { layer })
    }

    fn release(&self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        // Destroying a layer also removes every item on it: here, the texts.
        ctx.renderer.destroy_layer(self.layer)
    }
}

/// The coin level from tutorial 3, plus music.
struct Level {
    // What the level loaded, kept so it can be freed on exit.
    sheet: Image,
    sprite_sheet: SpriteSheet,
    coin_image: Image,
    coin_sound: Sound,
    music: Sound,
    // What the level put on screen.
    world: LayerId,
    hud: LayerId,
    // The gameplay state from tutorial 3.
    character: ItemId,
    position: Vec2,
    idle: SpriteRegion,
    walk: [SpriteRegion; 2],
    walk_frame: usize,
    frame_timer: f32,
    coin: ItemId,
    coin_spot: usize,
    score: u32,
    score_text: ItemId,
}

impl Level {
    fn create(ctx: &mut FrameContext<'_>, font: Font) -> anyhow::Result<Self> {
        ctx.renderer.set_clear_color(Color::rgb(0.55, 0.78, 0.95));

        let sheet = ctx
            .assets
            .load_image("assets/characters/spritesheet-characters-default.png");
        let sprite_sheet = ctx.renderer.create_sprite_sheet(sheet)?;
        let mut picture = |x, y| -> anyhow::Result<SpriteRegion> {
            ctx.renderer
                .sprite_region(&sprite_sheet, SpriteRegionRect::new(x, y, 128, 128)?)
        };
        let idle = picture(645, 0)?;
        let walk = [picture(0, 129)?, picture(129, 129)?];
        let coin_image = ctx.assets.load_image("assets/tiles/coin_gold.png");
        let coin_sound = ctx.assets.load_audio("assets/sounds/coin.wav");

        // Level music, looping until the level is freed.
        let music = ctx.assets.load_audio("assets/music/adventure.ogg");
        ctx.audio
            .play(music, PlayParams::default().looped().volume(0.5))?;

        let world = ctx.renderer.create_layer(LayerConfig { priority: 0 })?;
        let position = vec2(SCREEN.x / 2.0, GROUND_Y);
        let character = ctx.renderer.create_sprite(
            SpriteSource::SpriteRegion(idle),
            SpriteInit::new(world)
                .position(position)
                .origin(vec2(CHARACTER_SIZE / 2.0, 0.0)) // flip in place
                .z(1),
        )?;
        let coin = ctx.renderer.create_sprite(
            SpriteSource::Image(coin_image),
            SpriteInit::new(world).position(vec2(COIN_SPOTS[0], COIN_Y)),
        )?;
        let hud = ctx.renderer.create_layer(LayerConfig { priority: 100 })?;
        let score_text = ctx.renderer.create_text(
            TextInit::new(font, hud)
                .text("Coins: 0   (Escape: title)")
                .font_size_px(32)
                .position(vec2(16.0, 12.0))
                .color(Color::rgb(0.15, 0.15, 0.2)),
        )?;

        Ok(Self {
            sheet,
            sprite_sheet,
            coin_image,
            coin_sound,
            music,
            world,
            hud,
            character,
            position,
            idle,
            walk,
            walk_frame: 0,
            frame_timer: 0.0,
            coin,
            coin_spot: 0,
            score: 0,
            score_text,
        })
    }

    /// Free everything this level created or loaded. The shared font is not
    /// the level's, so it stays.
    fn release(&self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        // Remove what is on screen: destroying a layer removes its items.
        ctx.renderer.destroy_layer(self.world)?;
        ctx.renderer.destroy_layer(self.hud)?;
        // Free the loaded files. Unloading a sound also stops it playing,
        // so the music ends here.
        ctx.renderer.destroy_sprite_sheet(self.sprite_sheet)?;
        ctx.renderer.unload_image(self.sheet)?;
        ctx.renderer.unload_image(self.coin_image)?;
        ctx.audio.unload_sound(self.coin_sound)?;
        ctx.audio.unload_sound(self.music)?;
        Ok(())
    }

    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        self.walk(ctx)?;
        let body = self.position - vec2(32.0, 0.0);
        let coin = vec2(COIN_SPOTS[self.coin_spot], COIN_Y);
        if overlaps(
            body,
            vec2(64.0, CHARACTER_SIZE),
            coin,
            Vec2::splat(COIN_SIZE),
        ) {
            self.score += 1;
            ctx.renderer.update_text(
                self.score_text,
                TextMutation::new().text(format!("Coins: {}   (Escape: title)", self.score)),
            )?;
            ctx.audio.play(self.coin_sound, PlayParams::default())?;
            self.coin_spot = (self.coin_spot + 1) % COIN_SPOTS.len();
            let next = vec2(COIN_SPOTS[self.coin_spot], COIN_Y);
            ctx.renderer
                .update_sprite(self.coin, SpriteMutation::new().position(next))?;
        }
        Ok(())
    }

    fn walk(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        let p1 = ctx.input.players().p1();
        let mut direction = 0.0;
        if p1.left().is_down() {
            direction -= 1.0;
        }
        if p1.right().is_down() {
            direction += 1.0;
        }
        let seconds = ctx.dt.as_secs_f32();
        self.position.x += direction * WALK_SPEED * seconds;
        self.position.x = self
            .position
            .x
            .clamp(CHARACTER_SIZE / 2.0, SCREEN.x - CHARACTER_SIZE / 2.0);
        let picture = if direction == 0.0 {
            self.frame_timer = 0.0;
            self.idle
        } else {
            self.frame_timer += seconds;
            if self.frame_timer >= FRAME_TIME {
                self.frame_timer -= FRAME_TIME;
                self.walk_frame = (self.walk_frame + 1) % self.walk.len();
            }
            self.walk[self.walk_frame]
        };
        let mut change = SpriteMutation::new()
            .position(self.position)
            .source(SpriteSource::SpriteRegion(picture));
        if direction != 0.0 {
            change = change.flip_h(direction < 0.0);
        }
        ctx.renderer.update_sprite(self.character, change)
    }
}

fn overlaps(a: Vec2, a_size: Vec2, b: Vec2, b_size: Vec2) -> bool {
    a.x < b.x + b_size.x && b.x < a.x + a_size.x && a.y < b.y + b_size.y && b.y < a.y + a_size.y
}
```
<!-- END COMPILED: scene-game -->
