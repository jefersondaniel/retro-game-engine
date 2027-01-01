+++
title = "Score and sound"
weight = 3
template = "page.html"
+++

Now the walking character from [Animate it](@/tutorials/animate-a-spritesheet.md)
gets something to do. A coin waits on the ground; walking into it adds a
point to a score in the corner, plays a coin sound, and moves the coin
somewhere else.

## The Plan

Three new pieces:

1. **A coin sprite**, created once and moved to a new spot after each pickup.
2. **A collision check:** each frame, test whether the character and the coin
   overlap.
3. **Feedback:** a text item that shows the score, updated on each pickup,
   and a sound played on each pickup.

To keep `frame` short, the walking and animation code from the last tutorial
moves into its own function, `walk`, unchanged.

## Create The Coin, The Score, And The Sound

These lines are added to `new`:

<!-- BEGIN COMPILED: feedback-create -->

```rust
        // A coin to collect, on the same layer as the character.
        let coin_image = ctx.assets.load_image("assets/tiles/coin_gold.png");
        let coin = ctx.renderer.create_sprite(
            SpriteSource::Image(coin_image),
            SpriteInit::new(world).position(vec2(COIN_SPOTS[0], COIN_Y)),
        )?;

        // The score, on its own layer drawn above the world (higher priority).
        let font = ctx.assets.load_ttf("assets/fonts/kenney_pixel.ttf");
        let hud = ctx.renderer.create_layer(LayerConfig { priority: 100 })?;
        let score_text = ctx.renderer.create_text(
            TextInit::new(font, hud)
                .text("Coins: 0")
                .font_size_px(32)
                .position(vec2(16.0, 12.0))
                .color(Color::rgb(0.15, 0.15, 0.2)),
        )?;

        // Start loading now to give the sound time to arrive before
        // the first pickup.
        let coin_sound = ctx.assets.load_audio("assets/sounds/coin.wav");
```
<!-- END COMPILED: feedback-create -->

- **The coin** is an ordinary sprite on the world layer. The character gets
  `.z(1)` (see the complete game), which draws it in front of the coin:
  within a layer, a higher `z` is drawn later, on top.
- **The score is a text item.** Like a sprite, you create it once and change
  its text later. It sits on a second layer, `hud`, whose higher priority
  (100) draws it above the world layer whatever happens there. A separate
  layer is also cheaper: the engine reuses a layer where nothing changed,
  so the score costs almost nothing on the frames it stays the same
  ([What a layer costs](@/concepts/layers-transforms.md#what-a-layer-costs)).
- **`load_ttf`** loads a font file. The text can be created before the font
  has loaded; it appears when the font is ready.
- **`load_audio`** starts loading the coin sound and returns a `Sound`.
  Starting in `new` gives it time to load before the first pickup.

## Detect A Pickup

Collision in a simple 2D game usually means "do these two rectangles
overlap?". Two rectangles overlap unless one is entirely to the left, right,
above, or below the other:

<!-- BEGIN COMPILED: feedback-overlap -->

```rust
/// Whether two rectangles, each given by its top-left corner and size,
/// overlap. This is all the collision a simple game needs.
fn overlaps(a: Vec2, a_size: Vec2, b: Vec2, b_size: Vec2) -> bool {
    a.x < b.x + b_size.x && b.x < a.x + a_size.x && a.y < b.y + b_size.y && b.y < a.y + a_size.y
}
```
<!-- END COMPILED: feedback-overlap -->

The engine does not do collision for you, because each game wants different
rules; for physics, a crate such as [rapier2d](https://rapier.rs) works
alongside it.

## React To The Pickup

<!-- BEGIN COMPILED: feedback-update -->

```rust
    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        self.walk(ctx)?;

        // The character's picture has empty space around it; test only the
        // middle half of its width, where the body is. `position` is the
        // middle of the picture's top edge.
        let body = self.position - vec2(32.0, 0.0);
        let body_size = vec2(64.0, CHARACTER_SIZE);
        let coin = vec2(COIN_SPOTS[self.coin_spot], COIN_Y);
        if overlaps(body, body_size, coin, Vec2::splat(COIN_SIZE)) {
            self.score += 1;
            ctx.renderer.update_text(
                self.score_text,
                TextMutation::new().text(format!("Coins: {}", self.score)),
            )?;
            ctx.audio.play(self.coin_sound, PlayParams::default())?;

            // Move the same coin to the next spot instead of making a new one.
            self.coin_spot = (self.coin_spot + 1) % COIN_SPOTS.len();
            let next = vec2(COIN_SPOTS[self.coin_spot], COIN_Y);
            ctx.renderer
                .update_sprite(self.coin, SpriteMutation::new().position(next))?;
        }
        Ok(())
    }
```
<!-- END COMPILED: feedback-update -->

- **The character's box is narrower than its picture.** The 128 x 128
  picture has empty space on both sides; testing the whole picture would
  collect coins the character does not visibly touch.
- **`update_text`** replaces the text of the existing item. Only that item
  changes; nothing is recreated.
- **`ctx.audio.play`** asks to play the sound once. Each pickup makes a
  separate request, so quick pickups can overlap.
  `PlayParams::default()` plays it at full volume, centered; `.volume(0.5)`
  or `.pan(-1.0)` would change that.
- **The same coin moves** to the next spot in `COIN_SPOTS`, instead of
  destroying it and creating another.

## Run It

Put the game together in your `my-game` folder from the
[Quick Start](@/quick-start/_index.md). Replace `src/lib.rs` with
[the complete game](#the-complete-game) at the end of this page, and add the
line that names it as your game at the end of the file:

```rust
engine::run!(FeedbackGame);
```

Change `src/main.rs` to name the same type:

```rust
engine::run!(my_game::FeedbackGame);
```

Then run it from your game's folder, on the desktop or in the browser:

```bash
cargo run --features native
cargo rge web --serve
```

Walk into the coin: the score goes up, a coin sound plays, and the coin
jumps to a new spot.

In a browser, click, tap or press a key on the page to enable sound.
A coin sound requested before audio is unlocked is dropped. Collect
another coin to hear it. Looping music and game-fed PCM streams wait
for the unlock.

Things to try:

- Play the sound a little higher for every coin:
  `PlayParams::default().pitch(1.0 + self.score as f32 * 0.05)`.
- Add a second coin, with its own sprite and spot.
- Make the score text bigger with `.font_size_px(48)`.

## What You Learned

- Text items are created once and updated with `update_text`.
- Sounds are loaded once and played with `ctx.audio.play` each time.
- Simple collision is a rectangle overlap test in your own code.
- Layer priority decides which layer draws on top; `z` decides within a
  layer.

Next, [Change screens](@/tutorials/release-a-scene.md) adds a title screen. For
more, see [Text and fonts](@/concepts/text-fonts.md) and
[Audio](@/concepts/audio.md).

## The Complete Game

<!-- BEGIN COMPILED: feedback-game -->

```rust
use engine::prelude::*;

const SCREEN: Vec2 = Vec2::new(640.0, 360.0);
const CHARACTER_SIZE: f32 = 128.0;
const GROUND_Y: f32 = SCREEN.y - CHARACTER_SIZE - 40.0;
const WALK_SPEED: f32 = 200.0;
const FRAME_TIME: f32 = 0.15;
/// The coin picture is 64 x 64 pixels.
const COIN_SIZE: f32 = 64.0;
/// Coins sit at the character's waist height.
const COIN_Y: f32 = GROUND_Y + 50.0;
/// Where coins appear, one after the other. A game with more variety would
/// pick spots with a random-number crate such as `rand`.
const COIN_SPOTS: [f32; 6] = [80.0, 460.0, 220.0, 540.0, 20.0, 360.0];

const KEYBOARD_BINDINGS: &[KeyboardBinding] = &[
    KeyboardBinding::player(KeyboardKey::ArrowLeft, PlayerId::P1, PlayerButton::Left),
    KeyboardBinding::player(KeyboardKey::ArrowRight, PlayerId::P1, PlayerButton::Right),
];

pub struct FeedbackGame {
    // The walking character, as in tutorial 2.
    character: ItemId,
    position: Vec2,
    idle: SpriteRegion,
    walk: [SpriteRegion; 2],
    walk_frame: usize,
    frame_timer: f32,
    // New in this tutorial.
    coin: ItemId,
    coin_spot: usize,
    score: u32,
    score_text: ItemId,
    coin_sound: Sound,
}

/// Whether two rectangles, each given by its top-left corner and size,
/// overlap. This is all the collision a simple game needs.
fn overlaps(a: Vec2, a_size: Vec2, b: Vec2, b_size: Vec2) -> bool {
    a.x < b.x + b_size.x && b.x < a.x + a_size.x && a.y < b.y + b_size.y && b.y < a.y + a_size.y
}

impl Game for FeedbackGame {
    fn config() -> GameConfig {
        GameConfig {
            title: "Score and sound",
            internal_resolution: uvec2(640, 360),
            input: InputConfig::default().with_keyboard(KEYBOARD_BINDINGS),
            ..GameConfig::default()
        }
    }

    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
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

        let world = ctx.renderer.create_layer(LayerConfig { priority: 0 })?;
        let position = vec2(SCREEN.x / 2.0, GROUND_Y);
        let character = ctx.renderer.create_sprite(
            SpriteSource::SpriteRegion(idle),
            SpriteInit::new(world)
                .position(position)
                .origin(vec2(CHARACTER_SIZE / 2.0, 0.0)) // flip in place
                .z(1), // in front of coins
        )?;

        // A coin to collect, on the same layer as the character.
        let coin_image = ctx.assets.load_image("assets/tiles/coin_gold.png");
        let coin = ctx.renderer.create_sprite(
            SpriteSource::Image(coin_image),
            SpriteInit::new(world).position(vec2(COIN_SPOTS[0], COIN_Y)),
        )?;

        // The score, on its own layer drawn above the world (higher priority).
        let font = ctx.assets.load_ttf("assets/fonts/kenney_pixel.ttf");
        let hud = ctx.renderer.create_layer(LayerConfig { priority: 100 })?;
        let score_text = ctx.renderer.create_text(
            TextInit::new(font, hud)
                .text("Coins: 0")
                .font_size_px(32)
                .position(vec2(16.0, 12.0))
                .color(Color::rgb(0.15, 0.15, 0.2)),
        )?;

        // Start loading now to give the sound time to arrive before
        // the first pickup.
        let coin_sound = ctx.assets.load_audio("assets/sounds/coin.wav");

        Ok(Self {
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
            coin_sound,
        })
    }

    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        self.walk(ctx)?;

        // The character's picture has empty space around it; test only the
        // middle half of its width, where the body is. `position` is the
        // middle of the picture's top edge.
        let body = self.position - vec2(32.0, 0.0);
        let body_size = vec2(64.0, CHARACTER_SIZE);
        let coin = vec2(COIN_SPOTS[self.coin_spot], COIN_Y);
        if overlaps(body, body_size, coin, Vec2::splat(COIN_SIZE)) {
            self.score += 1;
            ctx.renderer.update_text(
                self.score_text,
                TextMutation::new().text(format!("Coins: {}", self.score)),
            )?;
            ctx.audio.play(self.coin_sound, PlayParams::default())?;

            // Move the same coin to the next spot instead of making a new one.
            self.coin_spot = (self.coin_spot + 1) % COIN_SPOTS.len();
            let next = vec2(COIN_SPOTS[self.coin_spot], COIN_Y);
            ctx.renderer
                .update_sprite(self.coin, SpriteMutation::new().position(next))?;
        }
        Ok(())
    }
}

impl FeedbackGame {
    /// Tutorial 2's walking and animation, moved into its own function.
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
```
<!-- END COMPILED: feedback-game -->
