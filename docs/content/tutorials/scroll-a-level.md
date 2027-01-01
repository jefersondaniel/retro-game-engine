+++
title = "Scroll a bigger level"
weight = 5
template = "page.html"
+++

In this example you build a level six screens wide, with a camera,
coins to collect and a line showing what each frame costs.

It uses the pictures and walking ideas from the
[course](@/tutorials/_index.md), with a separate game type and launcher.
It leaves out the title, music and result to concentrate on drawing
the level. Keep a copy of your existing `src/lib.rs` and `src/main.rs`
before trying the complete example.

Bigger scenes are also where **how** you use the engine starts to matter.
The engine draws a hundred sprites without effort, but a few habits decide
whether it does that cheaply or wastes work every frame. This tutorial uses
each habit and lets you watch its effect:

| Habit | Why |
|---|---|
| Group a level's small pictures in an **atlas** | The GPU draws them all together, instead of one picture at a time |
| Move the **layer** for a camera, not every item | Moving a layer costs the same whether it holds 1 item or 1000 |
| Give what moves every frame a **layer of its own** | A layer where nothing changed is reused as it is |
| **Hide** items instead of destroying them | Showing them again is one call, and hidden items cost nothing |

You don't need to do anything for items that are off screen: the engine
skips them on its own.

## The Plan

The level is built once, when the game starts, in **level coordinates**: the
first ground tile is at x = 0 and the last one at x = 3776, far past the
right edge of the 640-pixel screen. Nothing in the level ever moves. The
camera decides which part of it you see.

Three layers, from back to front:

- `world`: the ground, bushes and coins, about a hundred items;
- `actors`: only the character;
- `hud`: the score and the cost line, fixed on screen.

<!-- BEGIN COMPILED: scroll-layers -->

```rust
        let world = ctx.renderer.create_layer(LayerConfig { priority: 0 })?;
        let actors = ctx.renderer.create_layer(LayerConfig { priority: 1 })?;
        let hud = ctx.renderer.create_layer(LayerConfig { priority: 100 })?;
```
<!-- END COMPILED: scroll-layers -->

The game keeps the IDs it needs later:

<!-- BEGIN COMPILED: scroll-state -->

```rust
pub struct ScrollingLevelGame {
    /// The level's ground, bush and coin pictures, packed together.
    pictures: Atlas,
    /// The scenery and the coins: about a hundred items that never move.
    world: LayerId,
    /// Only the character, because it changes every frame.
    actors: LayerId,
    /// Text that stays in place on screen.
    hud: LayerId,
    character: ItemId,
    position: Vec2,
    idle: SpriteRegion,
    walk: [SpriteRegion; 2],
    walk_frame: usize,
    frame_timer: f32,
    coins: Vec<Coin>,
    score: u32,
    score_text: ItemId,
    stats_text: ItemId,
    stats_timer: f32,
}

struct Coin {
    item: ItemId,
    position: Vec2,
    collected: bool,
}
```
<!-- END COMPILED: scroll-state -->

## Group The Level's Pictures

The level uses three small pictures: a ground tile, a bush and a coin. Each
picture loaded with `load_image` gets a **texture** of its own, a picture
stored on the graphics chip (the GPU). The GPU draws one texture at a time,
so a row of ground, bush, ground, bush would switch textures at every step:
each switch is another **draw call**, and draw calls are what makes drawing
slow on phones.

An **atlas** packs pictures into shared textures. Load the pictures *into*
the atlas, and the GPU draws every ground tile, bush and coin together:

<!-- BEGIN COMPILED: scroll-atlas -->

```rust
        // The level's small pictures go into one atlas, so the GPU can draw
        // all the ground, bushes and coins in one go.
        let pictures = ctx.renderer.create_atlas()?;
        let ground = ctx
            .assets
            .load_image_in(pictures, &format!("{TILES}/terrain_grass_block_top.png"));
        let bush = ctx
            .assets
            .load_image_in(pictures, &format!("{TILES}/bush.png"));
        let coin_image = ctx
            .assets
            .load_image_in(pictures, &format!("{TILES}/coin_gold.png"));
```
<!-- END COMPILED: scroll-atlas -->

`load_image_in` works like `load_image` and returns an ordinary `Image`;
sprites use it the same way. The character keeps its sprite sheet from
[Animate the walk](@/tutorials/animate-a-spritesheet.md). A sprite sheet is already
one picture, so it needs no atlas. [Sprite sheets and
atlases](@/concepts/sprite-sheets-atlases.md) explains when to use which.

## Build The Level Once

<!-- BEGIN COMPILED: scroll-world -->

```rust
        // The whole level is created once, in level coordinates: the first
        // tile is at x = 0, the last one at x = 3776, far off screen.
        for column in 0..LEVEL_TILES {
            let x = column as f32 * TILE;
            ctx.renderer.create_sprite(
                SpriteSource::Image(ground),
                SpriteInit::new(world).position(vec2(x, GROUND_Y)),
            )?;
            if column % 4 == 1 {
                ctx.renderer.create_sprite(
                    SpriteSource::Image(bush),
                    SpriteInit::new(world).position(vec2(x, GROUND_Y - TILE)),
                )?;
            }
        }
        let mut coins = Vec::new();
        for index in 0..12 {
            let position = vec2(400.0 + index as f32 * 290.0, COIN_Y);
            let item = ctx.renderer.create_sprite(
                SpriteSource::Image(coin_image),
                SpriteInit::new(world).position(position),
            )?;
            coins.push(Coin {
                item,
                position,
                collected: false,
            });
        }
```
<!-- END COMPILED: scroll-world -->

Sixty ground tiles, fifteen bushes and twelve coins, created once. Most of
them are off screen at any moment; that is fine. The engine **culls** them:
anything that cannot show is skipped before it reaches the GPU, so items
far away cost almost nothing.

## Follow With A Camera

A camera is a layer offset ([Layers and
transforms](@/concepts/layers-transforms.md#a-camera-is-a-layer-offset)): to
show the part of the level around the character, move the layers the other
way.

<!-- BEGIN COMPILED: scroll-camera -->

```rust
    /// Keep the character in the middle of the screen, and stop at the
    /// level's ends so the camera never shows past them.
    fn follow_with_camera(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        let left = (self.position.x - SCREEN.x / 2.0).clamp(0.0, LEVEL_WIDTH - SCREEN.x);
        let camera = Transform2D::translation(vec2(-left, 0.0));
        // Move the layers, not the items on them.
        ctx.renderer.set_layer_transform(self.world, camera)?;
        ctx.renderer.set_layer_transform(self.actors, camera)
    }
```
<!-- END COMPILED: scroll-camera -->

- `left` is the level x shown at the screen's left edge. It follows the
  character, and `clamp` stops it at both ends of the level.
- Both `world` and `actors` move by the same offset, so the character stays
  on the ground it walks on. The `hud` layer does not move.
- The character's own position stays in level coordinates: walking right
  adds to `position.x` exactly as before, only up to `LEVEL_WIDTH` instead of
  the screen width.

**Why move the layer?** You could instead subtract the camera from every
item's position each frame. On screen it looks the same, but then the
engine has to rebuild a hundred sprites every frame. A layer's offset is
applied by the GPU, so moving it costs the same for one item or a thousand.

**Why a layer for the character?** The engine keeps what it built for a
layer and reuses it while nothing on that layer changes. The character
changes every frame it walks; on the `world` layer, it would make the whole
level rebuild every frame. On a layer of its own, only that one sprite is
rebuilt, and the hundred items of `world` are reused.

## Collect Coins By Hiding Them

<!-- BEGIN COMPILED: scroll-collect -->

```rust
    fn collect_coins(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        let body = self.position - vec2(32.0, 0.0);
        for coin in &mut self.coins {
            let touching = overlaps(
                body,
                vec2(64.0, CHARACTER_SIZE),
                coin.position,
                Vec2::splat(COIN_SIZE),
            );
            if coin.collected || !touching {
                continue;
            }
            coin.collected = true;
            // Hide the coin rather than destroy it: the level can show it
            // again with one call.
            ctx.renderer
                .update_sprite(coin.item, SpriteMutation::new().visible(false))?;
            self.score += 1;
            ctx.renderer.update_text(
                self.score_text,
                TextMutation::new().text(format!(
                    "Coins: {}   (Enter: put the coins back)",
                    self.score
                )),
            )?;
        }
        Ok(())
    }

    fn put_coins_back(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        for coin in &mut self.coins {
            coin.collected = false;
            ctx.renderer
                .update_sprite(coin.item, SpriteMutation::new().visible(true))?;
        }
        Ok(())
    }
```
<!-- END COMPILED: scroll-collect -->

A collected coin is hidden with `visible(false)`, not destroyed. A hidden
item keeps its place and costs nothing to draw, and `visible(true)` brings it
back: pressing Enter puts every coin back without creating anything.
Hiding is the tool for anything that comes and goes: collected items,
bullets and particles from a pool, a blinking prompt.

## Watch What A Frame Costs

`ctx.render_stats` describes the last frame drawn. Twice a second, the game
shows four of its numbers:

<!-- BEGIN COMPILED: scroll-stats -->

```rust
    /// Twice a second, show what the last frame cost.
    fn show_stats(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        self.stats_timer += ctx.dt.as_secs_f32();
        if self.stats_timer < 0.5 {
            return Ok(());
        }
        self.stats_timer = 0.0;
        let stats = ctx.render_stats;
        let line = format!(
            "draw calls {}   layers reused {} rebuilt {}   culled {}",
            stats.draw_calls, stats.layers_reused, stats.layers_rebuilt, stats.culled_items
        );
        ctx.renderer
            .update_text(self.stats_text, TextMutation::new().text(line))
    }
```
<!-- END COMPILED: scroll-stats -->

| Number | What it counts | What you should see |
|---|---|---|
| `draw_calls` | Times the GPU was told to draw | About 3: the level's atlas, the character, the text |
| `layers_reused` | Layers drawn from what an earlier frame built | All three while nothing moves |
| `layers_rebuilt` | Layers built again this frame | 1 while walking (the character's layer), 0 while standing |
| `culled_items` | Items skipped because they are off screen | Most of the level |

Updating the cost line itself changes the `hud` layer twice a second, so you
may catch it rebuilding too. Changing text is cheap; it only rebuilds that
layer.

## Run It

Put the game together in your `my-game` folder from the
[Quick Start](@/quick-start/_index.md). Replace `src/lib.rs` with
[the complete game](#the-complete-game) at the end of this page, and add the
line that names it as your game at the end of the file:

```rust
engine::run!(ScrollingLevelGame);
```

Change `src/main.rs` to name the same type:

```rust
engine::run!(my_game::ScrollingLevelGame);
```

Then run it from your game's folder, on the desktop or in the browser:

```bash
cargo run --features native
cargo rge web --serve
```

Walk with the arrow keys. The camera follows you to the end of the level and
stops there. Collect coins, then press Enter to put them back. Watch the
cost line while you walk and while you stand still.

Things to try, one at a time:

- **Without the atlas:** change the three `load_image_in(pictures, ...)` to
  `load_image(...)`. The level looks the same, but `draw_calls` goes from 3
  to about 12: the GPU now switches pictures between ground and bushes.
  Twelve is still fine; a level with ten kinds of tiles and a few hundred
  on screen would reach hundreds.
- **Make the level longer:** set `LEVEL_TILES` to 600. `culled_items` grows,
  `draw_calls` stays the same.

## What You Learned

- Build a level once, in level coordinates, and move layers for the camera.
- Items off screen are skipped for you.
- An atlas lets the GPU draw many small pictures together.
- Keep what changes every frame on its own layer, so the rest is reused.
- Hide items you will show again, instead of destroying them.
- `ctx.render_stats` shows what each habit saves.

To free the level, destroy its layers and its atlas:
`destroy_atlas` frees every picture in it at once.

<!-- BEGIN COMPILED: scroll-release -->

```rust
    /// Free the level: its layers, and every picture in its atlas at once.
    pub fn release(&self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        ctx.renderer.destroy_layer(self.world)?;
        ctx.renderer.destroy_layer(self.actors)?;
        ctx.renderer.destroy_layer(self.hud)?;
        ctx.renderer.destroy_atlas(self.pictures)
    }
```
<!-- END COMPILED: scroll-release -->

[Performance](@/advanced/batching-performance.md) explains each of these costs
in more depth, with more numbers to watch. Next, put your game on a phone with
[Run on Android](@/tutorials/run-on-android.md).

## The Complete Game

<!-- BEGIN COMPILED: scroll-game -->

```rust
use engine::prelude::*;

const SCREEN: Vec2 = Vec2::new(640.0, 360.0);
const TILE: f32 = 64.0;
/// Ground tiles across the level: 60 x 64 = 3840 pixels, six screens.
const LEVEL_TILES: u32 = 60;
const LEVEL_WIDTH: f32 = LEVEL_TILES as f32 * TILE;
const GROUND_Y: f32 = SCREEN.y - TILE;
const CHARACTER_SIZE: f32 = 128.0;
const CHARACTER_Y: f32 = GROUND_Y - CHARACTER_SIZE;
const WALK_SPEED: f32 = 320.0;
const FRAME_TIME: f32 = 0.15;
const COIN_SIZE: f32 = 64.0;
const COIN_Y: f32 = GROUND_Y - 150.0;

const TILES: &str = "assets/tiles";

const KEYBOARD_BINDINGS: &[KeyboardBinding] = &[
    KeyboardBinding::player(KeyboardKey::ArrowLeft, PlayerId::P1, PlayerButton::Left),
    KeyboardBinding::player(KeyboardKey::ArrowRight, PlayerId::P1, PlayerButton::Right),
    KeyboardBinding::player(KeyboardKey::Enter, PlayerId::P1, PlayerButton::Start),
];

pub struct ScrollingLevelGame {
    /// The level's ground, bush and coin pictures, packed together.
    pictures: Atlas,
    /// The scenery and the coins: about a hundred items that never move.
    world: LayerId,
    /// Only the character, because it changes every frame.
    actors: LayerId,
    /// Text that stays in place on screen.
    hud: LayerId,
    character: ItemId,
    position: Vec2,
    idle: SpriteRegion,
    walk: [SpriteRegion; 2],
    walk_frame: usize,
    frame_timer: f32,
    coins: Vec<Coin>,
    score: u32,
    score_text: ItemId,
    stats_text: ItemId,
    stats_timer: f32,
}

struct Coin {
    item: ItemId,
    position: Vec2,
    collected: bool,
}

impl Game for ScrollingLevelGame {
    fn config() -> GameConfig {
        GameConfig {
            title: "Scroll a bigger level",
            internal_resolution: uvec2(640, 360),
            input: InputConfig::default().with_keyboard(KEYBOARD_BINDINGS),
            ..GameConfig::default()
        }
    }

    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        ctx.renderer.set_clear_color(Color::rgb(0.55, 0.78, 0.95));

        // The level's small pictures go into one atlas, so the GPU can draw
        // all the ground, bushes and coins in one go.
        let pictures = ctx.renderer.create_atlas()?;
        let ground = ctx
            .assets
            .load_image_in(pictures, &format!("{TILES}/terrain_grass_block_top.png"));
        let bush = ctx
            .assets
            .load_image_in(pictures, &format!("{TILES}/bush.png"));
        let coin_image = ctx
            .assets
            .load_image_in(pictures, &format!("{TILES}/coin_gold.png"));

        let world = ctx.renderer.create_layer(LayerConfig { priority: 0 })?;
        let actors = ctx.renderer.create_layer(LayerConfig { priority: 1 })?;
        let hud = ctx.renderer.create_layer(LayerConfig { priority: 100 })?;

        // The whole level is created once, in level coordinates: the first
        // tile is at x = 0, the last one at x = 3776, far off screen.
        for column in 0..LEVEL_TILES {
            let x = column as f32 * TILE;
            ctx.renderer.create_sprite(
                SpriteSource::Image(ground),
                SpriteInit::new(world).position(vec2(x, GROUND_Y)),
            )?;
            if column % 4 == 1 {
                ctx.renderer.create_sprite(
                    SpriteSource::Image(bush),
                    SpriteInit::new(world).position(vec2(x, GROUND_Y - TILE)),
                )?;
            }
        }
        let mut coins = Vec::new();
        for index in 0..12 {
            let position = vec2(400.0 + index as f32 * 290.0, COIN_Y);
            let item = ctx.renderer.create_sprite(
                SpriteSource::Image(coin_image),
                SpriteInit::new(world).position(position),
            )?;
            coins.push(Coin {
                item,
                position,
                collected: false,
            });
        }

        // The character, from the sprite sheet of tutorial 2. A sprite sheet
        // is already one picture, so it needs no atlas.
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
        let position = vec2(SCREEN.x / 2.0, CHARACTER_Y);
        let character = ctx.renderer.create_sprite(
            SpriteSource::SpriteRegion(idle),
            SpriteInit::new(actors)
                .position(position)
                .origin(vec2(CHARACTER_SIZE / 2.0, 0.0)),
        )?;

        let font = ctx.assets.load_ttf("assets/fonts/kenney_pixel.ttf");
        let label = |text: &str, y: f32| {
            TextInit::new(font, hud)
                .text(text)
                .font_size_px(24)
                .position(vec2(16.0, y))
                .color(Color::rgb(0.15, 0.15, 0.2))
        };
        let score_text = ctx
            .renderer
            .create_text(label("Coins: 0   (Enter: put the coins back)", 10.0))?;
        let stats_text = ctx.renderer.create_text(label("", 36.0))?;

        Ok(Self {
            pictures,
            world,
            actors,
            hud,
            character,
            position,
            idle,
            walk,
            walk_frame: 0,
            frame_timer: 0.0,
            coins,
            score: 0,
            score_text,
            stats_text,
            stats_timer: 0.0,
        })
    }

    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        self.walk(ctx)?;
        self.follow_with_camera(ctx)?;
        self.collect_coins(ctx)?;
        if ctx.input.players().p1().start().pressed() {
            self.put_coins_back(ctx)?;
        }
        self.show_stats(ctx)
    }
}

impl ScrollingLevelGame {
    /// Keep the character in the middle of the screen, and stop at the
    /// level's ends so the camera never shows past them.
    fn follow_with_camera(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        let left = (self.position.x - SCREEN.x / 2.0).clamp(0.0, LEVEL_WIDTH - SCREEN.x);
        let camera = Transform2D::translation(vec2(-left, 0.0));
        // Move the layers, not the items on them.
        ctx.renderer.set_layer_transform(self.world, camera)?;
        ctx.renderer.set_layer_transform(self.actors, camera)
    }

    fn collect_coins(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        let body = self.position - vec2(32.0, 0.0);
        for coin in &mut self.coins {
            let touching = overlaps(
                body,
                vec2(64.0, CHARACTER_SIZE),
                coin.position,
                Vec2::splat(COIN_SIZE),
            );
            if coin.collected || !touching {
                continue;
            }
            coin.collected = true;
            // Hide the coin rather than destroy it: the level can show it
            // again with one call.
            ctx.renderer
                .update_sprite(coin.item, SpriteMutation::new().visible(false))?;
            self.score += 1;
            ctx.renderer.update_text(
                self.score_text,
                TextMutation::new().text(format!(
                    "Coins: {}   (Enter: put the coins back)",
                    self.score
                )),
            )?;
        }
        Ok(())
    }

    fn put_coins_back(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        for coin in &mut self.coins {
            coin.collected = false;
            ctx.renderer
                .update_sprite(coin.item, SpriteMutation::new().visible(true))?;
        }
        Ok(())
    }

    /// Twice a second, show what the last frame cost.
    fn show_stats(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        self.stats_timer += ctx.dt.as_secs_f32();
        if self.stats_timer < 0.5 {
            return Ok(());
        }
        self.stats_timer = 0.0;
        let stats = ctx.render_stats;
        let line = format!(
            "draw calls {}   layers reused {} rebuilt {}   culled {}",
            stats.draw_calls, stats.layers_reused, stats.layers_rebuilt, stats.culled_items
        );
        ctx.renderer
            .update_text(self.stats_text, TextMutation::new().text(line))
    }

    /// Walk and animate as in tutorial 2, inside the level instead of the
    /// screen.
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
            .clamp(CHARACTER_SIZE / 2.0, LEVEL_WIDTH - CHARACTER_SIZE / 2.0);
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

    /// Free the level: its layers, and every picture in its atlas at once.
    pub fn release(&self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        ctx.renderer.destroy_layer(self.world)?;
        ctx.renderer.destroy_layer(self.actors)?;
        ctx.renderer.destroy_layer(self.hud)?;
        ctx.renderer.destroy_atlas(self.pictures)
    }
}

fn overlaps(a: Vec2, a_size: Vec2, b: Vec2, b_size: Vec2) -> bool {
    a.x < b.x + b_size.x && b.x < a.x + a_size.x && a.y < b.y + b_size.y && b.y < a.y + a_size.y
}
```
<!-- END COMPILED: scroll-game -->
