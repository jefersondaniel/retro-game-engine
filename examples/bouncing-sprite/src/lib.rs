//! Loads a PNG sprite asset and bounces it around the viewport.

#![allow(dead_code)]

use engine::prelude::*;

const WIDTH: u32 = 640;
const HEIGHT: u32 = 360;
const SPRITE_PATH: &str = "examples/bouncing-sprite/assets/kenney-character-0000.png";

struct BouncingSprite {
    image: Image,
    sprite: ItemId,
    position: (f32, f32),
    velocity: (f32, f32),
    scale: f32,
}

impl Game for BouncingSprite {
    fn config() -> GameConfig {
        GameConfig {
            title: "Bouncing Sprite",
            internal_resolution: (WIDTH, HEIGHT),
            audio: AudioConfig::default(),
        }
    }

    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        ctx.renderer.set_clear_color(Color::rgb(0.04, 0.07, 0.12));

        let image = ctx.assets.load_image(SPRITE_PATH);
        let layer = ctx.renderer.create_layer(LayerConfig { priority: 0 })?;
        let mut init = SpriteInit::new(layer);
        init.position = (48.0, 48.0);
        init.scale = 4.0;
        let sprite = ctx
            .renderer
            .create_sprite(SpriteSource::Image(image.clone()), init)?;

        Ok(Self {
            image,
            sprite,
            position: (48.0, 48.0),
            velocity: (110.0, 82.0),
            scale: 4.0,
        })
    }

    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        let dt = ctx.dt.as_secs_f32().min(0.05);
        self.position.0 += self.velocity.0 * dt;
        self.position.1 += self.velocity.1 * dt;

        if let Some((sprite_width, sprite_height)) = self.image.dimensions() {
            let max_x = WIDTH as f32 - sprite_width as f32 * self.scale;
            let max_y = HEIGHT as f32 - sprite_height as f32 * self.scale;

            if self.position.0 <= 0.0 || self.position.0 >= max_x {
                self.position.0 = self.position.0.clamp(0.0, max_x.max(0.0));
                self.velocity.0 = -self.velocity.0;
            }
            if self.position.1 <= 0.0 || self.position.1 >= max_y {
                self.position.1 = self.position.1.clamp(0.0, max_y.max(0.0));
                self.velocity.1 = -self.velocity.1;
            }
        }

        let mut mutation = SpriteMutation::new();
        mutation.set_position(self.position.0, self.position.1);
        ctx.renderer.update_sprite(self.sprite, mutation)
    }
}

engine::run!(BouncingSprite);
