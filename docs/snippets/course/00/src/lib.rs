// ANCHOR: game
// ANCHOR: imports
use engine::prelude::*;
// ANCHOR_END: imports

// ANCHOR: image-ready
fn image_ready(ctx: &FrameContext<'_>, image: Image, path: &str) -> anyhow::Result<bool> {
    if let Some(error) = ctx.renderer.image_error(image)? {
        anyhow::bail!("Could not load {path}: {error}");
    }
    Ok(ctx.renderer.image_status(image)? == ResourceStatus::Ready)
}
// ANCHOR_END: image-ready

// ANCHOR: still
pub struct Course {
    image: Image,
}
// ANCHOR_END: still

impl Game for Course {
    // ANCHOR: config-still
    fn config() -> GameConfig {
        GameConfig {
            title: "Collect the coins",
            internal_resolution: uvec2(640, 360),
            render_resolution: RenderResolution::Logical,
            ..GameConfig::default()
        }
    }
    // ANCHOR_END: config-still

    // ANCHOR: new-still
    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        ctx.renderer.set_clear_color(Color::rgb(0.55, 0.78, 0.95));

        let image = ctx.assets.load_image("assets/characters/beige_idle.png");
        let world = ctx.renderer.create_layer(LayerConfig { priority: 0 })?;

        ctx.renderer.create_sprite(
            SpriteSource::Image(image),
            SpriteInit::new(world)
                .position(vec2(96.0, 168.0))
                .origin(vec2(64.0, 0.0)),
        )?;

        Ok(Self { image })
    }
    // ANCHOR_END: new-still

    // ANCHOR: frame-still
    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        image_ready(ctx, self.image, "assets/characters/beige_idle.png")?;
        Ok(())
    }
    // ANCHOR_END: frame-still
}

engine::run!(Course);
// ANCHOR_END: game
