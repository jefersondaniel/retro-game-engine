use crate::{FrameContext, Game, Result, SampledInputs};

#[doc(hidden)]
pub trait InputSource {
    fn sample_inputs(&mut self) -> SampledInputs;
}

#[doc(hidden)]
pub trait HostAdapter {
    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> Result<()>;
    fn on_graphics_reset(&mut self, ctx: &mut FrameContext<'_>) -> Result<()>;
}

#[doc(hidden)]
pub struct GameAdapter<G: Game> {
    game: G,
}

impl<G: Game> GameAdapter<G> {
    pub fn new(ctx: &mut FrameContext<'_>) -> Result<Self> {
        Ok(Self { game: G::new(ctx)? })
    }

    pub fn game(&self) -> &G {
        &self.game
    }

    pub fn game_mut(&mut self) -> &mut G {
        &mut self.game
    }
}

impl<G: Game> HostAdapter for GameAdapter<G> {
    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> Result<()> {
        self.game.frame(ctx)
    }

    fn on_graphics_reset(&mut self, ctx: &mut FrameContext<'_>) -> Result<()> {
        self.game.on_graphics_reset(ctx)
    }
}
