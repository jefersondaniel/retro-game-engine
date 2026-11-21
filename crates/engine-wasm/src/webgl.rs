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
    host::{begin_render_frame, RenderRun, RendererOutputContext},
    ClearMode, ProjectionFit, RenderPrimitiveStats, RenderStats, Renderer, RendererBackendCaps,
    UVec2,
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
    runs: Vec<RenderRun>,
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
    /// Which submissions the GPU finished (ADR 0071).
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
            runs: Vec::new(),
            layer_cache: LayerRunCache::new(),
            submission_planner: SubmissionPlanner::new(),
            submission_scratch: SubmissionScratch::new(),
            texture_residency: TextureResidency::new(),
            released_textures: Vec::new(),
            texture_policy: TextureResidencyPolicy::default(),
            texture_scratch: TextureResidencyScratch::new(),
            next_drawable_frame: 0,
            presenter: None,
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
        if self.is_context_lost() {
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
        self.fences.insert_after(self.submission_serial);
    }

    /// An error a texture upload's check found that an earlier, unchecked
    /// call had left, once; the runtime reports it (ADR 0082).
    pub(crate) fn take_earlier_gl_error(&mut self) -> Option<GlErrorCode> {
        self.textures.take_earlier_error()
    }

    pub(crate) fn is_context_lost(&self) -> bool {
        self.context_loss.is_lost() || self.context.gl.is_context_lost()
    }

    pub(crate) fn render(
        &mut self,
        renderer: &mut Renderer,
        physical_output_size: UVec2,
    ) -> anyhow::Result<RenderStats> {
        let repeat = engine_core::host::take_repeat_request(renderer);
        if self.is_context_lost() {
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
        let result = match offscreen {
            Some(image) => self.render_offscreen(renderer, image, physical_output_size, repeat),
            None => {
                if let Some(presenter) = &mut self.presenter {
                    presenter.forget_last_frame();
                }
                let fit = viewport.fit_to_physical_output(physical_output_size);
                let start = FrameStart::Clear(renderer.clear_color().into());
                self.render_inner(renderer, fit, start)
            }
        };
        self.finish_submission(renderer);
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
        // The present pass changed bindings these caches track.
        self.state.invalidate();
        self.textures.invalidate_binding();
        self.program.invalidate_attribute_cache();
        result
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
    use super::{map_render_stats, SubmitOutcome};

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
