//! WebGL renderer orchestration for the browser host runner.
//!
//! `BrowserGl` owns wasm-local WebGL handles and interprets the pure planning
//! contracts from `engine-core` and `engine-gl`. The render path is intentionally
//! a phase coordinator: extract primitives into retained host scratch, build
//! shared batches/submission/texture plans, apply those plans to WebGL, and then
//! clear scratch before returning. Game-facing APIs never see this module.
//!
//! Real context loss is handled in `context_loss.rs`: while lost, no WebGL call
//! is made and frames skip rendering; on restore the program and buffers are
//! recreated here and textures re-upload through the shared residency plan.

use engine_core::{
    host::{begin_render_frame, RendererOutputContext, RunList},
    ClearMode, FrameImage, ProjectionFit, RenderPrimitiveStats, RenderStats, Renderer,
    RendererBackendCaps, UVec2,
};
use engine_gl::{
    DrawableFrameIndex, GlClearColor, LayerRunCache, RendererRunSource, SubmissionCommand,
    SubmissionPlanner, SubmissionScratch, TextureResidency, TextureResidencyPolicy,
    TextureResidencyScratch,
};
use web_sys::HtmlCanvasElement;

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

use crate::browser::CanvasOutputLimits;

/// The target of repeated frames drawn while the scene goes straight to the
/// canvas: their prewarm quads have no area, so one pixel is enough.
const REPEAT_TARGET_SIZE: UVec2 = UVec2::ONE;

mod buffers;
mod color_target;
mod context;
mod context_loss;
mod fences;
mod frame_target;
mod present;
mod shader;
mod state;
mod textures;
mod upload;

use buffers::WebGlBuffers;
use context::WebGlContext;
pub(crate) use context_loss::ContextTransition;
use context_loss::{ContextLossListeners, ContextLossTracker};
use shader::ShaderPrograms;
use state::WebGlState;
use textures::WebGlTextures;
use upload::GlErrorCode;

const MAX_LOGICAL_VIEWPORT_SIDE: u32 = 16_384;

pub(crate) struct BrowserGl {
    context: WebGlContext,
    context_loss_listeners: ContextLossListeners,
    context_loss: ContextLossTracker,
    program: ShaderPrograms,
    buffers: WebGlBuffers,
    state: WebGlState,
    textures: WebGlTextures,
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
    diagnostics: BrowserGlDiagnostics,
    /// The offscreen image and its present pass, made on first use: for the
    /// logical render resolutions, and while frames are not cleared (ADR
    /// 0040, ADR 0049, ADR 0060).
    presenter: Option<present::LogicalPresenter>,
    /// Where a repeated frame draws its prewarm quads while the scene goes
    /// straight to the canvas (`render_straight`), made on first use.
    repeat_target: Option<color_target::ColorTarget>,
    /// The backing-store size the last frame drawn onto the canvas was drawn
    /// at; `None` before the first and after a context loss. The browser keeps
    /// showing that frame until the canvas is drawn on or resized.
    canvas_frame_size: Option<UVec2>,
    /// Which submissions the GPU finished (ADR 0071), asked only where a
    /// placement may need it (ADR 0088).
    fences: fences::WebGlFences,
    /// The context engine-core's submission reports are for, and the serial
    /// of the last submission.
    gpu_context: u64,
    submission_serial: u64,
    /// The textures the last submission's draws may sample.
    sampled_textures: Vec<u64>,
}

/// Numbers the GPU contexts renderers report submissions for (ADR 0071): a
/// new one when the renderer is made and whenever its context comes back.
static NEXT_GPU_CONTEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

fn next_gpu_context() -> u64 {
    NEXT_GPU_CONTEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[allow(dead_code)]
pub(crate) struct BrowserGlDiagnostics {
    pub webgl_limit_queries: u32,
    pub effective_scissor_changes: u32,
    pub render_batches: u32,
    pub draw_calls: u32,
    pub texture_binds: u32,
    pub texture_uploads: u32,
    pub texture_upload_bytes: u64,
    pub planned_texture_uploads: u32,
    pub planned_texture_upload_bytes: u64,
    pub deferred_texture_uploads: u32,
    pub sampler_changes: u32,
    pub resident_textures: u32,
    pub buffer_data_calls: u32,
    pub buffer_data_bytes: u64,
    pub state_commands: u32,
    pub effective_state_changes: u32,
    pub attribute_pointer_applications: u32,
}

impl BrowserGl {
    pub(crate) fn new(canvas: &HtmlCanvasElement) -> anyhow::Result<Self> {
        let context = WebGlContext::acquire(canvas)?;
        let context_loss_listeners = ContextLossListeners::install(canvas)?;
        Self::new_from_context(context, context_loss_listeners)
    }

    fn new_from_context(
        context: WebGlContext,
        context_loss_listeners: ContextLossListeners,
    ) -> anyhow::Result<Self> {
        let capabilities = context.capabilities;
        let batch_planner = engine_gl::BatchPlanner::new(capabilities)?;
        let (program, buffers) = create_gpu_objects(&context.gl)?;
        let fences = fences::WebGlFences::new(context.gl2.clone());

        Ok(Self {
            context,
            context_loss_listeners,
            context_loss: ContextLossTracker::default(),
            program,
            buffers,
            state: WebGlState::default(),
            textures: WebGlTextures::default(),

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
            presenter: None,
            repeat_target: None,
            canvas_frame_size: None,
            fences,
            gpu_context: next_gpu_context(),
            submission_serial: 0,
            sampled_textures: Vec::new(),
            diagnostics: BrowserGlDiagnostics {
                webgl_limit_queries: 1,
                ..BrowserGlDiagnostics::default()
            },
        })
    }

    pub(crate) fn backend_caps(&self) -> RendererBackendCaps {
        RendererBackendCaps {
            max_texture_size: engine_core::uvec2(
                self.context.max_texture_size,
                self.context.max_texture_size,
            ),
            max_logical_viewport_size: engine_core::uvec2(
                MAX_LOGICAL_VIEWPORT_SIDE,
                MAX_LOGICAL_VIEWPORT_SIDE,
            ),
            uploads_textures: true,
            grey_textures: true,
        }
    }

    pub(crate) fn output_limits(&self) -> CanvasOutputLimits {
        self.context.output_limits
    }

    #[allow(dead_code)]
    pub(crate) fn diagnostics(&self) -> BrowserGlDiagnostics {
        self.diagnostics
    }

    /// Apply any context loss or restore since the last tick. Call once per
    /// tick before rendering. On `Restored`, the caller refreshes renderer caps
    /// and runs `Game::on_graphics_reset`.
    ///
    /// This is the tick's one `isContextLost()`: a call costs tens of
    /// microseconds on the slowest browsers. When it says lost, the tracker
    /// says so until a restore, so `poll_gpu_completion` and `render` read
    /// the tracker. Nothing between the poll and them calls WebGL but the
    /// fence query, so a loss they could see first is one that happens
    /// while the frame draws, which a draw can meet anyway: its calls do
    /// nothing, an error it returns is dropped (`render`), and the next
    /// poll abandons every handle.
    pub(crate) fn poll_context(&mut self) -> anyhow::Result<ContextTransition> {
        let events = self.context_loss_listeners.take_events();
        let transition = self
            .context_loss
            .observe(events, self.context.gl.is_context_lost());
        match transition {
            ContextTransition::None => {}
            ContextTransition::Lost => self.abandon_gpu_objects(),
            ContextTransition::Restored => {
                self.abandon_gpu_objects();
                if let Err(error) = self.rebuild_gpu_objects() {
                    if self.context.gl.is_context_lost() {
                        // Lost again before the rebuild finished; wait for the
                        // next restore event.
                        self.context_loss.mark_lost();
                        return Ok(ContextTransition::Lost);
                    }
                    return Err(error);
                }
            }
        }
        Ok(transition)
    }

    /// Tell engine-core which submissions the GPU finished, without waiting.
    /// The runtime calls it each tick before the game's frame, so images
    /// placed in that frame may go on pages the GPU no longer reads.
    pub(crate) fn poll_gpu_completion(&mut self, renderer: &mut Renderer) {
        if self.context_loss.is_lost() {
            return;
        }
        if let Some(finished_through) = self.fences.poll() {
            engine_core::host::record_gpu_completion(
                renderer,
                engine_core::GpuCompletion {
                    context: self.gpu_context,
                    finished_through,
                },
            );
        }
    }

    /// Report the submission `render` just made, and fence it when its frame
    /// placed texels or the quiet interval is up (`fences.rs`, ADR 0088).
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
        // Read after the render, which places the frame's glyphs.
        let placements = engine_core::host::texture_page_placements(renderer);
        self.fences
            .after_submission(self.submission_serial, placements);
    }

    /// An error a texture upload's check found that an earlier, unchecked
    /// call had left, once; the runtime reports it (ADR 0082).
    pub(crate) fn take_earlier_gl_error(&mut self) -> Option<GlErrorCode> {
        self.textures.take_earlier_error()
    }

    /// Whether the context is lost, asking the context itself. The tick's
    /// own steps after `poll_context` read `context_loss.is_lost()` instead:
    /// the poll asked `isContextLost()` that tick (see `poll_context`).
    pub(crate) fn is_context_lost(&self) -> bool {
        self.context_loss.is_lost() || self.context.gl.is_context_lost()
    }

    pub(crate) fn render(
        &mut self,
        renderer: &mut Renderer,
        physical_output_size: UVec2,
    ) -> anyhow::Result<RenderStats> {
        let repeat = engine_core::host::take_repeat_request(renderer);
        if self.context_loss.is_lost() {
            return Ok(self.skip_unavailable_surface());
        }
        // The game may change its texture budget between frames.
        self.texture_policy = TextureResidencyPolicy::from(renderer.texture_budget());
        let viewport = renderer.viewport();
        // The canvas keeps nothing between frames (`preserveDrawingBuffer`
        // is false), so frames that aren't cleared go through the image.
        let offscreen = viewport.offscreen_fit(
            renderer.render_resolution(),
            renderer.required_frame_image(),
            physical_output_size,
        );
        let output_fit = viewport.fit_to_physical_output(physical_output_size);
        let situation = FrameSituation {
            straight: offscreen.is_some_and(|image| {
                draws_straight_to_canvas(image, output_fit, renderer.required_frame_image())
            }),
            repeat,
            canvas_holds_last_frame: self.canvas_frame_size == Some(physical_output_size),
            image_holds_last_frame: offscreen.is_some_and(|image| {
                self.presenter.as_ref().is_some_and(|presenter| {
                    presenter.holds_last_frame_at(image.physical_output_size)
                })
            }),
        };
        let path = choose_frame_path(situation);
        let result = match (offscreen, path) {
            (Some(_), FramePath::KeepCanvas) => self.repeat_over_canvas(renderer, output_fit),
            (Some(_), FramePath::Straight) => self.render_straight(renderer, output_fit),
            (Some(image), FramePath::Offscreen) => {
                self.render_offscreen(renderer, image, physical_output_size, repeat)
            }
            (None, _) => {
                if let Some(presenter) = &mut self.presenter {
                    presenter.forget_last_frame();
                }
                let start = FrameStart::Clear(renderer.clear_color().into());
                let result = self.render_inner(renderer, output_fit, start);
                self.note_canvas_frame(&result, physical_output_size, true);
                result
            }
        };
        self.finish_submission(renderer);
        if offscreen.is_some() && path == FramePath::KeepCanvas {
            // Nothing presents a frame that leaves the canvas alone, so
            // nothing sends its commands on: its uploads and any fence just
            // inserted (ADR 0071) would wait in the command buffer. Chromium's
            // `flush` sends them without waiting for the GPU process and
            // doesn't mark the canvas changed (`WebGLRenderingContextBase::flush`
            // at 108.0.5359.128).
            self.context.gl.flush();
        }
        self.clear_frame_scratch();
        if let Ok(stats) = &result {
            renderer.record_render(stats);
        }
        match result {
            // A loss during the frame turns WebGL calls into no-ops and can
            // surface as a GL error. The next poll abandons the handles. The
            // renderer was not told, so it keeps reporting pending work.
            Err(_) if self.context.gl.is_context_lost() => Ok(RenderStats::default()),
            result => result,
        }
    }

    /// Render the scene into the offscreen image, then present it on the
    /// canvas. The image is kept between frames, so `ClearMode::Never` draws
    /// over the last one (ADR 0060).
    fn render_offscreen(
        &mut self,
        renderer: &mut Renderer,
        image: ProjectionFit,
        physical_output_size: UVec2,
        repeat: bool,
    ) -> anyhow::Result<RenderStats> {
        if physical_output_size.x == 0 || physical_output_size.y == 0 {
            return Ok(self.skip_unavailable_surface());
        }
        if self.presenter.is_none() {
            self.presenter = Some(present::LogicalPresenter::new(&self.context.gl)?);
        }
        let viewport = renderer.viewport();
        let color = renderer.clear_color();
        let presenter = self.presenter.as_mut().expect("presenter created above");
        let held = presenter.begin(&self.context.gl, image.physical_output_size, color)?;
        self.textures.invalidate_binding();
        self.state.invalidate();
        let start = match renderer.clear_mode() {
            // Only an image that holds the last frame can show it again,
            // whichever way frames start.
            _ if repeat && held => FrameStart::Repeat,
            ClearMode::Always => FrameStart::Clear(color.into()),
            ClearMode::Never => FrameStart::DrawOver,
        };
        let result = self.render_inner(renderer, image, start);
        self.program.unbind_attributes(&self.context.gl);
        let filter = renderer.present_filter();
        self.presenter
            .as_mut()
            .expect("presenter created above")
            .present(
                &self.context.gl,
                viewport.fit_to_physical_output(physical_output_size),
                [color.r, color.g, color.b, color.a],
                filter,
                renderer.present_color(),
            );
        // A tinted copy is not the frame as drawn: a repeat under the
        // identity must show the image again (ADR 0060).
        let as_drawn = renderer.present_color().is_identity();
        self.note_canvas_frame(&result, physical_output_size, as_drawn);
        // The present pass changed bindings these caches track.
        self.state.invalidate();
        self.textures.invalidate_binding();
        self.program.invalidate_attribute_cache();
        result
    }

    /// Draw the scene straight onto the canvas, where the offscreen image
    /// would only be copied 1:1 (`draws_straight_to_canvas`, ADR 0084).
    fn render_straight(
        &mut self,
        renderer: &mut Renderer,
        output_fit: ProjectionFit,
    ) -> anyhow::Result<RenderStats> {
        if let Some(presenter) = &mut self.presenter {
            presenter.forget_last_frame();
        }
        let start = FrameStart::Clear(renderer.clear_color().into());
        let result = self.render_inner(renderer, output_fit, start);
        self.note_canvas_frame(&result, output_fit.physical_output_size, true);
        result
    }

    /// Show the last frame again by leaving the canvas alone, which still
    /// shows it (`FramePath::KeepCanvas`, ADR 0084): Chromium marks a WebGL
    /// canvas changed only on a clear or a draw while no framebuffer is
    /// bound, and keeps showing the last frame until then. The frame's
    /// prewarm quads, which have no area but get their textures uploaded, go
    /// to a 1x1 target.
    fn repeat_over_canvas(
        &mut self,
        renderer: &mut Renderer,
        output_fit: ProjectionFit,
    ) -> anyhow::Result<RenderStats> {
        if self.repeat_target.is_none() {
            self.repeat_target = Some(color_target::ColorTarget::new(
                &self.context.gl,
                REPEAT_TARGET_SIZE,
            )?);
        }
        self.repeat_target
            .as_ref()
            .expect("repeat target created above")
            .bind(&self.context.gl);
        self.textures.invalidate_binding();
        self.state.invalidate();
        // The same fit as the frames drawn on the canvas, so text keeps its
        // output scale; the viewport is larger than the target, which only
        // clips, and the quads have no area.
        let result = self.render_inner(renderer, output_fit, FrameStart::Repeat);
        self.program.unbind_attributes(&self.context.gl);
        // Every path ends a frame with the canvas bound.
        self.context
            .gl
            .bind_framebuffer(web_sys::WebGlRenderingContext::FRAMEBUFFER, None);
        self.state.invalidate();
        self.textures.invalidate_binding();
        self.program.invalidate_attribute_cache();
        result
    }

    /// Remember whether the canvas now shows the frame as drawn: only after a
    /// frame drawn without error on a store of some size, and not through a
    /// present color.
    fn note_canvas_frame(
        &mut self,
        result: &anyhow::Result<RenderStats>,
        store: UVec2,
        as_drawn: bool,
    ) {
        let drawn = result.is_ok() && store.x > 0 && store.y > 0;
        self.canvas_frame_size = (drawn && as_drawn).then_some(store);
    }

    /// The canvas may no longer show the last frame (the page was hidden,
    /// its size or ratio changed, or the canvas's `image-rendering` did):
    /// the next frame is drawn even if it is a repeat.
    pub(crate) fn forget_canvas_frame(&mut self) {
        self.canvas_frame_size = None;
    }

    fn skip_unavailable_surface(&mut self) -> RenderStats {
        self.submission_planner
            .skip_surface_unavailable(&mut self.submission_scratch);
        self.texture_residency
            .skip_surface_unavailable(&mut self.texture_scratch);
        RenderStats::default()
    }

    /// Draw the frame into the bound framebuffer from `start`.
    fn render_inner(
        &mut self,
        renderer: &mut Renderer,
        fit: ProjectionFit,
        start: FrameStart,
    ) -> anyhow::Result<RenderStats> {
        self.reset_frame_diagnostics();
        let viewport = renderer.viewport();
        let Some(frame_target) = frame_target::drawable_frame_target(viewport, fit) else {
            return Ok(self.skip_unavailable_surface());
        };

        // Textures of unloaded images and destroyed atlases are deleted in
        // this frame's texture actions (ADR 0043).
        engine_core::host::take_released_textures(renderer, &mut self.released_textures);
        self.texture_residency
            .queue_released_textures(&self.released_textures);
        self.released_textures.clear();
        let context = RendererOutputContext::from_projection_fit(fit);
        begin_render_frame(renderer, context, &mut self.runs);
        let batch_frame = self.layer_cache.build_frame(
            &self.runs,
            &mut RendererRunSource::new(renderer, context),
            &self.batch_planner,
            &self.texture_residency,
        )?;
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
        let texture_plan_stats = texture_plan.stats();

        let (applied_buffer_actions, buffer_result) = self.buffers.apply_actions(
            &self.context.gl,
            &buffer_plan,
            batch_frame.vertices(),
            batch_frame.indices(),
        );
        buffer_result?;
        self.diagnostics.buffer_data_calls = self.buffers.diagnostics().buffer_data_calls;
        self.diagnostics.buffer_data_bytes = self.buffers.diagnostics().buffer_data_bytes;
        let public_buffer_uploads = applied_buffer_actions.get() as u32;

        self.program.bind_for_frame(
            &self.context.gl,
            frame_target.logical_resolution().as_uvec2(),
        );
        let outcome = submit_commands(
            &self.context.gl,
            &mut self.program,
            &mut self.state,
            &mut self.textures,
            &self.buffers,
            submission_plan.commands(),
            &texture_plan,
            batch_frame,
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
        if let Some(error) = outcome.error {
            return Err(error);
        }

        self.diagnostics.draw_calls = outcome.draw_calls;
        self.diagnostics.texture_uploads = outcome.texture_uploads;
        self.diagnostics.texture_upload_bytes = outcome.texture_upload_bytes;
        self.diagnostics.planned_texture_uploads = texture_plan_stats.uploads.planned_uploads;
        self.diagnostics.planned_texture_upload_bytes =
            texture_plan_stats.uploads.planned_upload_bytes.get();
        self.diagnostics.deferred_texture_uploads = texture_plan_stats.uploads.deferred_uploads;
        self.diagnostics.texture_binds = outcome.texture_binds;
        self.diagnostics.sampler_changes = outcome.sampler_changes;
        self.diagnostics.resident_textures = self.textures.len() as u32;
        self.diagnostics.state_commands = submission_plan.stats().state_commands;
        self.diagnostics.effective_state_changes = self.state.effective_change_count();
        self.diagnostics.effective_scissor_changes = self.state.scissor_change_count();
        self.diagnostics.attribute_pointer_applications = self.program.attribute_applications();

        Ok(map_render_stats(
            batch_stats,
            &outcome,
            public_buffer_uploads,
            texture_plan_stats.uploads.deferred_uploads,
            texture_plan_stats.uploads.over_budget_bytes.get(),
            texture_plan_stats.resident_bytes,
        ))
    }

    /// Diagnostic reset (`HostEffect::RequestGraphicsReset`) in a live context.
    /// Returns `false` when the context is lost; the restore path rebuilds then.
    pub(crate) fn reset_cached_gpu_state(&mut self) -> bool {
        if self.is_context_lost() {
            return false;
        }
        self.reset_after_diagnostic_request();
        true
    }

    fn reset_after_diagnostic_request(&mut self) {
        if let Some(presenter) = self.presenter.take() {
            presenter.delete_with_current_context(&self.context.gl);
        }
        if let Some(target) = self.repeat_target.take() {
            target.delete(&self.context.gl);
        }
        self.canvas_frame_size = None;
        self.textures
            .delete_all_with_current_context(&self.context.gl);
        self.texture_residency
            .forget_all_after_context_loss(&mut self.texture_scratch);
        self.state.invalidate();
        self.program.invalidate_attribute_cache();
        self.layer_cache.forget();
        self.clear_frame_scratch();
        self.context.refresh_limits();
        self.diagnostics.webgl_limit_queries += 1;
    }

    #[allow(dead_code)]
    fn delete_all_with_current_context(&mut self) -> anyhow::Result<()> {
        let plan = self
            .texture_residency
            .plan_destroy_with_context_into(&mut self.texture_scratch)?;
        let outcome = self
            .textures
            .apply_trailing_actions(&self.context.gl, plan.actions(), 0)?;
        let applied = plan.applied_prefix(outcome.applied_actions);
        drop(plan);
        self.texture_residency
            .commit_applied_texture_actions(&self.texture_scratch, applied);
        self.texture_residency
            .discard_unapplied_texture_actions(&mut self.texture_scratch);
        self.buffers.delete_with_current_context(&self.context.gl);
        self.layer_cache.forget();
        Ok(())
    }

    /// Forget every WebGL handle without calling the API: after a loss they
    /// belong to a dead context. Pure residency and capacity mirrors reset too,
    /// so the restore rebuild re-uploads with `ResetRebuild` reasons.
    fn abandon_gpu_objects(&mut self) {
        // Lost with the context; dropping releases the JS references only.
        self.presenter = None;
        self.repeat_target = None;
        self.canvas_frame_size = None;
        self.fences.forget_all();
        self.gpu_context = next_gpu_context();
        self.textures.forget_all_after_context_loss();
        self.texture_residency
            .forget_all_after_context_loss(&mut self.texture_scratch);
        self.buffers.forget_after_context_loss();
        self.state.invalidate();
        self.program.invalidate_attribute_cache();
        self.layer_cache.forget();
        self.clear_frame_scratch();
    }

    fn rebuild_gpu_objects(&mut self) -> anyhow::Result<()> {
        let (program, buffers) = create_gpu_objects(&self.context.gl)?;
        // The old program and buffers were abandoned with the lost context;
        // replacing them drops the stale JS references without delete calls.
        self.program = program;
        self.buffers = buffers;
        self.context.refresh_limits();
        self.diagnostics.webgl_limit_queries += 1;
        Ok(())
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
        self.diagnostics = BrowserGlDiagnostics {
            webgl_limit_queries: self.diagnostics.webgl_limit_queries,
            ..BrowserGlDiagnostics::default()
        };
    }
}

/// Create the standard program and geometry buffers, and set the baseline state
/// the frame loop assumes. Used at startup and after a context restore.
fn create_gpu_objects(
    gl: &web_sys::WebGlRenderingContext,
) -> anyhow::Result<(ShaderPrograms, WebGlBuffers)> {
    let program = ShaderPrograms::new(gl)?;
    let buffers = WebGlBuffers::new();
    gl.disable(web_sys::WebGlRenderingContext::SCISSOR_TEST);
    Ok((program, buffers))
}

impl Drop for BrowserGl {
    fn drop(&mut self) {
        if self.is_context_lost() {
            self.textures.forget_all_after_context_loss();
            return;
        }
        // Teardown must not allocate a residency plan or depend on a frame
        // completing. These maps contain only this renderer's GPU objects.
        self.textures
            .delete_all_with_current_context(&self.context.gl);
        self.buffers.delete_with_current_context(&self.context.gl);
        self.program.delete_with_current_context(&self.context.gl);
    }
}

#[derive(Debug, Default)]
struct SubmitOutcome {
    applied_texture_actions: usize,
    full_frame_applied: bool,
    draw_calls: u32,
    texture_binds: u32,
    texture_uploads: u32,
    texture_upload_bytes: u64,
    sampler_changes: u32,
    error: Option<anyhow::Error>,
}

#[allow(clippy::too_many_arguments)]
fn submit_commands(
    gl: &web_sys::WebGlRenderingContext,
    program: &mut ShaderPrograms,
    state: &mut WebGlState,
    textures: &mut WebGlTextures,
    buffers: &WebGlBuffers,
    commands: &[SubmissionCommand],
    texture_plan: &engine_gl::TextureActionPlan<'_>,
    batch_frame: &engine_gl::BatchFrame,
) -> SubmitOutcome {
    let texture_actions = texture_plan.actions();
    let mut next_texture_action = 0usize;
    let mut outcome = SubmitOutcome::default();
    let mut bound_slot: Option<engine_gl::GeometrySlot> = None;

    for command in commands {
        match *command {
            SubmissionCommand::State(command) => {
                if let Err(error) = state.apply(gl, program, command) {
                    outcome.applied_texture_actions = next_texture_action;
                    outcome.error = Some(error);
                    return outcome;
                }
            }
            SubmissionCommand::Draw(draw) => {
                let texture_outcome = textures.apply_actions_until_ordinal(
                    gl,
                    texture_actions,
                    next_texture_action,
                    draw.draw_ordinal(),
                );
                let texture_outcome = match texture_outcome {
                    Ok(outcome) => outcome,
                    Err(error) => {
                        outcome.applied_texture_actions = next_texture_action;
                        outcome.error = Some(error);
                        return outcome;
                    }
                };
                next_texture_action = texture_outcome.applied_actions;
                outcome.texture_uploads += texture_outcome.texture_uploads;
                outcome.texture_upload_bytes += texture_outcome.texture_upload_bytes;
                outcome.sampler_changes += texture_outcome.sampler_changes;
                if let Some(error) = texture_outcome.error {
                    outcome.applied_texture_actions = next_texture_action;
                    outcome.error = Some(error);
                    return outcome;
                }
                // ADR 0020: this draw's texture didn't fit the upload budget.
                if texture_plan.is_draw_deferred(draw.draw_ordinal()) {
                    continue;
                }

                let Some(batch) = batch_frame.batches().get(draw.batch_index().get()) else {
                    outcome.applied_texture_actions = next_texture_action;
                    outcome.error =
                        Some(anyhow::anyhow!("draw command referenced a missing batch"));
                    return outcome;
                };
                let key = engine_gl::ResidentTextureKey::new(batch.texture.identity());
                match textures.bind_for_draw(gl, key) {
                    Ok(true) => {
                        outcome.texture_binds += 1;
                    }
                    Ok(false) => {}
                    Err(error) => {
                        outcome.applied_texture_actions = next_texture_action;
                        outcome.error = Some(error);
                        return outcome;
                    }
                }
                if let Some(palette) = batch.texture.palette_identity() {
                    let key = engine_gl::ResidentTextureKey::new(palette);
                    match textures.bind_palette_for_draw(gl, key) {
                        Ok(true) => outcome.texture_binds += 1,
                        Ok(false) => {}
                        Err(error) => {
                            outcome.applied_texture_actions = next_texture_action;
                            outcome.error = Some(error);
                            return outcome;
                        }
                    }
                }
                if bound_slot != Some(draw.geometry()) {
                    if let Err(error) = buffers.bind_slot(gl, draw.geometry()) {
                        outcome.applied_texture_actions = next_texture_action;
                        outcome.error = Some(error);
                        return outcome;
                    }
                    // Attribute pointers refer to the buffer bound when set.
                    program.forget_vertex_base();
                    bound_slot = Some(draw.geometry());
                }
                if let Err(error) = program.apply_vertex_layout(gl, draw.vertex_base()) {
                    outcome.applied_texture_actions = next_texture_action;
                    outcome.error = Some(error);
                    return outcome;
                }
                gl.draw_elements_with_i32(
                    web_sys::WebGlRenderingContext::TRIANGLES,
                    draw.index_count().get() as i32,
                    web_sys::WebGlRenderingContext::UNSIGNED_SHORT,
                    draw.index_offset().get() as i32,
                );
                outcome.draw_calls += 1;
            }
        }
    }

    let trailing = match textures.apply_trailing_actions(gl, texture_actions, next_texture_action) {
        Ok(outcome) => outcome,
        Err(error) => {
            outcome.applied_texture_actions = next_texture_action;
            outcome.error = Some(error);
            return outcome;
        }
    };
    outcome.applied_texture_actions = trailing.applied_actions;
    outcome.texture_uploads += trailing.texture_uploads;
    outcome.texture_upload_bytes += trailing.texture_upload_bytes;
    outcome.sampler_changes += trailing.sampler_changes;
    if let Some(error) = trailing.error {
        outcome.error = Some(error);
        return outcome;
    }
    outcome.full_frame_applied = outcome.applied_texture_actions == texture_actions.len();
    outcome
}

/// Whether the offscreen pass would only copy the image 1:1 onto the canvas:
/// the image is the size the frame covers there, and no frame needs it kept
/// (`ClearMode::Never`, a present color, `FrameImage::Kept`). Then the scene
/// is drawn straight onto the canvas, with the same projection. The canvas's
/// store is capped at the logical size under the logical render resolutions
/// (`browser/output_cap.rs`), which makes this the usual case there.
fn draws_straight_to_canvas(
    image: ProjectionFit,
    output_fit: ProjectionFit,
    frame_image: FrameImage,
) -> bool {
    frame_image == FrameImage::WhenNeeded
        && image.physical_output_size == output_fit.content_size_physical
}

/// What decides how a frame is drawn, once there is an offscreen image for
/// it (`ViewportConfig::offscreen_fit` gave one).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct FrameSituation {
    /// The image would only be copied 1:1 (`draws_straight_to_canvas`).
    straight: bool,
    /// The game asked to show the last frame again (`Renderer::repeat_frame`).
    repeat: bool,
    /// The canvas still shows the last frame as drawn, at this store size.
    canvas_holds_last_frame: bool,
    /// The image holds the last frame, at the size this frame needs.
    image_holds_last_frame: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FramePath {
    /// Drawn straight onto the canvas.
    Straight,
    /// The canvas is left as it is; only prewarm quads are drawn, elsewhere.
    KeepCanvas,
    /// Drawn into the image, or the image is shown again, then copied onto
    /// the canvas.
    Offscreen,
}

/// A repeated frame shows the last frame again wherever something holds it
/// (ADR 0075, ADR 0084): the canvas, where the frame would go straight to
/// it; else the image, shown through the present pass; else the canvas
/// again, where the image is needed now but was not kept (a present color
/// or `ClearMode::Never` asked on a repeated frame waits until the repeats
/// end). With nothing holding it, the frame is drawn as usual.
fn choose_frame_path(situation: FrameSituation) -> FramePath {
    let drawn = if situation.straight {
        FramePath::Straight
    } else {
        FramePath::Offscreen
    };
    if !situation.repeat {
        return drawn;
    }
    if situation.straight && situation.canvas_holds_last_frame {
        FramePath::KeepCanvas
    } else if situation.image_holds_last_frame {
        FramePath::Offscreen
    } else if situation.canvas_holds_last_frame {
        FramePath::KeepCanvas
    } else {
        drawn
    }
}

fn map_render_stats(
    batch_stats: engine_gl::BatchStats,
    outcome: &SubmitOutcome,
    buffer_uploads: u32,
    deferred_texture_uploads: u32,
    texture_bytes_over_upload_budget: u64,
    resident_texture_bytes: u64,
) -> RenderStats {
    RenderStats {
        primitive_counts: RenderPrimitiveStats {
            quads: batch_stats.extracted_primitives.quads,
            meshes: batch_stats.extracted_primitives.meshes,
            total: batch_stats.extracted_primitives.total,
        },
        batches: batch_stats.batches,
        draw_calls: outcome.draw_calls,
        texture_uploads: outcome.texture_uploads,
        uploaded_texture_bytes: outcome.texture_upload_bytes,
        deferred_texture_uploads,
        texture_bytes_over_upload_budget,
        resident_texture_bytes,
        buffer_uploads,
        uploaded_vertex_bytes: batch_stats.uploaded_vertex_bytes,
        layers_reused: batch_stats.layers_reused,
        layers_rebuilt: batch_stats.layers_rebuilt,
        culled_items: batch_stats.culled_items,
    }
}

#[cfg(test)]
mod tests {
    use super::context::query_webgl_limits;
    use super::{
        choose_frame_path, draws_straight_to_canvas, map_render_stats, FramePath, FrameSituation,
        SubmitOutcome,
    };
    use engine_core::{uvec2, FrameImage, Projection, RenderResolution, UVec2, ViewportConfig};

    fn straight(output: UVec2, frame_image: FrameImage) -> bool {
        let viewport = ViewportConfig {
            size: uvec2(1280, 720),
            projection: Projection::Letterbox,
        };
        let image = viewport
            .offscreen_fit(RenderResolution::LogicalCapped, frame_image, output)
            .expect("the logical render resolutions always have an image");
        draws_straight_to_canvas(image, viewport.fit_to_physical_output(output), frame_image)
    }

    #[test]
    fn a_store_at_the_logical_size_is_drawn_straight() {
        assert!(straight(uvec2(1477, 720), FrameImage::WhenNeeded));
        // Smaller than the logical size: the image is the content's size.
        assert!(straight(uvec2(960, 457), FrameImage::WhenNeeded));
    }

    fn path(
        straight: bool,
        repeat: bool,
        canvas_holds_last_frame: bool,
        image_holds_last_frame: bool,
    ) -> FramePath {
        choose_frame_path(FrameSituation {
            straight,
            repeat,
            canvas_holds_last_frame,
            image_holds_last_frame,
        })
    }

    #[test]
    fn a_frame_that_is_not_repeated_is_drawn() {
        assert_eq!(path(true, false, true, true), FramePath::Straight);
        assert_eq!(path(false, false, true, true), FramePath::Offscreen);
    }

    #[test]
    fn a_repeated_straight_frame_leaves_a_canvas_that_shows_the_last_frame() {
        assert_eq!(path(true, true, true, false), FramePath::KeepCanvas);
        assert_eq!(path(true, true, true, true), FramePath::KeepCanvas);
    }

    #[test]
    fn a_repeat_after_a_present_color_shows_the_image_as_it_was_drawn() {
        // The canvas got a tinted copy, so it doesn't hold the frame as
        // drawn; the image does (ADR 0060).
        assert_eq!(path(true, true, false, true), FramePath::Offscreen);
    }

    #[test]
    fn a_repeat_that_needs_the_image_now_keeps_the_canvas_when_the_image_was_not_kept() {
        // Cleared frames went straight to the canvas, then a present color
        // or `ClearMode::Never` came with a repeat.
        assert_eq!(path(false, true, true, false), FramePath::KeepCanvas);
        assert_eq!(path(false, true, false, true), FramePath::Offscreen);
    }

    #[test]
    fn a_repeat_with_nothing_holding_the_last_frame_is_drawn_as_usual() {
        assert_eq!(path(true, true, false, false), FramePath::Straight);
        assert_eq!(path(false, true, false, false), FramePath::Offscreen);
    }

    #[test]
    fn a_larger_store_or_a_kept_image_goes_through_the_offscreen_pass() {
        assert!(!straight(uvec2(1920, 936), FrameImage::WhenNeeded));
        assert!(!straight(uvec2(1477, 720), FrameImage::Kept));
    }

    #[test]
    fn render_source_does_not_use_allocating_transitional_hot_path_helpers() {
        let source = include_str!("webgl.rs");
        let primitive_helper = concat!("render_primitives", "_for_host", "(");
        let batch_helper = concat!("build_render", "_batches", "(");
        let fallback_helper = concat!("GlCapabilities", "::fallback", "(");
        assert!(!source.contains(primitive_helper));
        assert!(!source.contains(batch_helper));
        assert!(!source.contains(fallback_helper));
    }

    #[test]
    fn webgl_limits_are_queried_through_context_module() {
        let _ = query_webgl_limits;
    }

    #[test]
    fn render_stats_mapping_uses_nested_primitive_counts() {
        let batch_stats = engine_gl::BatchStats {
            extracted_quads: 99,
            extracted_primitives: engine_gl::PrimitiveStats {
                quads: 3,
                meshes: 2,
                total: 5,
            },
            batches: 4,
            buffer_uploads: 1,
            uploaded_vertex_bytes: 256,
            ..engine_gl::BatchStats::default()
        };
        let outcome = SubmitOutcome {
            draw_calls: 4,
            texture_uploads: 2,
            texture_upload_bytes: 4_356,
            ..SubmitOutcome::default()
        };

        let stats = map_render_stats(batch_stats, &outcome, 2, 3, 512, 4096);

        assert_eq!(stats.primitive_counts.quads, 3);
        assert_eq!(stats.primitive_counts.meshes, 2);
        assert_eq!(stats.primitive_counts.total, 5);
        assert_eq!(
            stats.primitive_counts.total,
            stats.primitive_counts.quads + stats.primitive_counts.meshes
        );
        assert_eq!(stats.batches, 4);
        assert_eq!(stats.draw_calls, 4);
        assert_eq!(stats.texture_uploads, 2);
        assert_eq!(stats.uploaded_texture_bytes, 4_356);
        assert_eq!(stats.deferred_texture_uploads, 3);
        assert_eq!(stats.buffer_uploads, 2);
        assert_eq!(stats.uploaded_vertex_bytes, 256);
    }
}
