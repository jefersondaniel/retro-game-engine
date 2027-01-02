//! Desktop frame recording trial. The listing also replaces the Quick Start library.

// ANCHOR: layer-trial
use engine::prelude::*;
use engine::{FrameStageSampling, HostEffect};

const LAYERS: i32 = 1; // Try 32 next.
const CHANGE: bool = true;

pub struct Course {
    first: ItemId,
    frame: u64,
}

impl Game for Course {
    fn config() -> GameConfig {
        GameConfig {
            internal_resolution: uvec2(320, 180),
            render_resolution: RenderResolution::Logical,
            ..GameConfig::default()
        }
    }

    fn new(ctx: &mut FrameContext<'_>) -> engine::Result<Self> {
        let white = ctx
            .renderer
            .create_image(ImageData::rgba8(2, 2, vec![255; 16])?)?;
        let mut first = None;
        let count = 8000 / LAYERS;
        for priority in 0..LAYERS {
            let layer = ctx.renderer.create_layer(LayerConfig { priority })?;
            for n in 0..count {
                let i = priority * count + n;
                let point = vec2((i % 100 * 3 + 10) as f32, (i / 100 * 2 + 10) as f32);
                let item = ctx.renderer.create_sprite(
                    SpriteSource::Image(white),
                    SpriteInit::new(layer).position(point),
                )?;
                first.get_or_insert(item);
            }
        }
        Ok(Self {
            first: first.unwrap(),
            frame: 0,
        })
    }

    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> engine::Result<()> {
        self.frame += 1;
        if CHANGE {
            let blue = if self.frame % 2 == 0 { 0.0 } else { 0.5 };
            let tint = Color::rgb(1.0, 0.0, blue);
            ctx.renderer
                .update_sprite(self.first, SpriteMutation::new().color_mod(tint))?;
        }
        let request = match self.frame {
            30 => FrameStageSampling::Start,
            120 => FrameStageSampling::Stop,
            _ => return Ok(()),
        };
        ctx.host_effects
            .push(HostEffect::SampleFrameStages(request));
        Ok(())
    }
}

engine::run!(Course);
// ANCHOR_END: layer-trial
