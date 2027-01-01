+++
title = "Animate the walk"
weight = 2
template = "page.html"
+++

The character can already cross the window. Now its legs will move,
it will turn when you change direction and it will stand still when
it reaches a wall.

![The character faces left with its legs apart in a walking pose.](../../course/02-left.png)

Start with [the complete file from lesson 01](@/tutorials/move-a-sprite.md#the-complete-game).
Keep the bindings, `direction`, `move_x`, `image_ready` and `config`.
All the changes are in `src/lib.rs`. From here through lesson 05,
some edits depend on later ones. Finish the changes up to the next
“Run It” or “Stop here and play” heading before trying to compile.

## The Plan

An animation is a few pictures shown one after another.

Here are the three pictures you need. Look at the feet.

![Three pictures of the character side by side. Standing still, both feet are under the body. In the first walking pose the feet are apart. In the second they are close together and the body is slightly higher.](../../course/02-poses.png)

All three are in one image, a **sprite sheet**. You will choose
which rectangle of the sheet the sprite shows. The game decides when
to change rectangles.

## Cut The Sprite sheet Into Pictures

Open `assets/characters/spritesheet-characters-default.png` from the
asset pack. The poses sit side by side.

![Top rows of the sprite sheet. The standing picture begins at 645,0. The two walking pictures begin at 0,129 and 129,129. Each is 128 pixels square.](../../course/02-sheet.svg)

How do you find those numbers? Open the `.xml` file next to the PNG.
One entry reads:

```xml
<SubTexture name="character_beige_walk_a" x="0" y="129" width="128" height="128"/>
```

The first two numbers give the top-left corner, in the sheet's own
pixels. The next two give the size.

The first walking picture is 128 pixels wide. The next starts at 129
because there is a one-pixel gap. Cutting at 128 would include part
of that gap.

### Keep the pictures together

Above `pub struct Course`, add these lines.

<!-- BEGIN COMPILED: course-02-state -->

```rust
const SHEET: &str = "assets/characters/spritesheet-characters-default.png";

struct Walker {
    image: Image,
    item: ItemId,
    idle: SpriteRegion,
    steps: [SpriteRegion; 2],
    phase: f32,
}
```
<!-- END COMPILED: course-02-state -->

`Walker` keeps everything needed to show one walking character.

`SpriteRegion` is a handle for a rectangle on the sheet. `steps`
is an array. Rust's `[SpriteRegion; 2]` means exactly two regions.
You reach them as `steps[0]` and `steps[1]`.

`phase` will tell us how far through a step we are.

### Make the sprite

Under `struct Walker`, add an empty implementation.

```rust
impl Walker {
}
```

Put the next three functions inside those braces, in order.
First add `new`.

<!-- BEGIN COMPILED: course-02-new -->

```rust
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
```
<!-- END COMPILED: course-02-new -->

`Walker::new` is a function you wrote yourself. It takes the layer
where the character should appear and returns a ready-to-use set
of handles. The image itself can still be loading.

The small function beginning `|x, y|` is a **closure**. It can use
the nearby `sheet` and `ctx`. We call it three times, giving it only
the coordinates that differ. Each call asks the renderer for a
128 by 128 region.

`cut` needs `mut` because it uses the renderer through a mutable
borrow. The `?` after each call passes on an error.

The sprite begins with `SpriteSource::SpriteRegion(idle)`. It
shows one rectangle of the sheet. `.z(1)` will put it above a coin
on the same layer when we add coins.

### Wait for the pictures you need

After `Walker::new`, add `ready`.

<!-- BEGIN COMPILED: course-02-ready -->

```rust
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
```
<!-- END COMPILED: course-02-ready -->

Why check each rectangle after checking the image?

The file can be a perfectly good picture while a rectangle points
past its edge. The renderer can discover that once it knows the
image's size.

The loop checks the standing picture and both steps. A loading
picture gives `false`. A bad rectangle gives an error with the
sheet's name.

## Pick The Picture Each Frame

Now add `draw`, the last function inside `impl Walker`.

<!-- BEGIN COMPILED: course-02-draw -->

```rust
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
```
<!-- END COMPILED: course-02-draw -->

### Walk only when the position changes

Imagine holding Right against the right edge of the window. The
button is down. The character cannot go any farther.

That is why `draw` compares the old and new positions. If they
are equal, it chooses `idle` and starts the animation clock over.

When the character moves, one full cycle lasts 0.30 seconds.

| Time within the cycle | Picture |
| --- | --- |
| From 0 up to 0.15 seconds | `steps[0]` |
| From 0.15 up to 0.30 seconds | `steps[1]` |

`% 0.30` keeps the part left over after a complete cycle. If the
clock reaches 0.32 seconds, the next cycle has already used 0.02
seconds. Keeping that little bit avoids slowing the walk.

### Turn without jumping sideways

![With the origin at the middle of the top edge, flipping leaves the picture in place. With the origin at the left edge, the picture moves a whole width to the left.](../../course/02-pivot.svg)

The origin you chose in Quick Start does a second job. The sprite
flips around it.

At `(64, 0)` the origin is halfway across the 128-pixel picture.
Both halves trade places when you turn. At `(0, 0)` the whole
picture would swing across its left edge.

The art faces right. `flip_h(true)` mirrors it for a walk to the
left. When you stop, the code leaves `flip_h` out of the change.
The sprite keeps facing the way you last walked.

### Put the walker in your game

Replace the `Course` struct with:

<!-- BEGIN COMPILED: course-02-course -->

```rust
pub struct Course {
    walker: Walker,
    x: f32,
}
```
<!-- END COMPILED: course-02-course -->

`Walker` now keeps the image and sprite ID. The game still decides
where the character is.

Inside `impl Game for Course`, replace `new` with:

<!-- BEGIN COMPILED: course-02-game-new -->

```rust
    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        ctx.renderer.set_clear_color(Color::rgb(0.55, 0.78, 0.95));
        let world = ctx.renderer.create_layer(LayerConfig { priority: 0 })?;
        Ok(Self {
            walker: Walker::new(ctx, world)?,
            x: 96.0,
        })
    }
```
<!-- END COMPILED: course-02-game-new -->

Finally replace `frame` with:

<!-- BEGIN COMPILED: course-02-frame -->

```rust
    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        if !self.walker.ready(ctx)? || !ctx.focused {
            return Ok(());
        }

        let seconds = ctx.dt.as_secs_f32();
        let old_x = self.x;
        self.x = move_x(self.x, direction(ctx), seconds, 640.0);
        self.walker.draw(ctx, old_x, self.x, seconds)
    }
```
<!-- END COMPILED: course-02-frame -->

Keep `old_x` before moving. After moving, give both positions to
`draw`. That one call chooses the pose, facing and position.

## Run It

```sh
cargo run --features native
```

Walk right, turn left and release the key. The feet should come
together and the character should keep facing left. Walk into an
edge and keep holding the arrow. The feet should stop there too.

**If you see the whole sheet**, check the source passed to
`create_sprite`. It should use `SpriteRegion(idle)`.

**If a turn moves the character sideways**, check the origin.
Both the standing and walking pictures use the same `(64, 0)`.

**If the legs keep moving at a wall**, check that you saved `old_x`
before calling `move_x` and compared the two positions in `draw`.

## What You Learned

You can change a sprite's picture without replacing the sprite.
You can also give movement and animation different speeds.

Try these changes one at a time.

1. Make a cycle last 0.20 seconds. Change the halfway point to
   0.10 as well. Does the character cross the window any sooner?
2. Remove the condition around `flip_h`. Walk left and stop.
   Which way does the character face now?
3. **A little harder.** Find another character in the XML file.
   Replace the coordinates of all three poses. Keep the timing
   and movement code.

Restore the original pictures and timing, then
[add something to collect](@/tutorials/add-text-and-sound.md).

For larger sheets, see [Sprites and sprite sheets](@/concepts/atlases-sprites.md)
and [Writing a loader](@/advanced/custom-asset-pipelines.md).

## The Complete Game

This is the complete `src/lib.rs`. Keep `src/main.rs` unchanged.

<!-- BEGIN COMPILED: course-02-game -->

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

pub struct Course {
    walker: Walker,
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
        let world = ctx.renderer.create_layer(LayerConfig { priority: 0 })?;
        Ok(Self {
            walker: Walker::new(ctx, world)?,
            x: 96.0,
        })
    }

    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        if !self.walker.ready(ctx)? || !ctx.focused {
            return Ok(());
        }

        let seconds = ctx.dt.as_secs_f32();
        let old_x = self.x;
        self.x = move_x(self.x, direction(ctx), seconds, 640.0);
        self.walker.draw(ctx, old_x, self.x, seconds)
    }
}

engine::run!(Course);
```
<!-- END COMPILED: course-02-game -->
