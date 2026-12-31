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
//! drawable is bound again, the refusal is said in the log, and the frame
//! is drawn as `render` draws it. The context then draws every scene at
//! least as large (in pixels) as `render` does, and tries a smaller one once:
//! a driver that refused 2 times the output may still make 1.5 times. A new
//! context, after a graphics reset, tries every size again. A GL error that
//! was already pending when the image was made is not a refusal: it fails
//! the frame, as the next upload check would have, and refuses no size
//! (`begin_scene_image`).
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
use super::{present, present::ImageFailure, FrameStart, GlowRenderer};

/// What became of the image a supersampled scene asked for
/// (`GlowRenderer::begin_scene_image`).
pub(super) enum SceneImage {
    /// Bound; `held` says whether it holds the last frame shown.
    Bound { held: bool },
    /// The driver refused it: the frame is drawn at the output's size.
    Refused,
}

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
    /// is smaller on one, or is beyond this context's limits, or an image of
    /// as many pixels or more was refused in this context before.
    pub(super) fn supersampled_image(
        &self,
        viewport: ViewportConfig,
        physical_output_size: UVec2,
        scene_size: UVec2,
    ) -> Option<ProjectionFit> {
        if self
            .refused_scene
            .is_some_and(|refused| pixel_count(scene_size) >= pixel_count(refused))
        {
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

    /// A scene image of `scene_size` could not be made: no scene that large
    /// is tried again in this context. The drawable is bound again, the
    /// cached state the attempt changed is forgotten, and the errors it left
    /// are read off, so the next upload does not fail on them.
    pub(super) fn refuse_supersampling(
        &mut self,
        scene_size: UVec2,
        error: anyhow::Error,
        drawable: Option<glow::NativeFramebuffer>,
    ) {
        engine_core::log::warn!(
            "the scene could not be drawn at {}x{}, larger than the output; scenes that large \
             are drawn at the output's size in this graphics context: {error:#}",
            scene_size.x,
            scene_size.y
        );
        // Keep the smallest refused: whatever order refusals come in, no
        // scene of as many pixels is tried again.
        self.refused_scene = Some(match self.refused_scene {
            Some(refused) if pixel_count(refused) <= pixel_count(scene_size) => refused,
            _ => scene_size,
        });
        unsafe { self.gl.bind_framebuffer(glow::FRAMEBUFFER, drawable) };
        super::shader::drain_errors(&self.gl);
        self.textures.invalidate_binding();
        self.state.invalidate();
    }

    /// Bind the image a supersampled scene of `size` asked for. A driver
    /// refusing it is a fallback, not a failure: the context refuses scenes
    /// that large and the frame goes to the output's size. A GL error that
    /// was pending before is not the image's, and fails the frame as it
    /// would at the next upload check, refusing nothing.
    pub(super) fn begin_scene_image(
        &mut self,
        size: UVec2,
        clear: Color,
        drawable: Option<glow::NativeFramebuffer>,
    ) -> anyhow::Result<SceneImage> {
        match self.begin_image(size, clear) {
            Ok(held) => Ok(SceneImage::Bound { held }),
            Err(ImageFailure::Refused(error)) => {
                self.refuse_supersampling(size, error, drawable);
                Ok(SceneImage::Refused)
            }
            Err(failure @ ImageFailure::ErrorAlreadyPending(_)) => Err(failure.into()),
        }
    }

    /// Bind the offscreen image for a scene of `size`, making the present
    /// program and the image as needed. Gives whether the image holds the
    /// last frame shown (`LogicalPresenter::begin`). A present program that
    /// cannot be made refuses the image, as the driver refusing it does.
    pub(super) fn begin_image(&mut self, size: UVec2, clear: Color) -> Result<bool, ImageFailure> {
        #[cfg(feature = "frame-stages")]
        let stage_start = StageClock::now();
        if self.presenter.is_none() {
            self.presenter = Some(
                present::LogicalPresenter::new(&self.gl, self.driver.dialect())
                    .map_err(ImageFailure::Refused)?,
            );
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
                self.driver.is_shared(),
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

/// The pixels of an image of `size`, which orders the scene sizes a context
/// refused.
fn pixel_count(size: UVec2) -> u64 {
    u64::from(size.x) * u64::from(size.y)
}
