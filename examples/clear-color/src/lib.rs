//! Clears the output to a fixed color.

#![allow(dead_code)]

use engine::prelude::*;

struct ClearColor;

impl Game for ClearColor {
    fn config() -> GameConfig {
        GameConfig {
            title: "Clear Color",
            internal_resolution: uvec2(640, 360),
            audio: AudioConfig::default(),
            input: InputConfig::default(),
        }
    }

    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        ctx.renderer.set_clear_color(Color::rgb(0.08, 0.11, 0.18));
        Ok(Self)
    }

    fn frame(&mut self, _ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        Ok(())
    }
}

engine::run!(ClearColor);
