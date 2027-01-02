+++
title = "Add touch controls"
weight = 7
template = "page.html"
+++

Tap to start. Hold the ground on the right to walk right.
Slide your finger across the middle to turn around. Lift it
to stop.

![The character walks to the right. LEFT and RIGHT are printed on the ground. MENU is in the upper right. The score, clock and best time remain above the level.](../../course/07-touch.png)

You can play a whole round with one finger. The arrow keys and
controller still work. You can also try the new controls with
a mouse.

Start with [the complete file from lesson 06](@/tutorials/finish-the-game.md#the-complete-game).
All the changes are in `src/lib.rs`.

## The Plan

A finger can do two quite different things.

- **Tap** to start a round or go back to the title. One touch
  should cause one change of screen.
- **Hold** to walk. Each frame, look at where the finger is now.

The engine gives you a pointer. It has a position and a primary
button. The primary button is down while the finger touches the
screen or the main mouse button is held.

![The bottom 64 pixels of the level are divided into two equal halves. Hold the left half to walk left and the right half to walk right. Tap the upper right corner to leave the round.](../../course/07-controls.svg)

Here are the areas in the game's 640 by 360 picture.

| Action | Where | When |
| --- | --- | --- |
| Start or play again | Across the menu, from y = 140 up to 240 | Press |
| Walk left | Ground, y at least 296 and x below 320 | Hold |
| Walk right | Ground, y at least 296 and x at least 320 | Hold |
| Return to the title | x at least 504 and y below 60 | Press |

The start area ends before the ground begins. A finger that
starts the game can stay down without immediately moving the
character.

The camera makes no difference to these numbers. The pointer
uses positions in the picture on screen. That is also where the
controls will be drawn.

If a quick tap does nothing, hold until the screen changes. The engine
can miss [a tap between samples](@/concepts/pointer-touch.md#when-a-tap-disappears).

## Walk While A Finger Is Down

Find `direction`. Add this block at the start of the function,
before `let player = ctx.input.players().p1();`.

<!-- BEGIN COMPILED: course-07-movement -->

```rust
    let pointer = ctx.input.pointer();

    if pointer.primary().is_down() {
        if let Some(position) = pointer.position() {
            if position.y >= 296.0 {
                return if position.x < 320.0 { -1.0 } else { 1.0 };
            }
        }
    }
```
<!-- END COMPILED: course-07-movement -->

Read it from the outside in.

1. Is the primary button down?
2. Is there a position inside the game picture?
3. Is that position on the ground?
4. Which half of the ground is it on?

The position is an `Option`. A pointer can be outside the picture,
for example in the bars beside a game in a wide window. In that
case there is no game position to use.

`if let Some(position)` gives the position a name only when one
exists.

The `return` inside the last `if` gives the finger control of the
walk while it is on the ground. If the finger is elsewhere, the
function continues into the keyboard and controller code you
already have.

Keep `move_x` as it is. The game still uses the same speed and
the same limits whichever control you use.

Why read the position every frame? Try holding the right side,
then sliding to the left without lifting. There is no second press.
The position alone tells you when to turn around.

## Tap To Change Screens

Find `start_pressed` and `back_pressed`. Replace both functions.

<!-- BEGIN COMPILED: course-07-controls -->

```rust
fn start_pressed(ctx: &FrameContext<'_>) -> bool {
    if ctx.input.players().p1().start().pressed() {
        return true;
    }

    let pointer = ctx.input.pointer();
    if pointer.primary().pressed() {
        if let Some(position) = pointer.position() {
            return (140.0..240.0).contains(&position.y);
        }
    }
    false
}

fn back_pressed(ctx: &FrameContext<'_>) -> bool {
    if ctx.input.system().back().pressed() || ctx.input.players().p1().b().pressed() {
        return true;
    }

    let pointer = ctx.input.pointer();
    if pointer.primary().pressed() {
        if let Some(position) = pointer.position() {
            return position.x >= 504.0 && position.y < 60.0;
        }
    }
    false
}
```
<!-- END COMPILED: course-07-controls -->

These functions use `pressed()`. It is true on the frame when
a press begins. `is_down()` stays true for the rest of the hold.

If you used `is_down()` for Start, a finger waiting on the result
could start another game without a new tap.

`(140.0..240.0).contains(&position.y)` checks whether the height
is at least 140 and below 240. It accepts the whole width of the
menu. You do not have to hit an individual letter.

The top right corner acts like Escape or the right-hand face
button. The Back check in `frame` already comes before the check for
Start. Keep that order.

You can also tap that corner on a result to return to the title.
The corner has a label during play.

## Show Where To Touch

A player with a keyboard can guess the arrow keys. A player with
a sheet of glass needs to know where to put a finger.

Add this method inside the `impl Level` that holds `follow`,
just above `follow`.

<!-- BEGIN COMPILED: course-07-labels -->

```rust
    fn controls(&self, ctx: &mut FrameContext<'_>, font: Font) -> anyhow::Result<()> {
        label(ctx, font, self.hud, "MENU", vec2(570.0, 14.0), 26)?;
        label(ctx, font, self.hud, "LEFT", vec2(160.0, 322.0), 30)?;
        label(ctx, font, self.hud, "RIGHT", vec2(480.0, 322.0), 30)?;
        Ok(())
    }
```
<!-- END COMPILED: course-07-labels -->

Use the `hud` layer. You want the words to stay under the player's
finger when the scenery scrolls.

The ground begins at 296. The words sit a little lower, on the
plain part of the tile. Their centers are at 160 and 480, halfway
across each walking area.

`label` makes text. The tests in `direction` and `back_pressed`
make the controls work. Changing the letters alone does not
change where a finger works.

### Create the labels once

At the end of `Level::new`, find the `Ok(Self {` that starts
the finished level.

Replace:

```rust
Ok(Self {
```

with:

```rust
let level = Self {
```

Leave all the fields in place. Replace the `})` that finishes
that same value with:

```rust
};
level.controls(ctx, font)?;
Ok(level)
```

You have given the new level a name so you can ask it to create
the controls before returning it.

There is no new cleanup code. The controls are text on the level's
existing `hud` layer. They leave with that layer.

### Change the instructions

Replace the whole `menu` function with this one.

<!-- BEGIN COMPILED: course-07-menu -->

```rust
fn menu(ctx: &mut FrameContext<'_>, font: Font, heading: &str) -> anyhow::Result<Screen> {
    let layer = ctx.renderer.create_layer(LayerConfig { priority: 100 })?;
    label(ctx, font, layer, heading, vec2(320.0, 12.0), 38)?;

    let goal = format!("Collect {} coins in {} seconds", COINS.len(), LIMIT);
    label(ctx, font, layer, &goal, vec2(320.0, 108.0), 30)?;
    label(ctx, font, layer, "Tap here to play", vec2(320.0, 160.0), 38)?;
    label(
        ctx,
        font,
        layer,
        "or press Enter or Start",
        vec2(320.0, 206.0),
        25,
    )?;
    label(
        ctx,
        font,
        layer,
        "Hold either side of the ground to walk",
        vec2(320.0, 264.0),
        24,
    )?;
    label(
        ctx,
        font,
        layer,
        "Arrow keys and controllers work too",
        vec2(320.0, 298.0),
        23,
    )?;

    let picture = ctx.assets.load_image("assets/characters/beige_front.png");
    ctx.renderer.create_sprite(
        SpriteSource::Image(picture),
        SpriteInit::new(layer).position(vec2(24.0, 120.0)),
    )?;
    Ok(Screen::Menu(Menu { layer, picture }))
}
```
<!-- END COMPILED: course-07-menu -->

The same function builds the title and the result. That gives
a player who has just lost the same place to tap for another try.

Keep the picture at the end of the function. The menu still owns
it and releases it when you leave.

![The title shows the character, the goal and the best time. Tap here to play is in the middle. Smaller words explain Enter, Start and holding either side of the ground.](../../course/07-title.png)

## Run It

Try the mouse first.

```sh
cargo run --features native
```

1. Press the main mouse button on `Tap here to play`. Keep it
   down. The character should stand still.
2. Drag down to the right half of the ground. The character
   starts walking.
3. Without letting go, drag across the middle. The character
   turns.
4. Release the button. The character stops.
5. Click MENU. Start another round with Enter. Walk with the
   arrow keys.

Now try the browser.

```sh
cargo rge web --serve
```

Open <http://127.0.0.1:3000/>. You can use the mouse here too.
If your browser has a touch simulator, try the same steps with
one simulated finger.

![The browser showing the complete game in a wide phone-sized view. Both walking areas and the menu control fit on screen.](../../course/07-phone.png)

Hold the phone sideways. The exported page can cut off the right
side of the game when the phone is upright.

The course has been played with a simulated finger at this size.
It still needs a try on a real phone.

If the game starts quietly, click, tap or press a key in the page.
A browser can keep sound locked until it receives input. Coins
collected while it was locked still count. Their sounds do not
play later.

| What happens | What to check |
| --- | --- |
| A tap starts the game but walking lasts only one frame | Use `is_down()` in `direction`. |
| Sliding across the middle does nothing | Read `position()` inside `direction` every frame. |
| The character walks as soon as you tap Play | Check the test for y at least 296. |
| MENU does nothing when you slide onto it | Lift and tap the corner. It needs a new press. |
| Touch works near the start but fails farther along | Use the pointer position directly. Leave the camera offset out of the touch tests. |
| The controls move with the grass | Create the labels on `self.hud`. |
| A key no longer works | Keep the original player input after the new block in `direction`. |

The pointer gives this game one finger to follow. For a game
that must walk and press a separate action button at the same
time, read the [current input limits](@/concepts/input.md#system-pointer-and-text)
before designing the controls.

## What You Learned

A tap asks for something to happen once. A hold asks what should
be happening now. Both use the same pointer.

The words on a control and the area where it works are separate
choices. A large area can make a small word easy to use.

Try these changes.

1. Move the LEFT and RIGHT words higher. Check whether your finger
   covers them while you play.
2. Leave a narrow strip in the middle of the ground where the
   character stands still. Return `0.0` there.
3. **A little harder.** Put a visible way back to the title on
   the result. Keep the title uncluttered. Decide how `menu`
   will know which screen it is building.

Restore the original controls before continuing.

Next, [make a copy someone else can play](@/tutorials/share-your-game.md).

## The Complete Game

This is the finished `src/lib.rs`. Keep the one-line `src/main.rs`
from Quick Start.

<!-- BEGIN COMPILED: course-07-game -->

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
    let pointer = ctx.input.pointer();

    if pointer.primary().is_down() {
        if let Some(position) = pointer.position() {
            if position.y >= 296.0 {
                return if position.x < 320.0 { -1.0 } else { 1.0 };
            }
        }
    }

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

const LIMIT: f32 = 25.0;

#[derive(Clone, Copy)]
struct Run {
    x: f32,
    taken: usize,
    elapsed: f32,
}

impl Run {
    fn new() -> Self {
        Self {
            x: 96.0,
            taken: 0,
            elapsed: 0.0,
        }
    }

    fn won(&self) -> bool {
        self.taken == COINS.len()
    }

    fn lost(&self) -> bool {
        !self.won() && self.elapsed >= LIMIT
    }

    fn advance(&mut self, direction: f32, seconds: f32) {
        if self.won() || self.lost() {
            return;
        }

        self.elapsed += seconds;
        if self.lost() {
            return;
        }

        self.x = move_x(self.x, direction, seconds, WIDTH);
        if touching(self.x, COINS[self.taken]) {
            self.taken += 1;
        }
    }

    fn seconds_left(&self) -> u32 {
        (LIMIT - self.elapsed).max(0.0).ceil() as u32
    }

    fn tenths(&self) -> u32 {
        (self.elapsed * 10.0).ceil() as u32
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

        format!(
            "Coins {}/{}    {hint}    {} s",
            self.taken,
            COINS.len(),
            self.seconds_left(),
        )
    }
}

fn time_text(tenths: u32) -> String {
    format!("{}.{} s", tenths / 10, tenths % 10)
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

        let level = Self {
            art,
            actors,
            hud,
            walker,
            coin,
            score,
            run: Run::new(),
            started: false,
        };
        level.controls(ctx, font)?;
        Ok(level)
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
    fn controls(&self, ctx: &mut FrameContext<'_>, font: Font) -> anyhow::Result<()> {
        label(ctx, font, self.hud, "MENU", vec2(570.0, 14.0), 26)?;
        label(ctx, font, self.hud, "LEFT", vec2(160.0, 322.0), 30)?;
        label(ctx, font, self.hud, "RIGHT", vec2(480.0, 322.0), 30)?;
        Ok(())
    }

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

        if !ctx.focused || self.run.won() || self.run.lost() {
            return Ok(());
        }

        let old = self.run;
        let seconds = ctx.dt.as_secs_f32();
        self.run.advance(direction(ctx), seconds);
        self.walker.draw(ctx, old.x, self.run.x, seconds)?;

        if self.run.taken != old.taken {
            self.pickup(ctx, ping)?;
        }
        if self.run.taken != old.taken || self.run.seconds_left() != old.seconds_left() {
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
    label(ctx, font, layer, heading, vec2(320.0, 12.0), 38)?;

    let goal = format!("Collect {} coins in {} seconds", COINS.len(), LIMIT);
    label(ctx, font, layer, &goal, vec2(320.0, 108.0), 30)?;
    label(ctx, font, layer, "Tap here to play", vec2(320.0, 160.0), 38)?;
    label(
        ctx,
        font,
        layer,
        "or press Enter or Start",
        vec2(320.0, 206.0),
        25,
    )?;
    label(
        ctx,
        font,
        layer,
        "Hold either side of the ground to walk",
        vec2(320.0, 264.0),
        24,
    )?;
    label(
        ctx,
        font,
        layer,
        "Arrow keys and controllers work too",
        vec2(320.0, 298.0),
        23,
    )?;

    let picture = ctx.assets.load_image("assets/characters/beige_front.png");
    ctx.renderer.create_sprite(
        SpriteSource::Image(picture),
        SpriteInit::new(layer).position(vec2(24.0, 120.0)),
    )?;
    Ok(Screen::Menu(Menu { layer, picture }))
}

fn start_pressed(ctx: &FrameContext<'_>) -> bool {
    if ctx.input.players().p1().start().pressed() {
        return true;
    }

    let pointer = ctx.input.pointer();
    if pointer.primary().pressed() {
        if let Some(position) = pointer.position() {
            return (140.0..240.0).contains(&position.y);
        }
    }
    false
}

fn back_pressed(ctx: &FrameContext<'_>) -> bool {
    if ctx.input.system().back().pressed() || ctx.input.players().p1().b().pressed() {
        return true;
    }

    let pointer = ctx.input.pointer();
    if pointer.primary().pressed() {
        if let Some(position) = pointer.position() {
            return position.x >= 504.0 && position.y < 60.0;
        }
    }
    false
}

const BEST_KEY: &str = "best-time";

fn read_time(bytes: &[u8]) -> Option<u32> {
    let bytes: [u8; 4] = bytes.try_into().ok()?;
    let time = u32::from_le_bytes(bytes);
    if time > 0 && time <= (LIMIT * 10.0) as u32 {
        Some(time)
    } else {
        None
    }
}

fn save_time(storage: &mut Storage, time: u32) -> Result<(), StorageError> {
    if let Some(old) = storage
        .get(BEST_KEY)
        .filter(|bytes| read_time(bytes).is_none())
    {
        storage.set("backup-best-time", old.to_vec())?;
    }
    storage.set(BEST_KEY, time.to_le_bytes())
}

fn faster(best: Option<u32>, time: u32) -> bool {
    match best {
        Some(previous) => time < previous,
        None => true,
    }
}

struct Record {
    best: Option<u32>,
    writable: bool,
    request: Option<StorageFlush>,
    message: &'static str,
}

impl Record {
    fn load(storage: &Storage) -> Self {
        let bytes = storage.get(BEST_KEY);
        let best = bytes.and_then(read_time);
        let writable =
            storage.is_enabled() && !matches!(storage.status(), StorageStatus::Failed(_));
        if bytes.is_some() && best.is_none() {
            engine::log::warn!("Unreadable best time. Starting without a record.");
        }

        Self {
            best,
            writable,
            request: None,
            message: if writable { "" } else { "Session only" },
        }
    }

    fn finish(&mut self, storage: &mut Storage, run: Run) {
        if !run.won() || !faster(self.best, run.tenths()) {
            return;
        }

        let time = run.tenths();
        self.best = Some(time);

        if !self.writable {
            return;
        }

        match save_time(storage, time) {
            Ok(()) => {
                self.request = Some(storage.flush());
                self.message = "Saving...";
            }
            Err(error) => {
                engine::log::warn!("Could not save the best time: {error}");
                self.request = None;
                self.message = "Session only";
            }
        }
    }

    fn poll(&mut self, storage: &Storage) -> bool {
        let Some(request) = self.request else {
            return false;
        };

        let previous = self.message;
        match storage.flush_status(request) {
            StorageFlushStatus::Saving => self.message = "Saving...",
            StorageFlushStatus::Saved => {
                self.request = None;
                self.message = "Saved";
            }
            StorageFlushStatus::Failed => self.message = "Save failed",
        }
        self.message != previous
    }

    fn text(&self) -> String {
        let best = match self.best {
            Some(time) => time_text(time),
            None => String::from("--"),
        };
        format!("Best {best}    {}", self.message)
    }
}

pub struct Course {
    font: Font,
    ping: Sound,
    screen: Screen,
    record: Record,
    record_text: ItemId,
}

impl Course {
    fn show_menu(&mut self, ctx: &mut FrameContext<'_>, heading: &str) -> anyhow::Result<()> {
        self.screen.release(ctx)?;
        self.screen = menu(ctx, self.font, heading)?;
        Ok(())
    }

    fn play(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        self.clear_saved(ctx)?;
        self.screen.release(ctx)?;
        self.screen = start_level(ctx, self.font)?;
        Ok(())
    }

    fn clear_saved(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        if self.record.message == "Saved" {
            self.record.message = "";
            self.show_record(ctx)?;
        }
        Ok(())
    }

    fn show_record(&self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        ctx.renderer.update_text(
            self.record_text,
            TextMutation::new().text(self.record.text()),
        )
    }

    fn result(&mut self, ctx: &mut FrameContext<'_>, run: Run) -> anyhow::Result<()> {
        self.clear_saved(ctx)?;
        let heading = if run.won() {
            let new_best = faster(self.record.best, run.tenths());
            self.record.finish(ctx.storage, run);
            self.show_record(ctx)?;
            let words = if new_best { "New best!" } else { "Finished in" };
            format!("{words} {}", time_text(run.tenths()))
        } else {
            format!("Time up!  {}/{} coins", run.taken, COINS.len())
        };

        self.show_menu(ctx, &heading)
    }
}

impl Game for Course {
    fn config() -> GameConfig {
        GameConfig {
            title: "Collect the coins",
            internal_resolution: uvec2(640, 360),
            render_resolution: RenderResolution::Logical,
            input: InputConfig::default().with_keyboard(KEYS),
            storage_id: StorageId::new("org.example.collect-coins"),
            ..GameConfig::default()
        }
    }

    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        ctx.renderer.set_clear_color(Color::rgb(0.55, 0.78, 0.95));

        let font = ctx.assets.load_ttf(FONT);
        let ping = ctx.assets.load_audio(PING);
        let screen = menu(ctx, font, "Collect the coins")?;

        let record = Record::load(ctx.storage);
        let overlay = ctx.renderer.create_layer(LayerConfig { priority: 110 })?;
        let record_text = label(ctx, font, overlay, &record.text(), vec2(320.0, 68.0), 25)?;

        Ok(Self {
            font,
            ping,
            screen,
            record,
            record_text,
        })
    }

    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        if self.record.poll(ctx.storage) {
            self.show_record(ctx)?;
        }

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
                let run = level.run;
                if run.won() || run.lost() {
                    self.result(ctx, run)?;
                }
            }
        }
        Ok(())
    }
}

engine::run!(Course);
```
<!-- END COMPILED: course-07-game -->
