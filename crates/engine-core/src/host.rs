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

/// Host-owned scratch storage for extracted render primitives.
///
/// The scratch owns private primitive storage so host renderers can reuse outer
/// vector capacity across frames. Extraction clears stale elements before
/// filling it, but extracted primitives can hold CPU image/glyph/page snapshots;
/// hosts should call `clear` after backend batch or command planning and on
/// skipped render/reset/destroy paths.
#[doc(hidden)]
#[derive(Debug, Default)]
pub struct RenderPrimitiveScratch {
    primitives: Vec<RenderPrimitive>,
}

impl RenderPrimitiveScratch {
    pub fn new() -> Self {
        Self::default()
    }

    /// Drops retained primitive contents while keeping allocation capacity.
    ///
    /// Host renderers should call this after backend batch or command planning,
    /// and on skipped render/reset/destroy paths, so previous-frame CPU texture
    /// snapshots are not retained longer than needed.
    pub fn clear(&mut self) {
        self.primitives.clear();
    }

    pub fn as_slice(&self) -> &[RenderPrimitive] {
        &self.primitives
    }

    pub fn len(&self) -> usize {
        self.primitives.len()
    }

    pub fn is_empty(&self) -> bool {
        self.primitives.is_empty()
    }

    pub fn capacity(&self) -> usize {
        self.primitives.capacity()
    }
}

/// Extracts ordered render primitives into host-owned scratch storage.
///
/// This clears previous scratch elements before filling and retains allocation
/// capacity for reuse. Extraction may perform bounded TTF glyph preparation
/// before primitive emission, so host renderers should treat this as
/// render-phase work and clear scratch contents after consuming the slice.
#[doc(hidden)]
pub fn extract_render_primitives_into(
    renderer: &mut Renderer,
    context: RendererOutputContext,
    scratch: &mut RenderPrimitiveScratch,
) {
    // Extraction may perform bounded TTF glyph preparation before emitting
    // primitives, so host renderers should treat this as render-phase work.
    renderer.render_primitives_into_for_context(&mut scratch.primitives, context);
}

#[doc(hidden)]
/// Allocating convenience wrapper for tests and transitional host code.
///
/// Host render loops should own `RenderPrimitiveScratch` and call
/// `extract_render_primitives_into` instead.
pub fn render_primitives_for_host(
    renderer: &mut Renderer,
    context: RendererOutputContext,
) -> Vec<RenderPrimitive> {
    let mut scratch = RenderPrimitiveScratch::new();
    extract_render_primitives_into(renderer, context, &mut scratch);
    scratch.primitives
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
