//! Minimal checked tutorial game used by the Quick Start.

// ANCHOR: game
use engine::prelude::*;

pub struct MinimalGame;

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
        Ok(Self)
    }

    // ANCHOR: frame
    fn frame(&mut self, _ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        Ok(())
    }
    // ANCHOR_END: frame
}

engine::run!(MinimalGame);
// ANCHOR_END: game

/// The same game after the Quick Start's last step (shown without `run!`,
/// which this crate already has above).
pub mod with_sprite;
