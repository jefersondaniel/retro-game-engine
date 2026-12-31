//! Driver execution shared by the native (desktop, Android, and iOS) and libretro
//! OpenGL-family hosts.
//!
//! `GlowRenderer` owns GPU names, upload/residency bookkeeping and retained
//! frame scratch. Window/context creation and presentation belong to callers;
//! pure rendering plans belong to `engine-gl`. All driver entry points require
//! the creating context to be current on this thread. Dropping this value makes
//! no GL calls: explicitly destroy it while current, or abandon it after loss.
#![cfg(not(target_arch = "wasm32"))]

use engine_core::{
    host::{begin_render_frame, RendererOutputContext, RunList},
    PresentFilter, Projection, ProjectionFit, RenderResolution, RenderStats, Renderer,
    RendererBackendCaps, UVec2, ViewportConfig,
};
use engine_gl::{
    DrawableFrameIndex, EdgeRepeat, FramebufferIntent, GlCapabilities, GlClearColor, GlFrameTarget,
    GlLimits, GlLogicalResolution, LayerRunCache, LibretroGlContext, RendererRunSource,
    ScissorOrigin, SubmissionPlanner, SubmissionScratch, TextureResidency, TextureResidencyPolicy,
    TextureResidencyScratch,
};

mod buffers;
mod capture;
mod context;
mod fences;
#[cfg(feature = "frame-stages")]
pub mod frame_stages;
mod offscreen;
mod present;
mod shader;
mod state;
mod submission;
mod textures;
mod upload;

use buffers::GlBuffers;
use shader::ShaderPrograms;
use state::GlState;
use textures::GlTextures;

pub use context::ContextOwnership;

/// What a frame's drawing starts from.
#[derive(Clone, Copy)]
enum FrameStart {
    Clear(GlClearColor),
    /// Over what the framebuffer holds (`ClearMode::Never`).
    DrawOver,
    /// Nothing drawn, prewarm uploads only: the kept image is shown again
    /// (`Renderer::repeat_frame`).
    Repeat,
}
use context::DriverContext;
#[cfg(feature = "frame-stages")]
use frame_stages::{RendererStage, RendererStages, StageClock};
use offscreen::SceneImage;
use submission::{map_render_stats, submit_commands};

/// Numbers the GPU contexts renderers report submissions for (ADR 0071): a
/// renderer takes one when made, and a new one when its textures are all
/// deleted, so engine-core never mixes up serials of two contexts.
static NEXT_GPU_CONTEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

fn next_gpu_context() -> u64 {
    NEXT_GPU_CONTEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

/// `viewport` as a context fits it to its output: stretched to fill it when
/// the context is shared (`GlowRenderer::fitted_viewport` says why), as the
/// game asked otherwise.
fn fitted_viewport(viewport: ViewportConfig, shared: bool) -> ViewportConfig {
    if shared {
        viewport.with_projection(Projection::Stretch)
    } else {
        viewport
    }
}

pub struct GlowRenderer {
    gl: glow::Context,
    program: ShaderPrograms,
    buffers: GlBuffers,
    state: GlState,
    textures: GlTextures,
    batch_planner: engine_gl::BatchPlanner,
    /// This frame's layer runs, and the batches kept from earlier frames
    /// (ADR 0044).
    runs: RunList,
    layer_cache: LayerRunCache,
    submission_planner: SubmissionPlanner,
    submission_scratch: SubmissionScratch,
    texture_residency: TextureResidency,
    /// Ids of textures the game freed, moved from the renderer each frame.
    released_textures: Vec<u64>,
    texture_policy: TextureResidencyPolicy,
    texture_scratch: TextureResidencyScratch,
    next_drawable_frame: u64,
    diagnostics: GlDiagnostics,
    driver: DriverContext,
    /// The offscreen image and its present pass, made on first use: for the
    /// logical render resolutions, while frames are not cleared, and for a
    /// scene drawn larger than the output (`render_supersampled`).
    presenter: Option<present::LogicalPresenter>,
    /// The smallest scene image refused in this context: scenes as large are
    /// drawn as `render` draws them (`offscreen.rs`).
    refused_scene: Option<UVec2>,
    /// The size the last frame's scene was drawn at, when it was drawn
    /// larger than the output (`render_supersampled`).
    supersampled_scene: Option<UVec2>,
    /// What the last render spent in each stage (`frame-stages` only).
    #[cfg(feature = "frame-stages")]
    stages: RendererStages,
    /// Which submissions the GPU finished (ADR 0071).
    fences: fences::GpuFences,
    /// The context engine-core's submission reports are for, and the serial
    /// of the last submission.
    gpu_context: u64,
    submission_serial: u64,
    /// The textures the last submission's draws may sample.
    sampled_textures: Vec<u64>,
    _thread_affinity: std::marker::PhantomData<std::rc::Rc<()>>,
}

/// Marks a `GlowRenderer::new` error that says the context itself cannot run
/// the renderer: the wrong version or profile, or limits below what the
/// renderer needs. Found with `error.downcast_ref::<ContextUnsupported>()`.
///
/// A host with another way to draw may take this as "no usable OpenGL here"
/// and use it. Errors without the mark, a shader that does not compile on a
/// context that passed these checks, say, are defects to report, not a
/// reason to draw some other way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ContextUnsupported;

impl std::fmt::Display for ContextUnsupported {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("this OpenGL context cannot run the renderer")
    }
}

impl std::error::Error for ContextUnsupported {}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct GlDiagnostics {
    pub draw_calls: u32,
    pub render_batches: u32,
    pub texture_uploads: u32,
    pub texture_upload_bytes: u64,
    pub buffer_data_calls: u32,
    pub buffer_data_bytes: u64,
    pub texture_binds: u32,
    pub sampler_changes: u32,
    pub state_commands: u32,
    pub effective_state_changes: u32,
    pub attribute_pointer_applications: u32,
}

impl GlowRenderer {
    /// Create GPU objects for a current, validated desktop GL/GLES context.
    ///
    /// `max_output_size` is the host's advertised maximum drawable geometry.
    /// Pass `UVec2::splat(u32::MAX)` when the host has no additional limit.
    ///
    /// # Safety
    /// `gl` must resolve functions from the current context on this thread.
    /// For shared contexts with ARB/EXT/ANGLE instanced-array support, the loader
    /// must resolve `glVertexAttribDivisor` to the supported core or extension
    /// entry point. The caller must keep this context current for every unsafe
    /// method below.
    pub unsafe fn new(
        gl: glow::Context,
        context: LibretroGlContext,
        ownership: ContextOwnership,
        max_output_size: UVec2,
    ) -> anyhow::Result<Self> {
        let driver = DriverContext::new(&gl, context, ownership, max_output_size)
            .map_err(|error| error.context(ContextUnsupported))?;
        let capabilities = GlCapabilities::libretro(context, GlLimits::baseline_2d());
        let mut program = ShaderPrograms::new(&gl, driver.dialect())?;
        let mut buffers = match GlBuffers::new(&gl, driver.needs_owned_vertex_array()) {
            Ok(buffers) => buffers,
            Err(error) => {
                program.delete_with_current_context(&gl);
                return Err(error);
            }
        };
        let batch_planner = match engine_gl::BatchPlanner::new(capabilities) {
            Ok(batch_planner) => batch_planner,
            Err(error) => {
                buffers.delete_with_current_context(&gl);
                program.delete_with_current_context(&gl);
                return Err(error);
            }
        };
        Ok(Self {
            program,
            buffers,
            state: GlState::default(),
            textures: GlTextures::new(driver.is_core_profile()),
            batch_planner,
            runs: RunList::new(),
            layer_cache: LayerRunCache::new(),
            submission_planner: SubmissionPlanner::new(),
            submission_scratch: SubmissionScratch::new(),
            texture_residency: TextureResidency::new(),
            released_textures: Vec::new(),
            texture_policy: TextureResidencyPolicy::default(),
            texture_scratch: TextureResidencyScratch::new(),
            next_drawable_frame: 0,
            diagnostics: GlDiagnostics::default(),
            driver,
            presenter: None,
            refused_scene: None,
            supersampled_scene: None,
            #[cfg(feature = "frame-stages")]
            stages: RendererStages::default(),
            fences: fences::GpuFences::new(&gl),
            gpu_context: next_gpu_context(),
            submission_serial: 0,
            sampled_textures: Vec::new(),
            gl,
            _thread_affinity: std::marker::PhantomData,
        })
    }

    /// Tell engine-core which submissions the GPU finished, without waiting.
    /// Hosts call it before the game's frame, so images placed in that frame
    /// may go on pages the GPU no longer reads; `render` calls it too.
    ///
    /// # Safety
    /// The context supplied to `new` must be alive and current on this thread.
    pub unsafe fn poll_gpu_completion(&mut self, renderer: &mut Renderer) {
        if let Some(finished_through) = self.fences.poll(&self.gl) {
            engine_core::host::record_gpu_completion(
                renderer,
                engine_core::GpuCompletion {
                    context: self.gpu_context,
                    finished_through,
                },
            );
        }
    }

    /// Report the submission `render` just made, and fence it.
    fn finish_submission(&mut self, renderer: &mut Renderer) {
        self.submission_serial += 1;
        engine_core::host::record_gpu_submission(
            renderer,
            &engine_core::GpuSubmission {
                context: self.gpu_context,
                serial: self.submission_serial,
                textures: &self.sampled_textures,
            },
        );
        self.sampled_textures.clear();
        self.fences.insert_after(&self.gl, self.submission_serial);
    }

    pub fn backend_caps(&self) -> RendererBackendCaps {
        self.driver.backend_caps()
    }

    /// Submit a frame; shared contexts require the frontend's current FBO.
    /// Framebuffer zero is valid. `None` preserves an exclusive host's drawable.
    ///
    /// # Safety
    /// The context supplied to `new` must be alive and current on this thread.
    /// A supplied framebuffer must belong to that context and fit the output.
    pub unsafe fn render(
        &mut self,
        renderer: &mut Renderer,
        physical_output_size: UVec2,
        framebuffer: Option<u32>,
    ) -> anyhow::Result<RenderStats> {
        self.render_frame(renderer, physical_output_size, framebuffer, None)
    }

    /// Submit a frame whose scene is drawn at `scene_size`, larger than what
    /// it covers on the output, into the offscreen image, which is then
    /// scaled down onto the output with linear filtering: supersampling, for
    /// a host whose output is smaller than the logical size and that wants
    /// its art sampled more finely than the output's pixels allow. The
    /// output, framebuffer and safety contract are `render`'s, and the
    /// frame is the output's size as there.
    ///
    /// The image is the one `ClearMode::Never`, `repeat_frame` and the
    /// present color use, so they behave as with any offscreen image, and
    /// text and scissors follow the image's pixels. A size no larger than
    /// what the frame covers on the output, smaller than it on either axis,
    /// or beyond the context's limits draws as `render` does. So does a size
    /// whose image the driver refuses, which is said in the log and never
    /// fails the frame; the context then tries only smaller images.
    /// `supersampled_scene` says what the frame was drawn at.
    ///
    /// # Safety
    /// As for `render`.
    pub unsafe fn render_supersampled(
        &mut self,
        renderer: &mut Renderer,
        physical_output_size: UVec2,
        framebuffer: Option<u32>,
        scene_size: UVec2,
    ) -> anyhow::Result<RenderStats> {
        self.render_frame(
            renderer,
            physical_output_size,
            framebuffer,
            Some(scene_size),
        )
    }

    /// The size the last frame's scene was drawn at when it was drawn larger
    /// than the output by `render_supersampled`; `None` when it was drawn at
    /// the output's size, as by `render`, or the image was refused.
    pub fn supersampled_scene(&self) -> Option<UVec2> {
        self.supersampled_scene
    }

    /// `render`, with the scene drawn at `scene_size` when there is one and
    /// this context can (`render_supersampled`).
    unsafe fn render_frame(
        &mut self,
        renderer: &mut Renderer,
        physical_output_size: UVec2,
        framebuffer: Option<u32>,
        scene_size: Option<UVec2>,
    ) -> anyhow::Result<RenderStats> {
        // Taken first, so a request never outlives the render it was for.
        let repeat = engine_core::host::take_repeat_request(renderer);
        self.supersampled_scene = None;
        #[cfg(feature = "frame-stages")]
        {
            self.stages = RendererStages::default();
        }
        // Unavailable surfaces do not enter the driver, acquire framebuffer
        // handles, or age texture residency. Still release per-frame scratch.
        if physical_output_size.x == 0 || physical_output_size.y == 0 {
            let fit = self
                .fitted_viewport(renderer)
                .fit_to_physical_output(physical_output_size);
            let start = FrameStart::Clear(renderer.clear_color().into());
            let result = self.render_inner(renderer, fit, self.drawable_intent(), start);
            self.clear_frame_scratch();
            return result;
        }
        self.driver
            .validate_frame(physical_output_size, framebuffer)?;
        self.poll_gpu_completion(renderer);
        if self.driver.is_shared() {
            self.state.invalidate();
            self.textures.invalidate_binding();
            self.program.invalidate_attribute_cache();
        }
        self.driver.begin_frame(&self.gl, framebuffer);
        if self.driver.is_shared() && self.driver.has_attribute_divisors() {
            self.program.reset_attribute_divisors(&self.gl);
        }
        // The game may change its texture budget between frames.
        self.texture_policy = TextureResidencyPolicy::from(renderer.texture_budget());
        let viewport = self.fitted_viewport(renderer);
        let supersampled = scene_size
            .and_then(|size| self.supersampled_image(viewport, physical_output_size, size));
        let result = match supersampled {
            Some(image) => {
                let drawable = self.drawable_framebuffer(framebuffer);
                let color = renderer.clear_color();
                match self.begin_scene_image(image.physical_output_size, color, drawable) {
                    // A scene scaled down is filtered whatever the game's
                    // present filter: nearest would drop the samples the
                    // larger scene was drawn for.
                    Ok(SceneImage::Bound { held }) => {
                        self.supersampled_scene = Some(image.physical_output_size);
                        self.render_offscreen(
                            renderer,
                            image,
                            physical_output_size,
                            repeat,
                            held,
                            PresentFilter::Linear,
                            drawable,
                        )
                    }
                    // The driver refused the image; `begin_scene_image`
                    // said so and remembered the size.
                    Ok(SceneImage::Refused) => self.render_at_output_size(
                        renderer,
                        physical_output_size,
                        framebuffer,
                        repeat,
                    ),
                    // An error pending before the image was made, not the
                    // image's: the frame fails as an upload check would
                    // fail it, and no size is refused.
                    Err(error) => Err(error),
                }
            }
            None => self.render_at_output_size(renderer, physical_output_size, framebuffer, repeat),
        };
        // Libretro's video callback resumes the frontend renderer in this same
        // context. Release our bindings on success and on fallible upload paths.
        if self.driver.is_shared() {
            self.program.unbind_attributes(&self.gl);
            self.driver.finish_frame(&self.gl);
        }
        self.finish_submission(renderer);
        self.clear_frame_scratch();
        if let Ok(stats) = &result {
            renderer.record_render(stats);
        }
        result
    }

    /// Draw the frame as the render resolution and the frame image say:
    /// into the offscreen image when they ask for one, else straight to the
    /// drawable `begin_frame` bound.
    fn render_at_output_size(
        &mut self,
        renderer: &mut Renderer,
        physical_output_size: UVec2,
        framebuffer: Option<u32>,
        repeat: bool,
    ) -> anyhow::Result<RenderStats> {
        // Libretro already renders at the size it hands the frontend to
        // scale, so it draws as `Output` does: offscreen only while frames
        // are not cleared, as the frontend's framebuffer may change from one
        // frame to the next (ADR 0060).
        let resolution = if self.driver.is_shared() {
            RenderResolution::Output
        } else {
            renderer.render_resolution()
        };
        let viewport = self.fitted_viewport(renderer);
        let offscreen = viewport.offscreen_fit(
            resolution,
            renderer.required_frame_image(),
            physical_output_size,
        );
        match offscreen {
            Some(image) => {
                let drawable = self.drawable_framebuffer(framebuffer);
                let held = self.begin_image(image.physical_output_size, renderer.clear_color())?;
                let filter = renderer.present_filter();
                self.render_offscreen(
                    renderer,
                    image,
                    physical_output_size,
                    repeat,
                    held,
                    filter,
                    drawable,
                )
            }
            None => {
                if let Some(presenter) = &mut self.presenter {
                    presenter.forget_last_frame();
                }
                let fit = viewport.fit_to_physical_output(physical_output_size);
                let start = FrameStart::Clear(renderer.clear_color().into());
                self.render_inner(renderer, fit, self.drawable_intent(), start)
            }
        }
    }

    /// The viewport as this context fits it to its output. A shared
    /// (libretro) context is handed an output of the viewport's own shape,
    /// which may be smaller than the logical size and differ from its
    /// aspect by the rounding of a pixel; the frontend applies the game's
    /// aspect when it shows the frame. So the scene fills that output from
    /// edge to edge, where the game's projection would leave a bar of a
    /// pixel inside it (a 1000x700 scene on 512x358 letterboxes to 511x358).
    fn fitted_viewport(&self, renderer: &Renderer) -> ViewportConfig {
        fitted_viewport(renderer.viewport(), self.driver.is_shared())
    }

    /// The drawable a frame drawn straight to the output goes to.
    fn drawable_intent(&self) -> FramebufferIntent {
        if self.driver.is_shared() {
            FramebufferIntent::FrontendCurrentDrawable
        } else {
            FramebufferIntent::UseCurrentDrawable
        }
    }

    /// Draw the frame into the bound framebuffer from `start`.
    fn render_inner(
        &mut self,
        renderer: &mut Renderer,
        fit: ProjectionFit,
        framebuffer_intent: FramebufferIntent,
        start: FrameStart,
    ) -> anyhow::Result<RenderStats> {
        #[cfg(feature = "frame-stages")]
        let stage_start = StageClock::now();
        self.reset_frame_diagnostics();
        let viewport = renderer.viewport();
        let Some(frame_target) = GlFrameTarget::drawable(
            fit,
            GlLogicalResolution::from_uvec2(viewport.size),
            framebuffer_intent,
            ScissorOrigin::UpperLeft,
        ) else {
            self.submission_planner
                .skip_surface_unavailable(&mut self.submission_scratch);
            self.texture_residency
                .skip_surface_unavailable(&mut self.texture_scratch);
            return Ok(RenderStats::default());
        };

        // Textures of unloaded images and destroyed atlases are deleted in
        // this frame's texture actions (ADR 0043).
        engine_core::host::take_released_textures(renderer, &mut self.released_textures);
        self.texture_residency
            .queue_released_textures(&self.released_textures);
        self.released_textures.clear();
        let context = RendererOutputContext::from_projection_fit(fit);
        begin_render_frame(renderer, context, &mut self.runs);
        #[cfg(feature = "frame-stages")]
        let stage_start = self
            .stages
            .span_mut(RendererStage::Begin)
            .add_until_now(stage_start);
        let batch_frame = self.layer_cache.build_frame(
            &self.runs,
            &mut RendererRunSource::new(renderer, context),
            &self.batch_planner,
            &self.texture_residency,
        )?;
        #[cfg(feature = "frame-stages")]
        let stage_start = self
            .stages
            .span_mut(RendererStage::Extraction)
            .add_until_now(stage_start);
        let batch_stats = batch_frame.stats();
        self.diagnostics.render_batches = batch_stats.batches;

        let submission_plan = match start {
            FrameStart::Clear(color) => self.submission_planner.plan_frame_into(
                frame_target,
                Some(color),
                batch_frame,
                &mut self.submission_scratch,
            )?,
            FrameStart::DrawOver => self.submission_planner.plan_frame_into(
                frame_target,
                None,
                batch_frame,
                &mut self.submission_scratch,
            )?,
            FrameStart::Repeat => self.submission_planner.plan_repeat_frame_into(
                frame_target,
                batch_frame,
                &mut self.submission_scratch,
            )?,
        };
        let buffer_plan = submission_plan.buffer_upload_plan();
        let drawable_frame = DrawableFrameIndex::new(self.next_drawable_frame);
        let texture_plan = self
            .texture_residency
            .plan_submission_drawable_batches_into(
                drawable_frame,
                batch_frame,
                submission_plan.drawable_batches(),
                &self.texture_policy,
                &mut self.texture_scratch,
            )?;
        let deferred_texture_uploads = texture_plan.stats().uploads.deferred_uploads;
        let texture_bytes_over_upload_budget = texture_plan.stats().uploads.over_budget_bytes.get();
        let resident_texture_bytes = texture_plan.stats().resident_bytes;
        #[cfg(feature = "frame-stages")]
        let stage_start = self
            .stages
            .span_mut(RendererStage::Planning)
            .add_until_now(stage_start);

        let (applied_buffer_actions, buffer_result) = self.buffers.apply_actions(
            &self.gl,
            &buffer_plan,
            batch_frame.vertices(),
            batch_frame.indices(),
        );
        buffer_result?;
        #[cfg(feature = "frame-stages")]
        let stage_start = self
            .stages
            .span_mut(RendererStage::GeometryUpload)
            .add_until_now(stage_start);
        self.diagnostics.buffer_data_calls = self.buffers.diagnostics().buffer_data_calls;
        self.diagnostics.buffer_data_bytes = self.buffers.diagnostics().buffer_data_bytes;
        let public_buffer_uploads = applied_buffer_actions.get() as u32;

        // First: on core profiles this binds the owned VAO, which holds the
        // attribute-array enables that `bind_for_frame` sets.
        self.buffers.bind_for_draw(&self.gl);
        self.program
            .bind_for_frame(&self.gl, frame_target.logical_resolution().as_uvec2());
        // The offscreen image's edges are repeated as it is presented.
        let edges = EdgeRepeat::of_frame(fit.physical_output_size);
        let edges = match framebuffer_intent {
            FramebufferIntent::FrontendCurrentDrawable => edges.as_slice(),
            _ => &[],
        };
        let outcome = submit_commands(
            &self.gl,
            &mut self.program,
            &mut self.state,
            &mut self.textures,
            &self.buffers,
            submission_plan.commands(),
            &texture_plan,
            batch_frame,
            edges,
        );
        self.layer_cache.commit_uploaded();
        let applied_texture_actions = texture_plan.applied_prefix(outcome.applied_texture_actions);
        drop(texture_plan);
        // Whatever ran before a failure may still be on the GPU, so the
        // whole plan's textures are reported (ADR 0071).
        self.sampled_textures
            .extend(self.texture_scratch.sampled_texture_ids());
        self.texture_residency
            .commit_applied_texture_actions(&self.texture_scratch, applied_texture_actions);
        if outcome.full_frame_applied {
            self.texture_residency
                .commit_planned_frame(&self.texture_scratch);
            self.next_drawable_frame = self.next_drawable_frame.saturating_add(1);
        }
        self.texture_residency
            .discard_unapplied_texture_actions(&mut self.texture_scratch);
        #[cfg(feature = "frame-stages")]
        self.stages
            .span_mut(RendererStage::Submission)
            .add_until_now(stage_start);
        if let Some(error) = outcome.error {
            return Err(error);
        }

        self.diagnostics.draw_calls = outcome.draw_calls;
        self.diagnostics.texture_uploads = outcome.texture_uploads;
        self.diagnostics.texture_upload_bytes = outcome.texture_upload_bytes;
        self.diagnostics.texture_binds = outcome.texture_binds;
        self.diagnostics.sampler_changes = outcome.sampler_changes;
        self.diagnostics.state_commands = submission_plan.stats().state_commands;
        self.diagnostics.effective_state_changes = self.state.effective_change_count();
        self.diagnostics.attribute_pointer_applications = self.program.attribute_applications();

        Ok(map_render_stats(
            batch_stats,
            &outcome,
            public_buffer_uploads,
            deferred_texture_uploads,
            texture_bytes_over_upload_budget,
            resident_texture_bytes,
        ))
    }

    /// Read the current framebuffer into top-left-origin RGBA8 pixels.
    ///
    /// # Safety
    /// The creating context and requested readable framebuffer must be current.
    pub unsafe fn capture_rgba8(&self, size: UVec2) -> anyhow::Result<Vec<u8>> {
        capture::capture_rgba8(&self.gl, size)
    }

    /// Clear caches for a diagnostic reset in the same live context.
    /// This does not handle actual context loss; recreate the executor for that.
    ///
    /// # Safety
    /// The creating context must be alive and current on this thread.
    pub unsafe fn reset_cached_gpu_state(&mut self) {
        if let Some(presenter) = self.presenter.take() {
            presenter.delete_with_current_context(&self.gl);
        }
        self.textures.delete_all_with_current_context(&self.gl);
        self.texture_residency
            .forget_all_after_context_loss(&mut self.texture_scratch);
        // The textures made from now on are new objects no fence covers.
        self.fences.delete_all(&self.gl);
        self.gpu_context = next_gpu_context();
        self.buffers.forget_after_context_loss();
        self.state.invalidate();
        self.program.invalidate_attribute_cache();
        self.layer_cache.forget();
        self.clear_frame_scratch();
    }

    pub fn diagnostics(&self) -> GlDiagnostics {
        self.diagnostics
    }

    /// What the last `render` spent in each of its stages.
    #[cfg(feature = "frame-stages")]
    pub fn stages(&self) -> RendererStages {
        self.stages
    }

    fn clear_frame_scratch(&mut self) {
        self.texture_scratch.clear();
        self.submission_scratch.clear();
        self.layer_cache.release_snapshots();
    }

    fn reset_frame_diagnostics(&mut self) {
        self.buffers.reset_frame_diagnostics();
        self.textures.reset_frame_diagnostics();
        self.state.reset_frame_diagnostics();
        self.program.reset_frame_diagnostics();
        self.diagnostics = GlDiagnostics::default();
    }
}

impl GlowRenderer {
    /// Delete GPU objects before the frontend destroys the context.
    ///
    /// # Safety
    /// The creating context must be alive and current on this thread.
    pub unsafe fn delete_with_current_context(self) {
        drop(self.destroy_and_take_context());
    }

    /// Delete renderer objects and recover the dispatch context for rebuilding
    /// inside the same live frontend context. Does not reload GL procedures.
    ///
    /// # Safety
    /// The creating context must remain alive and current on this thread.
    pub unsafe fn destroy_and_take_context(mut self) -> glow::Context {
        if let Some(presenter) = self.presenter.take() {
            presenter.delete_with_current_context(&self.gl);
        }
        self.textures.delete_all_with_current_context(&self.gl);
        self.buffers.delete_with_current_context(&self.gl);
        self.program.delete_with_current_context(&self.gl);
        self.fences.delete_all(&self.gl);
        self.gl
    }

    /// Forget invalid GPU names after context loss, without any driver calls.
    pub fn abandon_after_context_loss(self) {
        drop(self);
    }
}

#[cfg(test)]
mod lifecycle_tests;
#[cfg(test)]
mod present_tests;

#[cfg(test)]
mod fit_tests {
    use super::fitted_viewport;
    use engine_core::{uvec2, ViewportConfig};

    #[test]
    fn a_shared_context_fills_an_output_rounded_from_the_logical_shape() {
        // 1000x700 within 512 on its longest side is 512x358.4, rounded.
        let viewport = ViewportConfig::letterbox(uvec2(1000, 700));
        let fit = fitted_viewport(viewport, true).fit_to_physical_output(uvec2(512, 358));
        assert_eq!(fit.content_origin_physical.to_array(), [0, 0]);
        assert_eq!(fit.content_size_physical, uvec2(512, 358));
        // Where the game's projection applies, the same output has a bar.
        let fit = fitted_viewport(viewport, false).fit_to_physical_output(uvec2(512, 358));
        assert_eq!(fit.content_size_physical, uvec2(511, 358));
    }
}
