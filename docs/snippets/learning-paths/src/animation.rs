//! A tiny elapsed-time animation over retained atlas regions.

// ANCHOR: animation-game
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

    // ANCHOR: animation-create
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
    // ANCHOR_END: animation-create

    // ANCHOR: animation-update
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
    // ANCHOR_END: animation-update
}
// ANCHOR_END: animation-game
