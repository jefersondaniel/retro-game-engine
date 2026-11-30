+++
title = "Animate it"
weight = 2
template = "page.html"
+++

The character from [Move a character](@/tutorials/move-a-sprite.md) slides
along the ground with its legs still. In this tutorial it plays a walk
animation while it moves, stands still when you let go, and turns to face the
way it walks.

## The Plan

An animation is a few pictures shown one after the other. Game art usually
keeps them in one image called a **sprite sheet**: every pose of a character,
side by side. Showing one pose means showing one rectangle of that image.

So the game:

1. loads the sprite sheet once and cuts it into the rectangles it needs: one
   standing pose and two walking poses;
2. every frame, picks which rectangle the sprite shows: the standing pose
   when still, the walking poses in turn when moving;
3. mirrors the sprite when walking left.

The engine does not run animations for you; your game decides which picture
to show and when. That keeps animation rules, such as "only animate while
walking", in plain Rust you control.

## Cut The Sprite sheet Into Pictures

<!-- BEGIN COMPILED: animation-create -->

```rust
    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        ctx.renderer.set_clear_color(Color::rgb(0.55, 0.78, 0.95));

        // One image holds every character picture; a sprite sheet lets us cut it up.
        let sheet = ctx
            .assets
            .load_image("assets/characters/spritesheet-characters-default.png");
        let sprite_sheet = ctx.renderer.create_sprite_sheet(sheet)?;
        // Each picture is a 128 x 128 rectangle of the sheet. The positions
        // come from the XML file that ships next to it.
        let mut picture = |x, y| -> anyhow::Result<SpriteRegion> {
            ctx.renderer
                .sprite_region(&sprite_sheet, SpriteRegionRect::new(x, y, 128, 128)?)
        };
        let idle = picture(645, 0)?; // character_beige_idle
        let walk = [picture(0, 129)?, picture(129, 129)?]; // character_beige_walk_a, _b

        let world = ctx.renderer.create_layer(LayerConfig { priority: 0 })?;
        // The position is now the middle of the character's top edge (see the
        // origin below), so the middle of the screen is simply SCREEN.x / 2.
        let position = vec2(SCREEN.x / 2.0, GROUND_Y);
        let character = ctx.renderer.create_sprite(
            SpriteSource::SpriteRegion(idle),
            SpriteInit::new(world)
                .position(position)
                // Flipping mirrors a sprite around its origin, which starts at
                // the top-left corner. Moving the origin to the middle of the
                // top edge makes the character flip in place.
                .origin(vec2(CHARACTER_SIZE / 2.0, 0.0)),
        )?;
        Ok(Self {
            character,
            position,
            idle,
            walk,
            walk_frame: 0,
            frame_timer: 0.0,
        })
    }
```
<!-- END COMPILED: animation-create -->

- **The sprite sheet** is one PNG holding every pose of five characters. Open
  `assets/characters/spritesheet-characters-default.png` in your game's folder
  to see it.
- **`create_sprite_sheet`** marks that image as a sheet to cut up. A sheet can be
  made while the image is still loading.
- **`sprite_region`** names one rectangle of it: x, y, width, and height in
  the image's pixels. The numbers come from the `.xml` file next to the PNG,
  which the art's author ships with it:
  `<SubTexture name="character_beige_walk_a" x="0" y="129" width="128" height="128"/>`.
  Art tools such as TexturePacker and Aseprite write similar files. A game
  with many animations reads that file instead of typing numbers;
  [Your own file formats](@/advanced/custom-asset-pipelines.md) shows how.
- **The sprite starts on the standing pose**:
  `SpriteSource::SpriteRegion(idle)` instead of a whole image.
- **The origin moves to the middle.** A sprite's origin is the point of the
  picture that sits at its position, and the point it flips and rotates
  around. It starts at the top-left corner, so a flipped sprite would mirror
  around its left edge and jump a whole width to the left. Setting the origin
  to the middle of the top edge, `vec2(CHARACTER_SIZE / 2.0, 0.0)`, makes it
  flip in place. The position now means "the middle of the character's top
  edge", which is why the start position is simply `SCREEN.x / 2.0` and the
  clamp keeps half a character away from each edge.

## Pick The Picture Each Frame

The walking code is the same as in the first tutorial. What is new is
choosing the picture:

<!-- BEGIN COMPILED: animation-update -->

```rust
    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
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

        // Pick the picture: standing still shows the idle picture; walking
        // switches between the two walk pictures every FRAME_TIME seconds.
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
        // The art faces right; mirror it while walking left. When standing
        // still, keep facing the way the character last walked.
        if direction != 0.0 {
            change = change.flip_h(direction < 0.0);
        }
        ctx.renderer.update_sprite(self.character, change)
    }
```
<!-- END COMPILED: animation-update -->

- **`frame_timer`** adds up the time since the walk picture last changed.
  Every `FRAME_TIME` (0.15 seconds) it switches to the other walk picture.
  Counting real time with `ctx.dt`, rather than counting frames, keeps the
  animation speed the same on any screen.
- **Standing still** shows the idle picture and resets the timer, so the next
  walk starts from its first picture.
- **One `update_sprite` call** changes the position, the picture
  (`.source`), and the facing (`.flip_h`) together.
- **`flip_h(true)`** mirrors the picture left to right. The art faces right,
  so the sprite is mirrored while walking left. When the character stops,
  the code sends no flip change, so it keeps facing the way it last walked.

## Run It

Put the game together in your `my-game` folder from the
[Quick Start](@/quick-start/_index.md). Replace `src/lib.rs` with
[the complete game](#the-complete-game) at the end of this page, and add the
line that names it as your game at the end of the file:

```rust
engine::run!(SpriteAnimationGame);
```

Change `src/main.rs` to name the same type:

```rust
engine::run!(my_game::SpriteAnimationGame);
```

Then run it from your game's folder, on the desktop or in the browser:

```bash
cargo run --features native
cargo rge web --serve
```

The character stands still, then walks with moving legs while you hold an
arrow key, facing the way it goes.

Things to try:

- Change `FRAME_TIME` to `0.08` for a hurried walk.
- Show `character_beige_jump` (x 774, y 0 in the XML) while the Up arrow is
  held.
- Use another character: the XML lists green, pink, purple, and yellow
  versions of every pose.

## What You Learned

- A sprite sheet is one image; a sprite region is one picture in it.
- Animating means switching the sprite's picture over time, with your own
  timer.
- `flip_h` makes one set of pictures serve both directions; a centered
  origin makes the sprite flip in place.
- All the pictures of a sheet share one texture on the graphics chip, so
  sprites showing them can be drawn together. That is why game art comes in
  sheets ([Sprite sheets and atlases](@/concepts/sprite-sheets-atlases.md)).

Next, [Score and sound](@/tutorials/add-text-and-sound.md) adds coins to
collect. For more, see
[Sprites and sprite sheets](@/concepts/atlases-sprites.md).

## The Complete Game

<!-- BEGIN COMPILED: animation-game -->

```rust
use engine::prelude::*;

const SCREEN: Vec2 = Vec2::new(640.0, 360.0);
const CHARACTER_SIZE: f32 = 128.0;
const GROUND_Y: f32 = SCREEN.y - CHARACTER_SIZE - 40.0;
const WALK_SPEED: f32 = 200.0;
/// How long each walk frame stays on screen, in seconds.
const FRAME_TIME: f32 = 0.15;

const KEYBOARD_BINDINGS: &[KeyboardBinding] = &[
    KeyboardBinding::player(KeyboardKey::ArrowLeft, PlayerId::P1, PlayerButton::Left),
    KeyboardBinding::player(KeyboardKey::ArrowRight, PlayerId::P1, PlayerButton::Right),
];

pub struct SpriteAnimationGame {
    character: ItemId,
    position: Vec2,
    /// The standing picture, shown when the character is not walking.
    idle: SpriteRegion,
    /// The two walking pictures, shown one after the other.
    walk: [SpriteRegion; 2],
    /// Which walk picture is showing, and for how long it has been.
    walk_frame: usize,
    frame_timer: f32,
}

impl Game for SpriteAnimationGame {
    fn config() -> GameConfig {
        GameConfig {
            title: "Animate it",
            internal_resolution: uvec2(640, 360),
            input: InputConfig::default().with_keyboard(KEYBOARD_BINDINGS),
            ..GameConfig::default()
        }
    }

    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        ctx.renderer.set_clear_color(Color::rgb(0.55, 0.78, 0.95));

        // One image holds every character picture; a sprite sheet lets us cut it up.
        let sheet = ctx
            .assets
            .load_image("assets/characters/spritesheet-characters-default.png");
        let sprite_sheet = ctx.renderer.create_sprite_sheet(sheet)?;
        // Each picture is a 128 x 128 rectangle of the sheet. The positions
        // come from the XML file that ships next to it.
        let mut picture = |x, y| -> anyhow::Result<SpriteRegion> {
            ctx.renderer
                .sprite_region(&sprite_sheet, SpriteRegionRect::new(x, y, 128, 128)?)
        };
        let idle = picture(645, 0)?; // character_beige_idle
        let walk = [picture(0, 129)?, picture(129, 129)?]; // character_beige_walk_a, _b

        let world = ctx.renderer.create_layer(LayerConfig { priority: 0 })?;
        // The position is now the middle of the character's top edge (see the
        // origin below), so the middle of the screen is simply SCREEN.x / 2.
        let position = vec2(SCREEN.x / 2.0, GROUND_Y);
        let character = ctx.renderer.create_sprite(
            SpriteSource::SpriteRegion(idle),
            SpriteInit::new(world)
                .position(position)
                // Flipping mirrors a sprite around its origin, which starts at
                // the top-left corner. Moving the origin to the middle of the
                // top edge makes the character flip in place.
                .origin(vec2(CHARACTER_SIZE / 2.0, 0.0)),
        )?;
        Ok(Self {
            character,
            position,
            idle,
            walk,
            walk_frame: 0,
            frame_timer: 0.0,
        })
    }

    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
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

        // Pick the picture: standing still shows the idle picture; walking
        // switches between the two walk pictures every FRAME_TIME seconds.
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
        // The art faces right; mirror it while walking left. When standing
        // still, keep facing the way the character last walked.
        if direction != 0.0 {
            change = change.flip_h(direction < 0.0);
        }
        ctx.renderer.update_sprite(self.character, change)
    }
}
```
<!-- END COMPILED: animation-game -->
