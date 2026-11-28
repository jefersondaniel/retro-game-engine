//! Frames drawn into the offscreen image, then presented to the drawable
//! (ADR 0040, ADR 0049, ADR 0060), and the scene a host asks to be drawn
//! larger than the output (supersampling).
//!
//! `GlowRenderer::render` decides where a frame goes; this file holds what
//! happens once it goes to the image: binding the image (`begin_image`),
//! drawing the scene into it, and presenting it (`render_offscreen`). The
//! image and its present program are `present.rs`.
//!
//! Supersampling (`GlowRenderer::render_supersampled`) is a host's choice,
//! not this crate's: the host says how large the scene is drawn, and this
//! file only checks that the size is one it can draw (larger than what the
//! frame covers on the output, within the context's limits) and that the
//! image could be made. A scene image the driver refuses (out of memory, an
//! incomplete framebuffer) is optional, so it never fails the frame: the
//! drawable is bound again, the refusal is said once in the log, and the
//! context draws as `render` does from then on. A new context, after a
//! graphics reset, tries again.
//!
//! Shared contexts present to the framebuffer the host handed `render`, so
//! no frame asks the driver which one is bound; exclusive hosts that hand
//! none get the one bound when the frame started.

use std::num::NonZeroU32;

use engine_core::{
    ClearMode, Color, PresentFilter, Projection, ProjectionFit, RenderStats, Renderer, UVec2,
    ViewportConfig,
};
use engine_gl::FramebufferIntent;
use glow::HasContext;

#[cfg(feature = "frame-stages")]
use super::frame_stages::{RendererStage, StageClock};
use super::{present, FrameStart, GlowRenderer};

impl GlowRenderer {
    /// The framebuffer the frame presents to: the one the host handed
    /// `render`, which `begin_frame` bound (`None` is framebuffer zero), or
    /// the one bound now when the host handed none.
    pub(super) fn drawable_framebuffer(
        &self,
        framebuffer: Option<u32>,
    ) -> Option<glow::NativeFramebuffer> {
        match framebuffer {
            Some(name) => NonZeroU32::new(name).map(glow::NativeFramebuffer),
            None => unsafe { self.gl.get_parameter_framebuffer(glow::FRAMEBUFFER_BINDING) },
        }
    }

    /// The fit of the scene image for a scene drawn at `scene_size` on this
    /// output, or `None` when the frame draws as `render` does: the size is
    /// not larger than what the frame covers on the output on either axis,
    /// is smaller on one, or is beyond this context's limits, or an image
    /// was refused in this context before.
    pub(super) fn supersampled_image(
        &self,
        viewport: ViewportConfig,
        physical_output_size: UVec2,
        scene_size: UVec2,
    ) -> Option<ProjectionFit> {
        if self.supersampling_refused {
            return None;
        }
        let covered = viewport
            .fit_to_physical_output(physical_output_size)
            .content_size_physical;
        let limit = self.driver.backend_caps().max_logical_viewport_size;
        let larger = scene_size.x > covered.x || scene_size.y > covered.y;
        let drawable = scene_size.cmpge(covered).all() && scene_size.cmple(limit).all();
        (larger && drawable).then(|| {
            viewport
                .with_projection(Projection::Stretch)
                .fit_to_physical_output(scene_size)
        })
    }

    /// A scene image could not be made: draw as `render` does in this
    /// context from now on. The drawable is bound again, the cached state
    /// the attempt changed is forgotten, and the errors it left are read
    /// off, so the next upload does not fail on them.
    pub(super) fn refuse_supersampling(
        &mut self,
        error: anyhow::Error,
        drawable: Option<glow::NativeFramebuffer>,
    ) {
        engine_core::log::warn!(
            "the scene could not be drawn larger than the output; it is drawn at the output's \
             size in this graphics context: {error:#}"
        );
        self.supersampling_refused = true;
        unsafe { self.gl.bind_framebuffer(glow::FRAMEBUFFER, drawable) };
        super::shader::drain_errors(&self.gl);
        self.textures.invalidate_binding();
        self.state.invalidate();
    }

    /// Bind the offscreen image for a scene of `size`, making the present
    /// program and the image as needed. Gives whether the image holds the
    /// last frame shown (`LogicalPresenter::begin`).
    pub(super) fn begin_image(&mut self, size: UVec2, clear: Color) -> anyhow::Result<bool> {
        #[cfg(feature = "frame-stages")]
        let stage_start = StageClock::now();
        if self.presenter.is_none() {
            self.presenter = Some(present::LogicalPresenter::new(
                &self.gl,
                self.driver.dialect(),
            )?);
        }
        let presenter = self.presenter.as_mut().expect("presenter created above");
        let held = presenter.begin(&self.gl, size, clear);
        // Binding or making the image changed what these caches track.
        self.textures.invalidate_binding();
        self.state.invalidate();
        #[cfg(feature = "frame-stages")]
        self.stages
            .span_mut(RendererStage::Begin)
            .add_until_now(stage_start);
        held
    }

    /// Render the scene into the image `begin_image` bound, then present it
    /// over `drawable` with `filter` (ADR 0040, ADR 0049). The image is kept
    /// between frames, so `ClearMode::Never` draws over the last one, and
    /// `held` says whether it holds it (ADR 0060).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn render_offscreen(
        &mut self,
        renderer: &mut Renderer,
        image: ProjectionFit,
        physical_output_size: UVec2,
        repeat: bool,
        held: bool,
        filter: PresentFilter,
        drawable: Option<glow::NativeFramebuffer>,
    ) -> anyhow::Result<RenderStats> {
        let viewport = self.fitted_viewport(renderer);
        let color = renderer.clear_color();
        #[cfg(feature = "frame-stages")]
        {
            self.stages.offscreen = true;
        }
        let start = match renderer.clear_mode() {
            // Only an image that holds the last frame can show it again,
            // whichever way frames start.
            _ if repeat && held => FrameStart::Repeat,
            ClearMode::Always => FrameStart::Clear(color.into()),
            ClearMode::Never => FrameStart::DrawOver,
        };
        let result = self.render_inner(
            renderer,
            image,
            FramebufferIntent::UseCurrentDrawable,
            start,
        );
        self.program.unbind_attributes(&self.gl);
        #[cfg(feature = "frame-stages")]
        let stage_start = StageClock::now();
        let _present_pass = self
            .presenter
            .as_mut()
            .expect("begin_image made the presenter")
            .present(
                &self.gl,
                drawable,
                viewport.fit_to_physical_output(physical_output_size),
                [color.r, color.g, color.b, color.a],
                filter,
                renderer.present_color(),
            );
        // The present pass changed bindings these caches track.
        self.state.invalidate();
        self.textures.invalidate_binding();
        self.program.invalidate_attribute_cache();
        #[cfg(feature = "frame-stages")]
        {
            self.stages.present = _present_pass;
            self.stages
                .span_mut(RendererStage::Present)
                .add_until_now(stage_start);
        }
        result
    }
}
