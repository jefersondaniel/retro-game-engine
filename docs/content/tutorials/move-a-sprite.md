+++
title = "Move a character"
weight = 1
template = "page.html"
+++

Hold Right and the character walks across the window. Let go and it
stops. Hold Left to bring it back.

![The character has moved from its starting position near the left edge to the middle of the blue window.](../../course/01-walk.png)

Start with [the complete file from Quick Start](@/quick-start/_index.md#the-complete-game).
You will change only `src/lib.rs`. Keep `src/main.rs` as it is.

## The Plan

The renderer remembers the sprite you made in `new`. To move it, you
need to remember two things yourself.

- Which sprite to move.
- Where it is now.

Every frame you will read the player's buttons, work out a new
position and send that position to the sprite.

## Choose The Keys

Immediately below `use engine::prelude::*;`, add these bindings.

<!-- BEGIN COMPILED: course-01-keys -->

```rust
const KEYS: &[KeyboardBinding] = &[
    KeyboardBinding::player(KeyboardKey::ArrowLeft, PlayerId::P1, PlayerButton::Left),
    KeyboardBinding::player(KeyboardKey::ArrowRight, PlayerId::P1, PlayerButton::Right),
];
```
<!-- END COMPILED: course-01-keys -->

A **binding** tells the engine which button a key drives. The first
line means that pressing the left arrow holds player 1's Left button.

`&[KeyboardBinding]` is a borrowed list of bindings. `const` gives
the list a name you can use in the settings.

Now find `config`. Just above `..GameConfig::default()` insert:

```rust
input: InputConfig::default().with_keyboard(KEYS),
```

Why go through player buttons? You will ask whether player 1 wants
to move left. The arrow key and a controller's direction button can
both give you that answer.

With the default one-player setup, the controller in slot 0 drives
player 1 on hosts that supply controller input.

## Put The Character On Screen

Replace the old `Course` struct with this one.

<!-- BEGIN COMPILED: course-01-state -->

```rust
pub struct Course {
    image: Image,
    character: ItemId,
    x: f32,
}
```
<!-- END COMPILED: course-01-state -->

`image` still refers to the picture file. `character` identifies the
particular sprite showing that picture. Two sprites can use the same
image and have different IDs.

`x` is the horizontal position. It is an `f32`, a number that can
hold a fraction. A short frame might move the character only a
fraction of a pixel. Keep that fraction for the next frame.

Inside `impl Game for Course`, replace the whole `new` function with
this version.

<!-- BEGIN COMPILED: course-01-new -->

```rust
    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        ctx.renderer.set_clear_color(Color::rgb(0.55, 0.78, 0.95));

        let image = ctx.assets.load_image("assets/characters/beige_idle.png");
        let world = ctx.renderer.create_layer(LayerConfig { priority: 0 })?;
        let x = 96.0;

        let character = ctx.renderer.create_sprite(
            SpriteSource::Image(image),
            SpriteInit::new(world)
                .position(vec2(x, 168.0))
                .origin(vec2(64.0, 0.0)),
        )?;

        Ok(Self {
            image,
            character,
            x,
        })
    }
```
<!-- END COMPILED: course-01-new -->

The sprite starts in exactly the same place. What changed?

`let x = 96.0` gives the starting position a name. `let character =`
keeps the ID returned by `create_sprite`. The last lines put those
values in the game so the next frame can find them.

When the field and the value have the same name, Rust lets you write
`x` in place of `x: x`.

## Walk Every Frame

Add the following below `KEYS`, outside the `impl`.

<!-- BEGIN COMPILED: course-01-movement -->

```rust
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
```
<!-- END COMPILED: course-01-movement -->

`direction` asks about the buttons **held down now**. It starts at
zero. Left subtracts one. Right adds one. `let mut` is what lets
those lines change the value.

| Buttons held | Direction |
| --- | ---: |
| Neither | 0 |
| Left | −1 |
| Right | 1 |
| Both | 0 |

The last line of a Rust function can be its answer. That is why
`direction` has no semicolon after it.

### How far should one frame move?

Suppose a frame takes one sixtieth of a second. At 300 pixels per
second, the character should move 5 pixels.

If the next frame takes one thirtieth of a second, it should move
10 pixels.

That is what `direction * SPEED * seconds` works out. A fixed
five-pixel step would make the character walk twice as fast on a
screen showing twice as many frames.

### Where are the edges?

The character's position is the middle of the picture's top edge.
The 128-pixel picture reaches 64 pixels to either side.

At `x = 64` its left edge is at zero. At `x = 576` its right edge
is at 640. `clamp` keeps the position between those two limits.

`move_x` takes the width as an argument. The same calculation will
work later in a wider level.

### Send the new position to the sprite

Replace the old `frame` function inside `impl Game for Course`.

<!-- BEGIN COMPILED: course-01-frame -->

```rust
    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        if !image_ready(ctx, self.image, "assets/characters/beige_idle.png")? || !ctx.focused {
            return Ok(());
        }

        self.x = move_x(self.x, direction(ctx), ctx.dt.as_secs_f32(), 640.0);
        ctx.renderer.update_sprite(
            self.character,
            SpriteMutation::new().position(vec2(self.x, 168.0)),
        )
    }
```
<!-- END COMPILED: course-01-frame -->

`self` is the game returned by `new`. `&mut self` lets this call
change the game and leave the new position for the next call.

The early return leaves the character alone while the image is
loading or the game has lost focus. `!` means “not” and `||` means
“or”.

`ctx.dt` is the time the engine gives this frame. `as_secs_f32()`
expresses it in seconds, including fractions of a second.

The last call sends a **mutation**, a change to an existing item.
Here it sets only the position. The sprite keeps its image, origin
and layer.

## Run It

From the folder containing `Cargo.toml`, run:

```sh
cargo run --features native
```

Hold Right, release it, then hold Left. Try both arrows together.
Hold one until the character reaches the edge. It should stop there.

In this lesson the character slides along in a standing pose.
[Animation](@/tutorials/animate-a-spritesheet.md) comes next.

For a browser build, use `cargo rge web --serve` and click the page
before trying the keys.

**If nothing moves**, check that you added `input` to `config`.
Check that you used `is_down()` for walking. A button's `pressed()`
reports the beginning of a press, so it would move the character
only once per press.

**If the picture jumps back**, look for `let x = 96.0` in `frame`.
The starting position belongs in `new`. Each frame must begin where
the last one finished.

## What You Learned

You have separate control over the picture, the sprite showing it
and the position in your game. Next time you can change the picture
without losing the position.

Try these changes.

1. Set `SPEED` to `150.0`. How long does crossing the window take now?
2. Try a controller if you have one. Check Left, Right and releasing
   both directions.
3. **A little harder.** Let the character wrap around to the other
   side instead of stopping at the edges. Change only `move_x`.

Restore the original movement before
[animating the walk](@/tutorials/animate-a-spritesheet.md).

For other controls, see [Input](@/concepts/input.md). For more about
time, see [The frame context](@/concepts/frame-context.md).

## The Complete Game

Replace all of `src/lib.rs` with this file if you want to catch up.
Keep `src/main.rs` unchanged.

<!-- BEGIN COMPILED: course-01-game -->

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

pub struct Course {
    image: Image,
    character: ItemId,
    x: f32,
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

        let image = ctx.assets.load_image("assets/characters/beige_idle.png");
        let world = ctx.renderer.create_layer(LayerConfig { priority: 0 })?;
        let x = 96.0;

        let character = ctx.renderer.create_sprite(
            SpriteSource::Image(image),
            SpriteInit::new(world)
                .position(vec2(x, 168.0))
                .origin(vec2(64.0, 0.0)),
        )?;

        Ok(Self {
            image,
            character,
            x,
        })
    }

    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        if !image_ready(ctx, self.image, "assets/characters/beige_idle.png")? || !ctx.focused {
            return Ok(());
        }

        self.x = move_x(self.x, direction(ctx), ctx.dt.as_secs_f32(), 640.0);
        ctx.renderer.update_sprite(
            self.character,
            SpriteMutation::new().position(vec2(self.x, 168.0)),
        )
    }
}

engine::run!(Course);
```
<!-- END COMPILED: course-01-game -->
