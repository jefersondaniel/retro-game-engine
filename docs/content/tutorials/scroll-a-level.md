+++
title = "Scroll a larger level"
weight = 5
template = "page.html"
+++

The third coin is somewhere beyond the right edge of the window.
Walk toward it. The ground starts to move under your feet. The
character stays near the middle and the score stays at the top.

![The character walks across grass toward a coin on the right. Two of eight coins have been collected. The score stays above the character.](../../course/05-middle.png)

You will make a level six screens wide, with eight coins to collect.

Start with [the complete file from lesson 04](@/tutorials/release-a-scene.md#the-complete-game).
Keep the title, the music, the result and the launcher. All the
changes are in `src/lib.rs`.

## The Plan

There are two different positions to think about.

- The character has a position **in the level**. It can walk from
  one end of the level to the other.
- The camera chooses which part of the level fits **on the screen**.

Imagine looking through a window cut in a long piece of paper.
Slide the paper to the left and you see farther to the right.

![A long level with the eight coins numbered in collection order. When the character is at 96, 1504 and 3776, the left edge of the view is at 0, 1184 and 3200.](../../course/05-camera.svg)

The level is 3,840 pixels wide. The window still shows 640 pixels
at a time.

Find `WIDTH` and `COINS`. Replace both constants with these.

<!-- BEGIN COMPILED: course-05-route -->

```rust
const WIDTH: f32 = 3840.0;
const COINS: &[f32] = &[480.0, 192.0, 1216.0, 1792.0, 1408.0, 2688.0, 3680.0, 3328.0];
```
<!-- END COMPILED: course-05-route -->

The numbers give the positions in the order you must visit them.
The first two are familiar. The third is at 1216.

Sometimes the next coin is farther along in the same direction.
Sometimes you have to turn around. That gives the direction beside
the score a job to do.

Leave `move_x`, `touching` and `Run` alone. They already use the
width and the list of coins.

## Group The Level's Pictures

Open the `assets/tiles/` folder. You will use three pictures from it.

| File | Where it goes |
| --- | --- |
| `terrain_grass_block_top.png` | Along the bottom of the level |
| `bush.png` | On the grass |
| `coin_gold.png` | At the next place to visit |

The ground and bushes appear together, over and over. They come
from separate files.

An **atlas** lets the engine pack small pictures into shared
textures. A texture is a picture the graphics chip can draw from.
Several neighboring sprites can then be drawn together without
switching textures.

The character already has a whole sheet of pictures. Keep loading
that sheet as before.

Find the `COIN` constant just above `struct Level`. Replace that
one constant with the following block.

<!-- BEGIN COMPILED: course-05-scenery -->

```rust
const COIN: &str = "assets/tiles/coin_gold.png";
const GRASS: &str = "assets/tiles/terrain_grass_block_top.png";
const BUSH: &str = "assets/tiles/bush.png";

struct Art {
    atlas: Atlas,
    world: LayerId,
    coin: Image,
    grass: Image,
    bush: Image,
}

impl Art {
    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        let atlas = ctx.renderer.create_atlas()?;
        let grass = ctx.assets.load_image_in(atlas, GRASS);
        let bush = ctx.assets.load_image_in(atlas, BUSH);
        let coin = ctx.assets.load_image_in(atlas, COIN);
        let world = ctx.renderer.create_layer(LayerConfig { priority: 0 })?;

        for column in 0..60 {
            let x = column as f32 * 64.0;
            ctx.renderer.create_sprite(
                SpriteSource::Image(grass),
                SpriteInit::new(world).position(vec2(x, 296.0)),
            )?;

            if column % 4 == 1 {
                ctx.renderer.create_sprite(
                    SpriteSource::Image(bush),
                    SpriteInit::new(world).position(vec2(x, 232.0)),
                )?;
            }
        }

        Ok(Self {
            atlas,
            world,
            coin,
            grass,
            bush,
        })
    }

    fn ready(&self, ctx: &FrameContext<'_>) -> anyhow::Result<bool> {
        Ok(image_ready(ctx, self.coin, COIN)?
            && image_ready(ctx, self.grass, GRASS)?
            && image_ready(ctx, self.bush, BUSH)?)
    }
}
```
<!-- END COMPILED: course-05-scenery -->

`Art` keeps the pictures and the layer for the ground and bushes.
They all belong to one visit to the level.

`load_image_in` gives you an `Image` just as `load_image` did.
You can use it in an ordinary sprite. The extra argument tells the
engine which atlas to put it in.

Keep the image handles. In `ready` you check the three files by
name, so a missing bush is as easy to find as a missing coin.

## Build The Level Once

Look at the loop in `Art::new`.

`0..60` starts at zero and stops before 60. That gives you 60
columns. Each is 64 pixels wide.

| Column | Left edge | What goes there |
| --- | --- | --- |
| 0 | 0 | Grass |
| 1 | 64 | Grass and a bush |
| 2 | 128 | Grass |
| 5 | 320 | Grass and a bush |
| 59 | 3776 | Grass |

`column % 4` is the remainder after dividing by four. It is 1 for
columns 1, 5, 9 and so on. That puts a bush in every fourth column.

The ground starts at y = 296. A bush is 64 pixels high, so it
starts at y = 232 and sits on the ground.

You have made 60 ground tiles and 15 bushes. Most of them are
outside the window. Leave them there. The renderer can skip things
far outside the view.

Now put `Art` in the level.

In `struct Level`, replace this field:

```rust
coin_image: Image,
```

with:

```rust
art: Art,
```

In `Level::new`, replace:

```rust
let coin_image = ctx.assets.load_image(COIN);
```

with:

```rust
let art = Art::new(ctx)?;
```

In the call that creates the coin sprite, replace:

```rust
SpriteSource::Image(coin_image),
```

with:

```rust
SpriteSource::Image(art.coin),
```

In the `Ok(Self {` at the end of `Level::new`, replace `coin_image,`
with `art,`.

Finally, replace the body of `Level::ready` with:

```rust
Ok(font_ready(ctx, font)? && self.walker.ready(ctx)? && self.art.ready(ctx)?)
```

The level now has three layers.

| Layer | Priority | What it holds |
| --- | --- | --- |
| `art.world` | 0 | The ground and bushes |
| `actors` | 1 | The character and the coin |
| `hud` | 100 | The score |

Why separate the character from the ground?

Every walking step changes the character. The grass is still the
same grass. With separate layers, the renderer can keep the work
it did for the scenery while it changes the two sprites in front.

## Follow With A Camera

Add this function just above `struct Level`.

<!-- BEGIN COMPILED: course-05-left -->

```rust
fn camera_left(x: f32) -> f32 {
    (x - 320.0).clamp(0.0, WIDTH - 640.0)
}
```
<!-- END COMPILED: course-05-left -->

`camera_left` returns the level position that should appear at the
left edge of the screen.

The middle of the picture is at x = 320. If the character is at
1504, the left edge should be at 1504 − 320 = 1184.

There are two places where that rule would show empty space.

- At the start, the camera cannot go left of zero.
- At the end, it cannot go past 3840 − 640 = 3200.

`clamp` keeps it between those limits.

![At the start of the level the character stands near the left edge. The first coin is visible on the right and the score reads zero out of eight.](../../course/05-left-edge.png)

Now add this `impl Level` before the one containing `update`.

<!-- BEGIN COMPILED: course-05-camera -->

```rust
impl Level {
    fn follow(&self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        let left = camera_left(self.run.x);
        let camera = Transform2D::translation(vec2(-left, 0.0));
        ctx.renderer.set_layer_transform(self.art.world, camera)?;
        ctx.renderer.set_layer_transform(self.actors, camera)
    }
}
```
<!-- END COMPILED: course-05-camera -->

Rust lets you put methods for the same type in several `impl`
blocks. Here it keeps the camera code together.

`Transform2D::translation` moves everything on a layer by the same
amount. The minus sign matters. To see 100 pixels farther right,
move the scenery and the actors 100 pixels left.

Give both layers the same transform. Leave the score alone.

Find the **last** `Ok(())` in `Level::update`. Replace it with:

```rust
self.follow(ctx)
```

Keep the early returns that wait for loading and focus.

The character's `x` still means its position in the level.
The coin uses level positions too. That is why the collision
test still works.

For example, put the character at 1160 and the coin at 1216.
They are 56 pixels apart. The camera subtracts 840 from both
positions. On screen they are at 320 and 376, still 56 pixels apart.

If you change the positions in `Run` to make the camera follow,
you lose that simple rule.

## Collect Coins By Hiding Them

Look at `pickup` again. You can keep it exactly as it is.

The player sees eight coins over the course of a round. The game
needs only one coin sprite. After a pickup, move it to the next
position. After the last one, `visible(false)` hides it.

A hidden sprite keeps its place in the drawing order. You can
bring it back with `visible(true)` if you need it again on the
same screen.

Here the last coin ends the round. The result replaces the level,
so the next round will create a fresh sprite.

There is one change to make when leaving the level. The level
owns a whole atlas now.

Replace the `impl Level` containing just `release` with this one.

<!-- BEGIN COMPILED: course-05-release -->

```rust
impl Level {
    fn release(&self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        ctx.renderer.destroy_layer(self.art.world)?;
        ctx.renderer.destroy_layer(self.actors)?;
        ctx.renderer.destroy_layer(self.hud)?;
        ctx.renderer.unload_image(self.walker.image)?;
        ctx.renderer.destroy_atlas(self.art.atlas)
    }
}
```
<!-- END COMPILED: course-05-release -->

Destroy the three layers first. That removes their sprites and
text. Unload the walking sheet separately. Destroying the atlas
frees the three pictures you loaded into it.

The title still owns its own picture. The game still owns the font
and the coin sound.

## Watch What A Frame Costs

You have left the renderer two useful choices. It can draw
neighboring tiles together, and it can reuse scenery it has
already prepared.

You can see both effects in the numbers from the last frame.
[Put a live counter on this level](@/advanced/batching-performance.md#watch-a-scrolling-level)
if you want to try it. The experiment also shows what changes when
you take the pictures out of the atlas.

You can finish the game without adding that counter.

## Run It

```sh
cargo run --features native
```

1. Press Enter or Start. Walk right to the first coin.
2. Walk left to the second. The hint now says RIGHT, but you cannot
   see the next coin.
3. Walk right again. Watch the character reach the middle of the
   screen. Keep walking. The bushes pass behind you.
4. Follow the hints. Near the far end the camera stops. The
   character can still walk toward the edge.
5. Turn back for the last coin. Start another round from the result.

![At the far end the character has moved to the right of center. Seven coins have been collected. The last coin is to the left.](../../course/05-right-edge.png)

If something looks wrong, try these checks.

| What you see | What to check |
| --- | --- |
| The character stops at the old edge | `WIDTH` is 3840. `move_x` still receives `WIDTH`. |
| The character walks out of sight | The last line of `update` calls `follow`. Check the minus sign in the translation. |
| The character slides past a coin without collecting it | Apply the camera to both `world` and `actors`. Keep `Run` and `COINS` in level coordinates. |
| The score moves away | Leave the `hud` layer out of `follow`. |
| The ground ends before the level does | Check the number of columns and the width of each tile. |
| A round ends with a file error | Check the three names under `assets/tiles/`, including their capitals. |

In a window wider than the game, the sky can continue beyond the
ends of the grass. That extra space is outside the 640-pixel picture.

## What You Learned

A level can be much larger than the screen. Give everything a place
in the level, then move the view. You can use the same positions
for walking, collecting coins and deciding which way to go.

Try these changes one at a time.

1. Put a bush in every third column.
2. Change the 320 in `camera_left` to 200. When you walk right,
   how much more of the path can you see ahead?
3. **A little harder.** Make the level eight screens wide. Extend
   the ground and add a coin near the new end. Make sure the
   camera still stops before it shows empty ground.

Undo the experiments before continuing.

Next, [give the player 25 seconds and remember the fastest finish](@/tutorials/finish-the-game.md).

## The Complete Game

This is all of `src/lib.rs`. Keep the launcher from Quick Start.

<!-- BEGIN COMPILED: course-05-game -->

```rust
use engine::prelude::*;

const KEYS: &[KeyboardBinding] = &[
    KeyboardBinding::player(KeyboardKey::ArrowLeft, PlayerId::P1, PlayerButton::Left),
    KeyboardBinding::player(KeyboardKey::ArrowRight, PlayerId::P1, PlayerButton::Right),
    KeyboardBinding::player(KeyboardKey::Enter, PlayerId::P1, PlayerButton::Start),
    KeyboardBinding::system(KeyboardKey::Escape, SystemButton::Back),
];

const SPEED: f32 = 300.0;

fn direction(ctx: &FrameContext<'_>) -> f32 {
    let player = ctx.input.players().p1();
    let mut direction = 0.0;
    if player.left().is_down() {
        direction -= 1.0;
    }
    if player.right().is_down() {
        direction += 1.0;
    }
    direction
}

fn move_x(x: f32, direction: f32, seconds: f32, width: f32) -> f32 {
    (x + direction * SPEED * seconds).clamp(64.0, width - 64.0)
}

fn image_ready(ctx: &FrameContext<'_>, image: Image, path: &str) -> anyhow::Result<bool> {
    if let Some(error) = ctx.renderer.image_error(image)? {
        anyhow::bail!("Could not load {path}: {error}");
    }
    Ok(ctx.renderer.image_status(image)? == ResourceStatus::Ready)
}

const SHEET: &str = "assets/characters/spritesheet-characters-default.png";

struct Walker {
    image: Image,
    item: ItemId,
    idle: SpriteRegion,
    steps: [SpriteRegion; 2],
    phase: f32,
}

impl Walker {
    fn new(ctx: &mut FrameContext<'_>, layer: LayerId) -> anyhow::Result<Self> {
        let image = ctx.assets.load_image(SHEET);
        let sheet = ctx.renderer.create_sprite_sheet(image)?;

        let mut cut = |x, y| -> anyhow::Result<SpriteRegion> {
            ctx.renderer
                .sprite_region(&sheet, SpriteRegionRect::new(x, y, 128, 128)?)
        };

        let idle = cut(645, 0)?;
        let steps = [cut(0, 129)?, cut(129, 129)?];

        let item = ctx.renderer.create_sprite(
            SpriteSource::SpriteRegion(idle),
            SpriteInit::new(layer)
                .position(vec2(96.0, 168.0))
                .origin(vec2(64.0, 0.0))
                .z(1),
        )?;

        Ok(Self {
            image,
            item,
            idle,
            steps,
            phase: 0.0,
        })
    }

    fn ready(&self, ctx: &FrameContext<'_>) -> anyhow::Result<bool> {
        if !image_ready(ctx, self.image, SHEET)? {
            return Ok(false);
        }
        for picture in [self.idle, self.steps[0], self.steps[1]] {
            if let Some(error) = ctx.renderer.sprite_region_error(picture)? {
                anyhow::bail!("Could not cut a walking picture from {SHEET}: {error}");
            }
            if ctx.renderer.sprite_region_status(picture)? != ResourceStatus::Ready {
                return Ok(false);
            }
        }
        Ok(true)
    }

    fn draw(
        &mut self,
        ctx: &mut FrameContext<'_>,
        old_x: f32,
        x: f32,
        seconds: f32,
    ) -> anyhow::Result<()> {
        let picture = if x == old_x {
            self.phase = 0.0;
            self.idle
        } else {
            self.phase = (self.phase + seconds) % 0.30;
            if self.phase < 0.15 {
                self.steps[0]
            } else {
                self.steps[1]
            }
        };

        let mut change = SpriteMutation::new()
            .position(vec2(x, 168.0))
            .source(SpriteSource::SpriteRegion(picture));

        if x != old_x {
            change = change.flip_h(x < old_x);
        }
        ctx.renderer.update_sprite(self.item, change)
    }
}

const FONT: &str = "assets/fonts/kenney_pixel.ttf";

fn font_ready(ctx: &FrameContext<'_>, font: Font) -> anyhow::Result<bool> {
    if let Some(error) = ctx.renderer.font_error(font)? {
        anyhow::bail!("Could not load {FONT}: {error}");
    }
    Ok(ctx.renderer.font_status(font)? == ResourceStatus::Ready)
}

fn label(
    ctx: &mut FrameContext<'_>,
    font: Font,
    layer: LayerId,
    text: &str,
    position: Vec2,
    size: u32,
) -> anyhow::Result<ItemId> {
    ctx.renderer.create_text(
        TextInit::new(font, layer)
            .text(text)
            .position(position)
            .font_size_px(size)
            .color(Color::rgb(0.08, 0.12, 0.20))
            .options(TextOptions::default().align(TextAlign::Center)),
    )
}

const PING: &str = "assets/sounds/coin.wav";

fn play_coin(ctx: &mut FrameContext<'_>, sound: Sound) -> anyhow::Result<()> {
    if let Some(error) = ctx.audio.sound_error(sound)? {
        engine::log::warn!("Could not load {PING}: {error}");
        return Ok(());
    }

    if ctx.audio.is_unlocked() && ctx.audio.sound_status(sound)? == ResourceStatus::Ready {
        if let Err(error) = ctx.audio.play(sound, PlayParams::default()) {
            engine::log::warn!("Could not play {PING}: {error}");
        }
    }
    Ok(())
}

const WIDTH: f32 = 3840.0;
const COINS: &[f32] = &[480.0, 192.0, 1216.0, 1792.0, 1408.0, 2688.0, 3680.0, 3328.0];

fn touching(player_x: f32, coin_x: f32) -> bool {
    (player_x - coin_x).abs() < 48.0
}

fn coin_position(x: f32) -> Vec2 {
    vec2(x, 210.0)
}

#[derive(Clone, Copy)]
struct Run {
    x: f32,
    taken: usize,
}

impl Run {
    fn new() -> Self {
        Self { x: 96.0, taken: 0 }
    }

    fn won(&self) -> bool {
        self.taken == COINS.len()
    }

    fn advance(&mut self, direction: f32, seconds: f32) {
        if self.won() {
            return;
        }
        self.x = move_x(self.x, direction, seconds, WIDTH);
        if touching(self.x, COINS[self.taken]) {
            self.taken += 1;
        }
    }

    fn score(&self) -> String {
        if self.won() {
            return format!("All {} coins!", self.taken);
        }
        let hint = if COINS[self.taken] < self.x {
            "LEFT"
        } else {
            "RIGHT"
        };
        format!("Coins {}/{}    {hint}", self.taken, COINS.len())
    }
}

const COIN: &str = "assets/tiles/coin_gold.png";
const GRASS: &str = "assets/tiles/terrain_grass_block_top.png";
const BUSH: &str = "assets/tiles/bush.png";

struct Art {
    atlas: Atlas,
    world: LayerId,
    coin: Image,
    grass: Image,
    bush: Image,
}

impl Art {
    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        let atlas = ctx.renderer.create_atlas()?;
        let grass = ctx.assets.load_image_in(atlas, GRASS);
        let bush = ctx.assets.load_image_in(atlas, BUSH);
        let coin = ctx.assets.load_image_in(atlas, COIN);
        let world = ctx.renderer.create_layer(LayerConfig { priority: 0 })?;

        for column in 0..60 {
            let x = column as f32 * 64.0;
            ctx.renderer.create_sprite(
                SpriteSource::Image(grass),
                SpriteInit::new(world).position(vec2(x, 296.0)),
            )?;

            if column % 4 == 1 {
                ctx.renderer.create_sprite(
                    SpriteSource::Image(bush),
                    SpriteInit::new(world).position(vec2(x, 232.0)),
                )?;
            }
        }

        Ok(Self {
            atlas,
            world,
            coin,
            grass,
            bush,
        })
    }

    fn ready(&self, ctx: &FrameContext<'_>) -> anyhow::Result<bool> {
        Ok(image_ready(ctx, self.coin, COIN)?
            && image_ready(ctx, self.grass, GRASS)?
            && image_ready(ctx, self.bush, BUSH)?)
    }
}

fn camera_left(x: f32) -> f32 {
    (x - 320.0).clamp(0.0, WIDTH - 640.0)
}

struct Level {
    art: Art,
    actors: LayerId,
    hud: LayerId,
    walker: Walker,
    coin: ItemId,
    score: ItemId,
    run: Run,
    started: bool,
}

impl Level {
    fn new(ctx: &mut FrameContext<'_>, font: Font) -> anyhow::Result<Self> {
        let art = Art::new(ctx)?;
        let actors = ctx.renderer.create_layer(LayerConfig { priority: 1 })?;
        let hud = ctx.renderer.create_layer(LayerConfig { priority: 100 })?;

        let walker = Walker::new(ctx, actors)?;
        let coin = ctx.renderer.create_sprite(
            SpriteSource::Image(art.coin),
            SpriteInit::new(actors)
                .position(coin_position(COINS[0]))
                .origin(vec2(32.0, 0.0)),
        )?;

        let score = label(ctx, font, hud, "Loading...", vec2(320.0, 12.0), 30)?;

        Ok(Self {
            art,
            actors,
            hud,
            walker,
            coin,
            score,
            run: Run::new(),
            started: false,
        })
    }

    fn ready(&self, ctx: &FrameContext<'_>, font: Font) -> anyhow::Result<bool> {
        Ok(font_ready(ctx, font)? && self.walker.ready(ctx)? && self.art.ready(ctx)?)
    }

    fn show_score(&self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        ctx.renderer
            .update_text(self.score, TextMutation::new().text(self.run.score()))
    }

    fn pickup(&self, ctx: &mut FrameContext<'_>, ping: Sound) -> anyhow::Result<()> {
        play_coin(ctx, ping)?;

        let change = if self.run.won() {
            SpriteMutation::new().visible(false)
        } else {
            SpriteMutation::new().position(coin_position(COINS[self.run.taken]))
        };
        ctx.renderer.update_sprite(self.coin, change)
    }
}

impl Level {
    fn follow(&self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        let left = camera_left(self.run.x);
        let camera = Transform2D::translation(vec2(-left, 0.0));
        ctx.renderer.set_layer_transform(self.art.world, camera)?;
        ctx.renderer.set_layer_transform(self.actors, camera)
    }
}

impl Level {
    fn update(
        &mut self,
        ctx: &mut FrameContext<'_>,
        font: Font,
        ping: Sound,
    ) -> anyhow::Result<()> {
        if !self.started {
            if self.ready(ctx, font)? {
                self.started = true;
                self.show_score(ctx)?;
            }
            return Ok(());
        }

        if !ctx.focused || self.run.won() {
            return Ok(());
        }

        let old = self.run;
        let seconds = ctx.dt.as_secs_f32();
        self.run.advance(direction(ctx), seconds);
        self.walker.draw(ctx, old.x, self.run.x, seconds)?;

        if self.run.taken != old.taken {
            self.pickup(ctx, ping)?;
            self.show_score(ctx)?;
        }

        self.follow(ctx)
    }
}

impl Level {
    fn release(&self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        ctx.renderer.destroy_layer(self.art.world)?;
        ctx.renderer.destroy_layer(self.actors)?;
        ctx.renderer.destroy_layer(self.hud)?;
        ctx.renderer.unload_image(self.walker.image)?;
        ctx.renderer.destroy_atlas(self.art.atlas)
    }
}

struct Menu {
    layer: LayerId,
    picture: Image,
}

enum Screen {
    Menu(Menu),
    Playing(Level, Sound),
}

impl Screen {
    fn release(&self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        match self {
            Screen::Menu(menu) => {
                ctx.renderer.destroy_layer(menu.layer)?;
                ctx.renderer.unload_image(menu.picture)
            }
            Screen::Playing(level, music) => {
                level.release(ctx)?;
                ctx.audio.unload_sound(*music)
            }
        }
    }
}

fn start_level(ctx: &mut FrameContext<'_>, font: Font) -> anyhow::Result<Screen> {
    let level = Level::new(ctx, font)?;
    let music = ctx.assets.load_audio("assets/music/adventure.ogg");

    if let Err(error) = ctx
        .audio
        .play(music, PlayParams::default().looped().volume(0.3))
    {
        engine::log::warn!("Could not start the level music: {error}");
    }

    Ok(Screen::Playing(level, music))
}

fn menu(ctx: &mut FrameContext<'_>, font: Font, heading: &str) -> anyhow::Result<Screen> {
    let layer = ctx.renderer.create_layer(LayerConfig { priority: 100 })?;
    label(ctx, font, layer, heading, vec2(320.0, 36.0), 48)?;

    let goal = format!("Collect {} coins", COINS.len());
    label(ctx, font, layer, &goal, vec2(320.0, 130.0), 32)?;
    label(
        ctx,
        font,
        layer,
        "Enter or Start to play",
        vec2(320.0, 188.0),
        32,
    )?;
    label(
        ctx,
        font,
        layer,
        "Left and Right to walk",
        vec2(320.0, 242.0),
        26,
    )?;
    label(
        ctx,
        font,
        layer,
        "Escape or right face button for title",
        vec2(320.0, 276.0),
        24,
    )?;

    let picture = ctx.assets.load_image("assets/characters/beige_front.png");
    ctx.renderer.create_sprite(
        SpriteSource::Image(picture),
        SpriteInit::new(layer).position(vec2(24.0, 120.0)),
    )?;
    Ok(Screen::Menu(Menu { layer, picture }))
}

fn start_pressed(ctx: &FrameContext<'_>) -> bool {
    ctx.input.players().p1().start().pressed()
}

fn back_pressed(ctx: &FrameContext<'_>) -> bool {
    ctx.input.system().back().pressed() || ctx.input.players().p1().b().pressed()
}

pub struct Course {
    font: Font,
    ping: Sound,
    screen: Screen,
}

impl Course {
    fn show_menu(&mut self, ctx: &mut FrameContext<'_>, heading: &str) -> anyhow::Result<()> {
        self.screen.release(ctx)?;
        self.screen = menu(ctx, self.font, heading)?;
        Ok(())
    }

    fn play(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        self.screen.release(ctx)?;
        self.screen = start_level(ctx, self.font)?;
        Ok(())
    }
}

impl Game for Course {
    fn config() -> GameConfig {
        GameConfig {
            title: "Collect the coins",
            internal_resolution: uvec2(640, 360),
            render_resolution: RenderResolution::Logical,
            input: InputConfig::default().with_keyboard(KEYS),
            ..GameConfig::default()
        }
    }

    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        ctx.renderer.set_clear_color(Color::rgb(0.55, 0.78, 0.95));
        let font = ctx.assets.load_ttf(FONT);
        let ping = ctx.assets.load_audio(PING);
        let screen = menu(ctx, font, "Collect the coins")?;
        Ok(Self { font, ping, screen })
    }

    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        if !font_ready(ctx, self.font)? || !ctx.focused {
            return Ok(());
        }

        if back_pressed(ctx) {
            return self.show_menu(ctx, "Collect the coins");
        }

        match &mut self.screen {
            Screen::Menu(_) => {
                if start_pressed(ctx) {
                    self.play(ctx)?;
                }
            }
            Screen::Playing(level, _) => {
                level.update(ctx, self.font, self.ping)?;
                if level.run.won() {
                    self.show_menu(ctx, "You got them all!")?;
                }
            }
        }
        Ok(())
    }
}

engine::run!(Course);
```
<!-- END COMPILED: course-05-game -->
