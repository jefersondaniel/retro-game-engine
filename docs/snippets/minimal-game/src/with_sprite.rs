//! The Quick Start game after its last step: a picture from the game's own
//! `assets` folder, drifting across the screen.

// ANCHOR: sprite-game
use engine::prelude::*;

pub struct MinimalGame {
    /// The sprite on screen; we keep its ID to move it later.
    player: ItemId,
    /// Where the sprite is, in game pixels from the top-left corner.
    position: Vec2,
}

impl Game for MinimalGame {
    fn config() -> GameConfig {
        GameConfig {
            title: "Minimal Game",
            internal_resolution: uvec2(320, 240),
            ..GameConfig::default()
        }
    }

    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        ctx.renderer.set_clear_color(Color::rgb(0.08, 0.10, 0.14));

        // Ask for the picture. This returns at once; the file loads in the
        // background, and the sprite appears as soon as it is ready.
        let image = ctx.assets.load_image("assets/characters/beige_front.png");

        // Items are drawn on layers; one layer is enough for now.
        let layer = ctx.renderer.create_layer(LayerConfig::default())?;

        // Put the picture on screen. The file is 128 x 128 pixels, so show it
        // at half size on our 320 x 240 screen.
        let position = vec2(128.0, 88.0);
        let player = ctx.renderer.create_sprite(
            SpriteSource::Image(image),
            SpriteInit::new(layer).position(position).scale_uniform(0.5),
        )?;

        Ok(Self { player, position })
    }

    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        // Drift right at 40 pixels per second, wrapping back to the left edge.
        let seconds = ctx.dt.as_secs_f32();
        self.position.x = (self.position.x + 40.0 * seconds) % 320.0;

        // Tell the engine where the sprite is now.
        ctx.renderer
            .update_sprite(self.player, SpriteMutation::new().position(self.position))?;
        Ok(())
    }
}
// ANCHOR_END: sprite-game
