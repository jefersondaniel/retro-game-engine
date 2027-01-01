+++
title = "Collect coins"
weight = 3
template = "page.html"
+++

Walk into a coin. Your score goes up, a sound plays and the next
coin appears somewhere else.

![The character has collected one of three coins. A new gold coin sits to the left. The score reads Coins 1/3 LEFT.](../../course/03-after.png)

Start with [the complete file from lesson 02](@/tutorials/animate-a-spritesheet.md#the-complete-game).
You already have everything you need to walk and turn.

Keep `src/main.rs` unchanged. All the work is in `src/lib.rs`.

## The Plan

There are three coins to collect, one at a time.

| Coin | Horizontal position |
| --- | ---: |
| First | 480 |
| Second | 192 |
| Third | 544 |

Your character starts at 96. You will walk right, left and right
again.

First make the coins and score work. Run the game. Then add the
sound. That way you can check the rules with the sound turned off.

## Detect A Pickup

Add these two constants above `pub struct Course`, after `impl Walker`.

<!-- BEGIN COMPILED: course-03-route -->

```rust
const WIDTH: f32 = 640.0;
const COINS: &[f32] = &[480.0, 192.0, 544.0];
```
<!-- END COMPILED: course-03-route -->

`COINS` is a list of positions in the order you visit them.
`COINS[0]` is the first position. `COINS.len()` is the number
of coins.

### How close is close enough?

![Two pairs of rectangles around the character and coin. With their centers 70 pixels apart the boxes are separate. At 40 pixels apart the boxes overlap. Their half-widths are 28 and 20 pixels.](../../course/03-collision.svg)

The character picture is 128 pixels wide, but there is empty space
on either side. Collecting a coin with that empty space would feel
strange.

Choose a smaller box around the body, 56 pixels wide. Give the coin
a box 40 pixels wide.

From the character's center to the edge of its box is 28 pixels.
From the coin's center to its edge is 20. The boxes start to
overlap when the centers are less than `28 + 20`, or 48 pixels
apart.

The helmet sticks out past the body. You may see it touch the
coin a little before the pickup.

Both boxes always cross the same horizontal line. There is no
jumping in this game, so checking the horizontal distance is enough.

Add these functions below the two constants.

<!-- BEGIN COMPILED: course-03-collision -->

```rust
fn touching(player_x: f32, coin_x: f32) -> bool {
    (player_x - coin_x).abs() < 48.0
}

fn coin_position(x: f32) -> Vec2 {
    vec2(x, 210.0)
}
```
<!-- END COMPILED: course-03-collision -->

`abs()` takes the distance without the sign. The same check works
whether the coin is on the left or the right.

`coin_position` puts each coin at the same height. Its argument
chooses how far along the path it sits.

### Keep the rules in one place

Below those functions, add `Run`.

<!-- BEGIN COMPILED: course-03-rules -->

```rust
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
```
<!-- END COMPILED: course-03-rules -->

`Run` remembers the character's position and how many coins you have.

`usize` is the number type Rust uses for positions in a list.
`taken` can do two jobs. With one coin collected, your score is
one and `COINS[1]` is where the next coin belongs.

Try following the first pickup through the code.

1. `advance` moves the character.
2. `touching` compares its new position with `COINS[0]`.
3. When they overlap, `taken` becomes one.
4. `score` looks at `COINS[1]`. It is behind the character, so
   the hint changes to `LEFT`.

After the third pickup, `taken` is three. There is no `COINS[3]`.
That is why the code checks `won()` before looking up another coin.

`format!` builds a string using the values inside the braces.
The game can work out the score without a font, a window or a
sound device. We will give it those things separately.

## Create The Coin, The Score, And The Sound

The score needs a font. The pack includes one in `assets/fonts`.

Above `const WIDTH`, add these lines.

<!-- BEGIN COMPILED: course-03-text -->

```rust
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
```
<!-- END COMPILED: course-03-text -->

`label` creates one text item and gives you its ID. Its position
is the horizontal center of the text because we chose `TextAlign::Center`.

The font can still be loading when the text is created.
`font_ready` checks for a missing or damaged file.

### Build the level

Below `impl Run`, add this block.

<!-- BEGIN COMPILED: course-03-level -->

```rust
const COIN: &str = "assets/tiles/coin_gold.png";

struct Level {
    coin_image: Image,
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
```
<!-- END COMPILED: course-03-level -->

`Level` brings the rules and their pictures together.

| Field | Why keep it? |
| --- | --- |
| `coin_image` | Check the file finished loading. |
| `walker` | Show the character in the right pose. |
| `coin` | Move the same coin sprite after a pickup. |
| `score` | Change the text already on screen. |
| `run` | Remember the position and the score. |
| `started` | Wait for the pictures and font before allowing movement. |

There are two layers. `actors` holds the character and coin.
`hud` holds the score. HUD means the information drawn over the
game.

A higher layer priority draws later, so the score appears above
the actors. Within the actors layer, the walker's `.z(1)` puts it
in front of the coin.

The coin picture is 64 pixels wide. Its origin is `(32, 0)`.
That makes its `x` the center used by `touching`.

The first label says `Loading...`. Once the files are ready,
`show_score` replaces those words with the score. We keep the
text item and change its contents.

## React To The Pickup

Add another `impl Level` below the first one. Rust lets you write
methods for the same type in more than one block.

<!-- BEGIN COMPILED: course-03-silent-collect -->

```rust
impl Level {
    fn pickup(&self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        let change = if self.run.won() {
            SpriteMutation::new().visible(false)
        } else {
            SpriteMutation::new().position(coin_position(COINS[self.run.taken]))
        };
        ctx.renderer.update_sprite(self.coin, change)
    }

    fn update(&mut self, ctx: &mut FrameContext<'_>, font: Font) -> anyhow::Result<()> {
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
            self.pickup(ctx)?;
            self.show_score(ctx)?;
        }

        Ok(())
    }
}
```
<!-- END COMPILED: course-03-silent-collect -->

The first part of `update` waits. The frame that finishes loading
puts the score on screen. Movement begins on the following frame.

`let old = self.run` takes a copy of the position and score before
moving. The `#[derive(Clone, Copy)]` above `Run` lets Rust copy
these two small numbers. Both the old and new values are available
for comparison.

If the score changed, a pickup happened. Move the coin and update
the label once. On the last pickup, hide the coin.

### Put the level in the game

Replace the old `Course` struct with:

<!-- BEGIN COMPILED: course-03-silent-course -->

```rust
pub struct Course {
    font: Font,
    level: Level,
}
```
<!-- END COMPILED: course-03-silent-course -->

Keep `config`. Replace `new` and `frame` inside `impl Game for Course`
with these two functions.

<!-- BEGIN COMPILED: course-03-silent-game -->

```rust
    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        ctx.renderer.set_clear_color(Color::rgb(0.55, 0.78, 0.95));
        let font = ctx.assets.load_ttf(FONT);
        let level = Level::new(ctx, font)?;
        Ok(Self { font, level })
    }

    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        self.level.update(ctx, self.font)
    }
```
<!-- END COMPILED: course-03-silent-game -->

The level now owns the walker and the position. Remove the old
`walker` and `x` fields from `Course` when you replace the struct.
There is only one position to update.

### Stop here and play

```sh
cargo run --features native
```

![The character approaches a coin on the right. The score reads Coins 0/3 RIGHT.](../../course/03-before.png)

Walk right. Watch the score go from zero to one. Release the arrow.
The next coin should wait on the left. Walk left to collect it and
right to collect the last one.

![All 3 coins! appears above the character. No coin remains on screen.](../../course/03-complete.png)

The game stops on the last walking picture. There is no restart
button yet. Close the window and run again for another round.

**If a coin counts too early**, check that the coin and the
character have their origins at the middle of the top edge.

**If the game stops with an index error**, look for a use of
`COINS[self.taken]` after the last pickup. Check `won()` first.

**If you see only the sky or Loading...**, read the terminal or
browser console. Check the font, the sheet and the coin picture
against the paths in the code.

Get all three coins working before adding the sound.

### Add a sound to each pickup

Above `const WIDTH`, after the text functions, insert:

<!-- BEGIN COMPILED: course-03-sound -->

```rust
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
```
<!-- END COMPILED: course-03-sound -->

A coin sound belongs to the moment you collect it. If the sound
has not loaded, or the browser has not enabled audio yet, skip it.
The player still gets the point.

`if let Err(error)` handles a failed playback request here.
A warning is enough. Losing a sound effect should not end the round.

There are four small changes to connect the sound.

**1. Keep the sound.** In `Course`, insert this field after
`font: Font,`.

```rust
ping: Sound,
```

**2. Ask for the file at startup.** In the game's `new`, immediately
after `let font = ctx.assets.load_ttf(FONT);`, insert:

```rust
let ping = ctx.assets.load_audio(PING);
```

Replace `Ok(Self { font, level })` with:

```rust
Ok(Self { font, ping, level })
```

**3. Pass the sound to the level.** In `frame`, replace
`self.level.update(ctx, self.font)` with:

```rust
self.level.update(ctx, self.font, self.ping)
```

In the first line of `Level::update`, change `font: Font` to
`font: Font, ping: Sound`. In the body, replace `self.pickup(ctx)?;`
with:

```rust
self.pickup(ctx, ping)?;
```

**4. Play it.** Replace the opening line of `pickup` with these
two lines. Keep the rest of the function.

```rust
fn pickup(&self, ctx: &mut FrameContext<'_>, ping: Sound) -> anyhow::Result<()> {
    play_coin(ctx, ping)?;
```

The handle travels from the game to the level to the pickup.
Passing a handle does not load another copy of the sound.

## Run It

```sh
cargo run --features native
```

Collect all three coins again. Listen for a sound on each pickup.
Stand still after the first one. There should be no second sound
until you collect the next coin.

In a browser, click the page or press a key before collecting a coin.
If you collected one while audio was locked, unlocking it later
should leave that earlier pickup silent.

**If the score changes but you hear nothing**, check for a warning
about `assets/sounds/coin.wav`. On desktop, check your output device.
In a browser, enable audio and collect another coin.

## What You Learned

The rules decide that a pickup happened. The pictures, score and
sound tell the player about it. You can change any of those three
without changing the rule.

Try these changes.

1. Give the last coin a different position. Keep its center between
   64 and 576 so the character can reach it.
2. Change the sound to `PlayParams::default().volume(0.5)`.
   Leave the scoring code alone.
3. **A little harder.** Add two positions to `COINS`. Make sure
   consecutive coins are far enough apart that standing still
   cannot collect the next one. Which other lines need changing?

Restore the three-coin route, then
[add a title screen and play again](@/tutorials/release-a-scene.md).

See [Text and fonts](@/concepts/text-fonts.md) and
[Audio](@/concepts/audio.md) for more ways to give feedback.

## The Complete Game

This is all of `src/lib.rs`, including sound. Keep `src/main.rs`
unchanged.

<!-- BEGIN COMPILED: course-03-game -->

```rust
use engine::prelude::*;

const KEYS: &[KeyboardBinding] = &[
    KeyboardBinding::player(KeyboardKey::ArrowLeft, PlayerId::P1, PlayerButton::Left),
    KeyboardBinding::player(KeyboardKey::ArrowRight, PlayerId::P1, PlayerButton::Right),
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

pub struct Course {
    font: Font,
    ping: Sound,
    level: Level,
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
        let level = Level::new(ctx, font)?;
        Ok(Self { font, ping, level })
    }

    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        self.level.update(ctx, self.font, self.ping)
    }
}

engine::run!(Course);
```
<!-- END COMPILED: course-03-game -->
