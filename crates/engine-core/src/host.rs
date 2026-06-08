//! Host-runner seams shared by the framework and platform crates.
//!
//! Host runners use this namespace to drive game frames, refresh backend
//! capabilities, sample input, and share platform-neutral helpers that should
//! not be root/prelude API. Individual seams are doc-hidden from ordinary
//! game-facing examples.

use crate::{
    FrameContext, Game, RenderPrimitive, Renderer, RendererBackendCaps, Result, SampledInputs,
};

#[doc(hidden)]
pub use crate::renderer::RendererOutputContext;

#[doc(hidden)]
pub mod controller;

#[doc(hidden)]
pub fn refresh_renderer_backend_caps_for_reset(
    renderer: &mut Renderer,
    caps: RendererBackendCaps,
) -> Result<()> {
    renderer.refresh_backend_caps_for_reset(caps)
}

#[doc(hidden)]
pub fn render_primitives_for_host(
    renderer: &mut Renderer,
    context: RendererOutputContext,
) -> Vec<RenderPrimitive> {
    renderer.render_primitives_for_context(context)
}

#[doc(hidden)]
pub trait InputSource {
    fn sample_into(&mut self, out: &mut SampledInputs);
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
