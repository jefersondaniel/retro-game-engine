//! Draws a sprite from in-memory indexed pixels with swappable palettes.

#![allow(dead_code)]

use std::time::Duration;

use engine::prelude::*;

const SIZE: u32 = 16;

struct PaletteSprite {
    sprite: ItemId,
    variants: [PaletteVariant; 2],
    active: usize,
    elapsed: Duration,
}

impl Game for PaletteSprite {
    fn config() -> GameConfig {
        GameConfig {
            title: "Palette Sprite",
            internal_resolution: uvec2(320, 180),
            audio: AudioConfig::default(),
            input: InputConfig::default(),
        }
    }

    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        ctx.renderer.set_clear_color(Color::rgb(0.04, 0.05, 0.09));

        let indexed = ctx.renderer.create_indexed_image(IndexedImageData::new(
            SIZE,
            SIZE,
            checker_indices(),
        )?)?;
        let cool = ctx.renderer.palette_variant(
            indexed,
            Palette::from_colors(vec![
                Color::rgba(0.0, 0.0, 0.0, 0.0),
                Color::rgb(0.20, 0.76, 1.00),
                Color::rgb(0.95, 0.95, 1.00),
            ])?,
            MaskPolicy::Index0Transparent,
        )?;
        let warm = ctx.renderer.palette_variant(
            indexed,
            Palette::from_colors(vec![
                Color::rgba(0.0, 0.0, 0.0, 0.0),
                Color::rgb(1.00, 0.44, 0.18),
                Color::rgb(1.00, 0.92, 0.35),
            ])?,
            MaskPolicy::Index0Transparent,
        )?;

        let layer = ctx.renderer.create_layer(LayerConfig { priority: 0 })?;
        let sprite = ctx.renderer.create_sprite(
            SpriteSource::PaletteVariant(cool),
            SpriteInit::new(layer)
                .position(vec2(128.0, 58.0))
                .scale_uniform(4.0),
        )?;

        Ok(Self {
            sprite,
            variants: [cool, warm],
            active: 0,
            elapsed: Duration::ZERO,
        })
    }

    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        self.elapsed += ctx.dt.min(Duration::from_millis(100));
        if self.elapsed >= Duration::from_millis(600) {
            self.elapsed = Duration::ZERO;
            self.active = (self.active + 1) % self.variants.len();
            ctx.renderer.update_sprite(
                self.sprite,
                SpriteMutation::new()
                    .source(SpriteSource::PaletteVariant(self.variants[self.active])),
            )?;
        }
        Ok(())
    }
}

fn checker_indices() -> Vec<u8> {
    let mut indices = Vec::with_capacity((SIZE * SIZE) as usize);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let border = x == 0 || y == 0 || x == SIZE - 1 || y == SIZE - 1;
            let diagonal = x == y || x + y == SIZE - 1;
            let fill = ((x / 4) + (y / 4)) % 2 == 0;
            indices.push(if border || diagonal {
                2
            } else if fill {
                1
            } else {
                0
            });
        }
    }
    indices
}

engine::run!(PaletteSprite);
