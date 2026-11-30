+++
title = "Move a character"
weight = 1
template = "page.html"
+++

In this tutorial you put a character on screen and walk it left and right
with the arrow keys. It is the first step of a small game that the next
tutorials grow: [Animate it](@/tutorials/animate-a-spritesheet.md) adds a walk
animation, [Score and sound](@/tutorials/add-text-and-sound.md) adds coins to
collect, and [Change screens](@/tutorials/release-a-scene.md) adds a title
screen.

You need the [Quick Start](@/quick-start/_index.md) done: this tutorial
continues its `my-game` folder and the asset pack unzipped there. Type the
code in as you read, or copy [the complete game](#the-complete-game) at the
end and [run it](#run-it).

## The Plan

A game shows a picture by creating a **sprite**: an item on screen that shows
an image at a position. You create the sprite once, when the game starts,
and keep its ID. Then, every frame, you read the keyboard, work out the new
position, and tell the sprite to move there. The sprite stays on screen
between frames; you only send it changes.

## Choose The Keys

The engine does not assume which keys move a player. You list them in the
game's configuration as **bindings**: "this key drives this button of
player 1". The game then asks about player 1's Left and Right buttons, and
never about keys, so the same code works with a gamepad, whose d-pad drives
player 1's directions automatically.

<!-- BEGIN COMPILED: moving-keys -->

```rust
/// Which keys drive which of player 1's buttons.
const KEYBOARD_BINDINGS: &[KeyboardBinding] = &[
    KeyboardBinding::player(KeyboardKey::ArrowLeft, PlayerId::P1, PlayerButton::Left),
    KeyboardBinding::player(KeyboardKey::ArrowRight, PlayerId::P1, PlayerButton::Right),
];
```
<!-- END COMPILED: moving-keys -->

The game hands this list to the engine in `config`, which the complete game
at the bottom of the page shows:
`input: InputConfig::default().with_keyboard(KEYBOARD_BINDINGS)`.

## Put The Character On Screen

`new` runs once, when the game starts. It loads the picture, creates a
layer for it, and creates the sprite:

<!-- BEGIN COMPILED: moving-create -->

```rust
    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        ctx.renderer.set_clear_color(Color::rgb(0.55, 0.78, 0.95)); // sky blue

        let image = ctx.assets.load_image("assets/characters/beige_idle.png");
        let world = ctx.renderer.create_layer(LayerConfig { priority: 0 })?;

        // Start in the middle of the ground.
        let position = vec2((SCREEN.x - CHARACTER_SIZE) / 2.0, GROUND_Y);
        let character = ctx.renderer.create_sprite(
            SpriteSource::Image(image),
            SpriteInit::new(world).position(position),
        )?;
        Ok(Self {
            character,
            position,
        })
    }
```
<!-- END COMPILED: moving-create -->

- **`load_image`** returns an `Image` handle at once, while the file loads
  in the background. The sprite can use the handle straight away; it shows
  the picture as soon as the file is ready. The path starts from your game's
  folder, where you run the game; the picture comes from the asset pack.
- **A layer** is a sheet that sprites are drawn on. Games stack several (the
  world, then the score on top); this game needs one. `priority: 0` puts it at
  the bottom.
- **`create_sprite`** puts the picture on screen and returns an `ItemId`.
  The game keeps that ID in its struct, because it is the only way to move
  the sprite later.
- **Positions** are in game pixels, from the top-left corner of the 640 x 360
  game screen, and give the top-left corner of the picture. The picture is
  128 x 128, so `(SCREEN.x - CHARACTER_SIZE) / 2.0` centers it, and
  `GROUND_Y` stands it 40 pixels above the bottom edge.

## Walk Every Frame

`frame` runs every frame, about 60 times per second:

<!-- BEGIN COMPILED: moving-update -->

```rust
    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        let p1 = ctx.input.players().p1();

        // -1 walks left, +1 walks right, 0 stands still (also when both are held).
        let mut direction = 0.0;
        if p1.left().is_down() {
            direction -= 1.0;
        }
        if p1.right().is_down() {
            direction += 1.0;
        }

        // Speed times elapsed time: the same speed at any frame rate.
        self.position.x += direction * WALK_SPEED * ctx.dt.as_secs_f32();
        // Keep the whole picture on screen.
        self.position.x = self.position.x.clamp(0.0, SCREEN.x - CHARACTER_SIZE);

        ctx.renderer.update_sprite(
            self.character,
            SpriteMutation::new().position(self.position),
        )
    }
```
<!-- END COMPILED: moving-update -->

- **`ctx.input.players().p1()`** is player 1's buttons this frame.
  `is_down()` is true while a button is held; that suits walking, which lasts
  as long as the key is held.
- **`direction`** is -1, 0, or +1. Holding both arrows cancels out, so the
  character stands still.
- **`ctx.dt`** is how long the last frame took. Moving `WALK_SPEED * dt`
  pixels per frame adds up to 200 pixels per second, on a 60 Hz screen and on
  a 144 Hz screen alike. Without it, the character would walk faster on
  faster computers.
- **`clamp`** keeps the whole picture inside the screen.
- **`update_sprite`** sends the sprite one change: its new position.
  `SpriteMutation` only changes the fields you set; everything else about the
  sprite stays as it was.

## Run It

Put the game together in your `my-game` folder from the
[Quick Start](@/quick-start/_index.md). Replace `src/lib.rs` with
[the complete game](#the-complete-game) at the end of this page, and add the
line that names it as your game at the end of the file:

```rust
engine::run!(MovingSpriteGame);
```

Change `src/main.rs` to name the same type:

```rust
engine::run!(my_game::MovingSpriteGame);
```

Then run it from your game's folder, on the desktop or in the browser:

```bash
cargo run --features native
cargo rge web --serve
```

A sky-blue window opens with the character standing on the ground. Hold the
arrow keys to walk.

Things to try:

- Change `WALK_SPEED` to walk faster or slower.
- Add `ArrowUp` and `ArrowDown` bindings for `PlayerButton::Up` and `Down`,
  and move `position.y` too, to walk anywhere on screen.
- Plug in a gamepad: the d-pad and left stick already walk the character.

If the character does not appear, the terminal shows which file could not be
loaded. Paths are case-sensitive.

## What You Learned

- A sprite is created once and moved by sending it changes each frame.
- Keys are bound to player buttons in `config`; the game reads the buttons.
- Multiplying speeds by `ctx.dt` makes movement independent of the frame
  rate.

Next, [Animate it](@/tutorials/animate-a-spritesheet.md) makes the character
move its legs. For more about each part, see
[Sprites and sprite sheets](@/concepts/atlases-sprites.md),
[Input](@/concepts/input.md), and [The frame context](@/concepts/frame-context.md).

## The Complete Game

<!-- BEGIN COMPILED: moving-game -->

```rust
use engine::prelude::*;

/// The game's screen size, in game pixels.
const SCREEN: Vec2 = Vec2::new(640.0, 360.0);
/// The character picture is 128 x 128 pixels.
const CHARACTER_SIZE: f32 = 128.0;
/// Where the character's feet touch the ground: its top edge sits here.
const GROUND_Y: f32 = SCREEN.y - CHARACTER_SIZE - 40.0;
/// Walking speed, in game pixels per second.
const WALK_SPEED: f32 = 200.0;

/// Which keys drive which of player 1's buttons.
const KEYBOARD_BINDINGS: &[KeyboardBinding] = &[
    KeyboardBinding::player(KeyboardKey::ArrowLeft, PlayerId::P1, PlayerButton::Left),
    KeyboardBinding::player(KeyboardKey::ArrowRight, PlayerId::P1, PlayerButton::Right),
];

/// Everything the game remembers between frames.
pub struct MovingSpriteGame {
    /// The character on screen.
    character: ItemId,
    /// Where it is: the top-left corner of its picture, in game pixels.
    position: Vec2,
}

impl Game for MovingSpriteGame {
    fn config() -> GameConfig {
        GameConfig {
            title: "Move a character",
            internal_resolution: uvec2(640, 360),
            input: InputConfig::default().with_keyboard(KEYBOARD_BINDINGS),
            ..GameConfig::default()
        }
    }

    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        ctx.renderer.set_clear_color(Color::rgb(0.55, 0.78, 0.95)); // sky blue

        let image = ctx.assets.load_image("assets/characters/beige_idle.png");
        let world = ctx.renderer.create_layer(LayerConfig { priority: 0 })?;

        // Start in the middle of the ground.
        let position = vec2((SCREEN.x - CHARACTER_SIZE) / 2.0, GROUND_Y);
        let character = ctx.renderer.create_sprite(
            SpriteSource::Image(image),
            SpriteInit::new(world).position(position),
        )?;
        Ok(Self {
            character,
            position,
        })
    }

    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        let p1 = ctx.input.players().p1();

        // -1 walks left, +1 walks right, 0 stands still (also when both are held).
        let mut direction = 0.0;
        if p1.left().is_down() {
            direction -= 1.0;
        }
        if p1.right().is_down() {
            direction += 1.0;
        }

        // Speed times elapsed time: the same speed at any frame rate.
        self.position.x += direction * WALK_SPEED * ctx.dt.as_secs_f32();
        // Keep the whole picture on screen.
        self.position.x = self.position.x.clamp(0.0, SCREEN.x - CHARACTER_SIZE);

        ctx.renderer.update_sprite(
            self.character,
            SpriteMutation::new().position(self.position),
        )
    }
}
```
<!-- END COMPILED: moving-game -->
