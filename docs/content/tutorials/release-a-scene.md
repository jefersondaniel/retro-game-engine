+++
title = "Change screens"
weight = 4
template = "page.html"
+++

Give your game a title screen. Press Enter to play. Collect the
three coins, see the result and press Enter for another round.

![The title shows the character, the goal of collecting three coins and the keys for starting, walking and returning.](../../course/04-title.png)

Start with [the complete file from lesson 03](@/tutorials/add-text-and-sound.md#the-complete-game).
Keep `src/main.rs` unchanged.

## The Plan

At the end of the last lesson, the character stopped in mid-step.
The only way to play again was to close the window.

This time the program will stay open. It will replace the finished
level with a menu.

There are three things the player sees, but only two kinds of screen
to write.

| What the player sees | What the game needs |
| --- | --- |
| Title | A picture, a heading and instructions |
| Playing | A level and its music |
| Result | The same menu with a different heading |

There is a question worth asking before writing any code. When you
leave the level, which things should disappear?

The coins, character and music should go. The next menu still needs
the font. You may also want to hear the end of the last coin sound.

That tells us where to keep each handle.

## Model The Screens

Find `KEYS` at the top of `src/lib.rs`. Keep the two arrow bindings.
Add these lines before the closing `];`.

```rust
    KeyboardBinding::player(KeyboardKey::Enter, PlayerId::P1, PlayerButton::Start),
    KeyboardBinding::system(KeyboardKey::Escape, SystemButton::Back),
```

Enter belongs to player 1. Escape drives Back, a system button.
We can use the same Back action on a host that supplies it directly.

### Remember the level's layers

Find `struct Level`. After `coin_image: Image,` insert:

```rust
    actors: LayerId,
    hud: LayerId,
```

Now find the `Ok(Self {` at the end of `Level::new`. Immediately
after `coin_image,` insert:

```rust
            actors,
            hud,
```

You already create these layers. Previously you only needed their
IDs while putting things on them. Now you will need the IDs again
when you leave.

### Describe one screen at a time

Below the last `impl Level` and above `pub struct Course`, add:

<!-- BEGIN COMPILED: course-04-types -->

```rust
struct Menu {
    layer: LayerId,
    picture: Image,
}

enum Screen {
    Menu(Menu),
    Playing(Level, Sound),
}
```
<!-- END COMPILED: course-04-types -->

An `enum` describes a choice. A `Screen` holds one of its variants
at a time.

`Screen::Menu` carries a `Menu` with a layer and picture.
`Screen::Playing` carries a `Level` and a music handle.

This makes it impossible for the game to be on the title and
playing a round at the same time. You do not have to keep several
yes-or-no flags in agreement.

Replace `pub struct Course` and its fields with:

<!-- BEGIN COMPILED: course-04-course -->

```rust
pub struct Course {
    font: Font,
    ping: Sound,
    screen: Screen,
}
```
<!-- END COMPILED: course-04-course -->

Only `level: Level` changed to `screen: Screen`. The font and the
coin sound stay with the game.

## Free A Screen's Things

Before writing the switch, give each screen a way to leave.

Put the following block immediately before `struct Menu`.

<!-- BEGIN COMPILED: course-04-release -->

```rust
impl Level {
    fn release(&self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        ctx.renderer.destroy_layer(self.actors)?;
        ctx.renderer.destroy_layer(self.hud)?;
        ctx.renderer.unload_image(self.walker.image)?;
        ctx.renderer.unload_image(self.coin_image)
    }
}
```
<!-- END COMPILED: course-04-release -->

There are two separate jobs here.

**Remove what is on screen.** Destroying `actors` removes the
character and coin sprites. Destroying `hud` removes the score.
You need no separate call for each item.

**Free what the level loaded.** The character sheet and coin image
are files the level no longer needs. Unloading the sheet's image
also removes the sprite sheet and the regions cut from it.

Destroying a layer alone would leave those loaded pictures in
memory. A game with a succession of large levels can run out of
memory that way.

Now put this block after `enum Screen`.

<!-- BEGIN COMPILED: course-04-screen-release -->

```rust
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
```
<!-- END COMPILED: course-04-screen-release -->

`match` lets you handle each possible screen. Because `release`
borrows the screen, the values inside the patterns are borrowed
too. `*music` gives `unload_sound` the sound handle itself.

The menu frees its layer and portrait. The playing screen frees
the level and unloads the music. Unloading a sound also stops its
playback.

The font and the coin sound are absent from both lists on purpose.
Their owner is still using them.

## Switch Screens

### Start a round

After `impl Screen`, add:

<!-- BEGIN COMPILED: course-04-start-level -->

```rust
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
```
<!-- END COMPILED: course-04-start-level -->

`Level::new` gives us the same three-coin game as before. Each
call makes a fresh `Run`, with zero coins and the character back
at the start.

The music is a loop at reduced volume. You ask for it once when
the level opens.

Remember why we skipped a coin sound that was not ready? Hearing
it a second late would suggest another pickup. Music is different.
It can begin when its file is ready and the browser allows audio.
A loop can wait for that.

### Make the menu

Immediately below `start_level`, add:

<!-- BEGIN COMPILED: course-04-menu -->

```rust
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
```
<!-- END COMPILED: course-04-menu -->

`heading: &str` lets the caller lend the menu a line of text.
The title and the result can use the same function.

`label` is the function you wrote for the score. Here it draws
several lines at different heights and sizes.

The portrait uses another picture from the pack. Notice where the
two handles go at the end of `menu`. We keep the layer to remove
all the items and the picture to unload its file.

### Read a press once

After `menu`, add:

<!-- BEGIN COMPILED: course-04-controls -->

```rust
fn start_pressed(ctx: &FrameContext<'_>) -> bool {
    ctx.input.players().p1().start().pressed()
}

fn back_pressed(ctx: &FrameContext<'_>) -> bool {
    ctx.input.system().back().pressed() || ctx.input.players().p1().b().pressed()
}
```
<!-- END COMPILED: course-04-controls -->

For walking you held a button down. For changing screens you want
one action when the button goes down.

`pressed()` gives you that action. Keeping Enter held after a win
should not start another round until you press it again.

When the game receives a system Back press, it returns to the title. So does the right-hand
face button on a controller. The engine calls that button `B`. Its
printed letter can differ. On the RetroPad it is A.

### Replace the current screen

After `pub struct Course` and before `impl Game for Course`, add:

<!-- BEGIN COMPILED: course-04-switch -->

```rust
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
```
<!-- END COMPILED: course-04-switch -->

Both functions do their work in the same order.

1. Ask the old screen to release what it owns.
2. Create the new screen.
3. Store the new screen in `self.screen`.

Why release first? Once you replace `self.screen`, you no longer
have the old screen's layer IDs and file handles. You need them
to tell the engine what to remove.

Releasing first also avoids keeping two complete levels in memory
during a switch.

### Open on the title

Find the game's `new` inside `impl Game for Course`.

Replace these two lines:

```rust
let level = Level::new(ctx, font)?;
Ok(Self { font, ping, level })
```

with:

```rust
let screen = menu(ctx, font, "Collect the coins")?;
Ok(Self { font, ping, screen })
```

The first screen now has no level and no music. Starting a round
will create both.

### Decide what to do each frame

Replace the game's `frame` function with:

<!-- BEGIN COMPILED: course-04-frame -->

```rust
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
```
<!-- END COMPILED: course-04-frame -->

The game first waits for the font and checks focus. Back takes
priority over the other buttons.

`match &mut self.screen` lets the playing branch change the level
it holds. The menu branch has no need to look inside its menu, so
it writes `_` for that value.

While playing, `level.update` still does all the work from lesson
03. When `won()` becomes true, the game opens a menu with the
result as its heading.

## Run It

```sh
cargo run --features native
```

Try a complete round.

1. Wait on the title. There should be no level music.
2. Press Enter or Start. The music should begin when ready.
3. Walk right to collect the first coin. Turn left.

![During play the character faces the second coin on the left. The score is one out of three.](../../course/04-playing.png)

4. Walk right again to collect the third coin.
5. Listen as the game changes screens.

![The result menu shows the character and the heading You got them all! Pressing Enter starts another round.](../../course/04-result.png)

The level music stops. The last coin sound can finish because the
game kept that sound loaded.

Press Enter. The new round should start at zero. Collect one coin,
press Escape or the right-hand face button and start again. The
unfinished score should be gone too.

**If the first screen is still the level**, check the `new` inside
`impl Game for Course`. There is also a `Level::new`. You need
both, and they do different jobs.

**If the music gets louder each round**, check that the playing
branch of `release` unloads its music and that `play` releases the
previous screen.

**If a menu picture is missing**, check the terminal or browser
console for `assets/characters/beige_front.png`. The text and
controls can still work without that picture.

On desktop you may see messages from the Ogg audio reader when
the music starts. An information message by itself is harmless.

## What You Learned

A screen has a lifetime. You create its items and load its files
when it opens. You can release them together when it closes.
Anything that must outlive a screen belongs somewhere that lasts
longer.

Try these changes.

1. Give the result a different heading. Keep the title unchanged.
2. Turn the music down to `0.15`. Keep the coin sound at its
   original volume.
3. **A little harder.** Show how many coins you collected when you
   press Back midway through a round. Read the score before
   releasing the level. Decide what Back should do from a menu.

Read [Freeing resources](@/concepts/resource-lifetime.md) for other
kinds of items and files.

Undo the experiments before continuing.

Next, [make the level six screens wide](@/tutorials/scroll-a-level.md).
Keep the title and the music. The third coin will be somewhere you
cannot see until you start walking.

## The Complete Game

This is all of `src/lib.rs`. The launcher in `src/main.rs` is still
the one from Quick Start.

<!-- BEGIN COMPILED: course-04-game -->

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

const WIDTH: f32 = 640.0;
const COINS: &[f32] = &[480.0, 192.0, 544.0];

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

struct Level {
    coin_image: Image,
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
        let coin_image = ctx.assets.load_image(COIN);
        let actors = ctx.renderer.create_layer(LayerConfig { priority: 1 })?;
        let hud = ctx.renderer.create_layer(LayerConfig { priority: 100 })?;

        let walker = Walker::new(ctx, actors)?;
        let coin = ctx.renderer.create_sprite(
            SpriteSource::Image(coin_image),
            SpriteInit::new(actors)
                .position(coin_position(COINS[0]))
                .origin(vec2(32.0, 0.0)),
        )?;

        let score = label(ctx, font, hud, "Loading...", vec2(320.0, 12.0), 30)?;

        Ok(Self {
            coin_image,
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
        Ok(font_ready(ctx, font)?
            && self.walker.ready(ctx)?
            && image_ready(ctx, self.coin_image, COIN)?)
    }

    fn show_score(&self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        ctx.renderer
            .update_text(self.score, TextMutation::new().text(self.run.score()))
    }
}

impl Level {
    fn pickup(&self, ctx: &mut FrameContext<'_>, ping: Sound) -> anyhow::Result<()> {
        play_coin(ctx, ping)?;

        let change = if self.run.won() {
            SpriteMutation::new().visible(false)
        } else {
            SpriteMutation::new().position(coin_position(COINS[self.run.taken]))
        };
        ctx.renderer.update_sprite(self.coin, change)
    }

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

        Ok(())
    }
}

impl Level {
    fn release(&self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        ctx.renderer.destroy_layer(self.actors)?;
        ctx.renderer.destroy_layer(self.hud)?;
        ctx.renderer.unload_image(self.walker.image)?;
        ctx.renderer.unload_image(self.coin_image)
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
<!-- END COMPILED: course-04-game -->
