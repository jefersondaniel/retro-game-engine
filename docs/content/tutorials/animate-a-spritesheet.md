+++
title = "Animate a spritesheet"
weight = 2
template = "page.html"
+++

An atlas gives named regions of one image to retained sprites. Animation is game state: a frame index and elapsed time choose which region a sprite displays. The engine does not require an animation component or a scene graph.

This walkthrough builds on [moving a sprite](/tutorials/move-a-sprite/). It uses three 128 × 128 frames from the committed character sheet. The final game displays a character cycling through those regions.

## Describe the regions

Load the image, create its atlas handle, and select rectangles in image pixels. Each region remains tied to that atlas. Coordinates below belong to this particular sheet; replacing the image requires checking its layout.

<!-- BEGIN COMPILED: animation-create -->

```rust
    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        let sheet = ctx.assets.load_image("examples/assets/kenney-new-platformer-pack/spritesheets/spritesheet-characters-default.png");
        let atlas = ctx.renderer.create_atlas(sheet)?;
        let frames = [(774, 645), (129, 774), (258, 774)]
            .into_iter()
            .map(|(x, y)| {
                ctx.renderer
                    .atlas_region(&atlas, AtlasRegionRect::new(x, y, 128, 128)?)
            })
            .collect::<anyhow::Result<Vec<_>>>()?;
        let layer = ctx.renderer.create_layer(LayerConfig { priority: 0 })?;
        let sprite = ctx.renderer.create_sprite(
            SpriteSource::AtlasRegion(frames[0]),
            SpriteInit::new(layer).position(vec2(256.0, 116.0)),
        )?;
        Ok(Self {
            sprite,
            frames,
            index: 0,
            elapsed: 0.0,
        })
    }
```
<!-- END COMPILED: animation-create -->

## Advance the retained sprite

Keep the frame index and timer in the game. Once the accumulated time reaches 160 ms, select the next region and mutate the sprite's source. The capped frame delta deliberately slows animation after a long interruption rather than racing through missed frames.

<!-- BEGIN COMPILED: animation-update -->

```rust
    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        self.elapsed += ctx.dt.as_secs_f32().min(0.1);
        if self.elapsed >= 0.16 {
            self.elapsed -= 0.16;
            self.index = (self.index + 1) % self.frames.len();
            ctx.renderer.update_sprite(
                self.sprite,
                SpriteMutation::new().source(SpriteSource::AtlasRegion(self.frames[self.index])),
            )?;
        }
        Ok(())
    }
```
<!-- END COMPILED: animation-update -->

All frames reuse one underlying image. No image loading or new sprite creation occurs in the frame loop.

## Run and experiment

Run the exact game shown on this page from the repository root:

```sh
cargo run -p learning-paths-snippet --features native --bin animate-a-spritesheet
```

Edit `docs/snippets/learning-paths/src/animation.rs` and run the same command again. Try changing the frame interval to 0.3 seconds or reversing the frame order.

## Troubleshooting and next references

If the character is missing, check the working directory and sheet path. Unexpected fragments usually mean the region rectangles do not match the sheet layout.

Read [Atlases and sprites](/concepts/atlases-sprites/) and [Sprite Animation](/examples/sprite-animation/) for a broader treatment. The [API reference](/reference/) lists the owner methods and types used here.

## Complete checked game

This is the source compiled by that command. The small native launcher calls this same `Game` implementation; host packaging does not duplicate the game logic. See [host targets](/concepts/host-targets/) for current runtime availability.

<!-- BEGIN COMPILED: animation-game -->

```rust
use engine::prelude::*;

/// The spritesheet walkthrough's complete game.
pub struct SpriteAnimationGame {
    sprite: ItemId,
    frames: Vec<AtlasRegion>,
    index: usize,
    elapsed: f32,
}

impl Game for SpriteAnimationGame {
    fn config() -> GameConfig {
        GameConfig {
            title: "Animate a spritesheet",
            internal_resolution: uvec2(640, 360),
            ..GameConfig::default()
        }
    }

    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        let sheet = ctx.assets.load_image("examples/assets/kenney-new-platformer-pack/spritesheets/spritesheet-characters-default.png");
        let atlas = ctx.renderer.create_atlas(sheet)?;
        let frames = [(774, 645), (129, 774), (258, 774)]
            .into_iter()
            .map(|(x, y)| {
                ctx.renderer
                    .atlas_region(&atlas, AtlasRegionRect::new(x, y, 128, 128)?)
            })
            .collect::<anyhow::Result<Vec<_>>>()?;
        let layer = ctx.renderer.create_layer(LayerConfig { priority: 0 })?;
        let sprite = ctx.renderer.create_sprite(
            SpriteSource::AtlasRegion(frames[0]),
            SpriteInit::new(layer).position(vec2(256.0, 116.0)),
        )?;
        Ok(Self {
            sprite,
            frames,
            index: 0,
            elapsed: 0.0,
        })
    }

    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        self.elapsed += ctx.dt.as_secs_f32().min(0.1);
        if self.elapsed >= 0.16 {
            self.elapsed -= 0.16;
            self.index = (self.index + 1) % self.frames.len();
            ctx.renderer.update_sprite(
                self.sprite,
                SpriteMutation::new().source(SpriteSource::AtlasRegion(self.frames[self.index])),
            )?;
        }
        Ok(())
    }
}
```
<!-- END COMPILED: animation-game -->

Continue with [Add text and sound feedback](/tutorials/add-text-and-sound/).
