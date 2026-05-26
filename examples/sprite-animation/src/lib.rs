//! Animates a sprite by cycling hard-coded atlas regions from a Kenney spritesheet.

#![allow(dead_code)]

use std::time::Duration;

use engine::prelude::*;

const WIDTH: u32 = 640;
const HEIGHT: u32 = 360;
const SHEET_PATH: &str =
    "examples/assets/kenney-new-platformer-pack/spritesheets/spritesheet-characters-default.png";

const FRAME_RECTS: &[(u32, u32, u32, u32)] = &[
    // character_yellow_idle, character_yellow_walk_a, character_yellow_walk_b.
    (774, 645, 128, 128),
    (129, 774, 128, 128),
    (258, 774, 128, 128),
];

struct SpriteAnimation {
    _atlas: Atlas,
    frames: Vec<AtlasRegion>,
    sprite: ItemId,
    frame_index: usize,
    frame_time: Duration,
}

impl Game for SpriteAnimation {
    fn config() -> GameConfig {
        GameConfig {
            title: "Sprite Animation",
            internal_resolution: (WIDTH, HEIGHT),
            audio: AudioConfig::default(),
            input: InputConfig::default(),
        }
    }

    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        ctx.renderer.set_clear_color(Color::rgb(0.06, 0.05, 0.10));

        let sheet = ctx.assets.load_image(SHEET_PATH);
        let atlas = ctx.renderer.create_atlas(sheet)?;
        let frames = FRAME_RECTS
            .iter()
            .map(|&(x, y, width, height)| {
                let rect = AtlasRegionRect::new(x, y, width, height)?;
                ctx.renderer.atlas_region(&atlas, rect)
            })
            .collect::<anyhow::Result<Vec<_>>>()?;

        let layer = ctx.renderer.create_layer(LayerConfig { priority: 0 })?;
        let mut init = SpriteInit::new(layer);
        init.position = (256.0, 116.0);
        init.scale = (1.0, 1.0);
        let sprite = ctx
            .renderer
            .create_sprite(SpriteSource::AtlasRegion(frames[0].clone()), init)?;

        Ok(Self {
            _atlas: atlas,
            frames,
            sprite,
            frame_index: 0,
            frame_time: Duration::ZERO,
        })
    }

    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        self.frame_time += ctx.dt.min(Duration::from_millis(100));
        if self.frame_time >= Duration::from_millis(160) {
            self.frame_time = Duration::ZERO;
            self.frame_index = (self.frame_index + 1) % self.frames.len();

            let mut mutation = SpriteMutation::new();
            mutation.set_source(SpriteSource::AtlasRegion(
                self.frames[self.frame_index].clone(),
            ));
            ctx.renderer.update_sprite(self.sprite, mutation)?;
        }

        Ok(())
    }
}

engine::run!(SpriteAnimation);
