//! Native OpenGL renderer orchestration.
//!
//! This mirrors the wasm renderer phases while keeping desktop OpenGL handles
//! and `glow` calls inside `engine-native`.

use engine_core::{
    host::{extract_render_primitives_into, RenderPrimitiveScratch, RendererOutputContext},
    RenderPath, RenderPrimitiveStats, RenderStats, Renderer, RendererBackendCaps, UVec2,
};
use engine_gl::{
    BatchScratch, BufferCapacityState, DesktopGlProfile, DrawableFrameIndex, FramebufferIntent,
    GlCapabilities, GlFrameTarget, GlLimits, GlLogicalResolution, RenderPathStats, ScissorOrigin,
    SubmissionCommand, SubmissionPlanner, SubmissionScratch, TextureResidency,
    TextureResidencyPolicy, TextureResidencyScratch,
};
use glow::HasContext;

mod buffers;
mod context;
mod shader;
mod state;
mod textures;
mod upload;

use buffers::NativeGlBuffers;
pub(crate) use context::create_windowed_context;
pub(crate) use context::WindowedContext;
use shader::StandardProgram;
use state::NativeGlState;
use textures::NativeGlTextures;

const MAX_LOGICAL_VIEWPORT_SIDE: u32 = 16_384;

pub(crate) struct NativeGl {
    gl: glow::Context,
    program: StandardProgram,
    buffers: NativeGlBuffers,
    state: NativeGlState,
    textures: NativeGlTextures,
    primitive_scratch: RenderPrimitiveScratch,
    batch_planner: engine_gl::BatchPlanner,
    batch_scratch: BatchScratch,
    submission_planner: SubmissionPlanner,
    submission_scratch: SubmissionScratch,
    buffer_capacity: BufferCapacityState,
    texture_residency: TextureResidency,
    texture_policy: TextureResidencyPolicy,
    texture_scratch: TextureResidencyScratch,
    next_drawable_frame: u64,
    diagnostics: NativeGlDiagnostics,
    max_texture_size: u32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct NativeGlDiagnostics {
    pub(crate) draw_calls: u32,
    pub(crate) render_batches: u32,
    pub(crate) texture_uploads: u32,
    pub(crate) texture_upload_bytes: u64,
    pub(crate) buffer_data_calls: u32,
    pub(crate) buffer_sub_data_calls: u32,
    pub(crate) buffer_sub_data_bytes: u64,
    pub(crate) texture_binds: u32,
    pub(crate) sampler_changes: u32,
    pub(crate) state_commands: u32,
    pub(crate) effective_state_changes: u32,
    pub(crate) attribute_pointer_applications: u32,
}

impl NativeGl {
    pub(crate) fn new(gl: glow::Context) -> anyhow::Result<Self> {
        let max_texture_size =
            unsafe { gl.get_parameter_i32(glow::MAX_TEXTURE_SIZE).max(1) as u32 };
        let capabilities =
            GlCapabilities::desktop_gl(DesktopGlProfile::Compatibility, GlLimits::baseline_2d());
        let mut program = StandardProgram::new(&gl)?;
        let mut buffers = match NativeGlBuffers::new(&gl) {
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
        unsafe {
            gl.use_program(Some(program.program()));
            gl.disable(glow::SCISSOR_TEST);
        }
        Ok(Self {
            gl,
            program,
            buffers,
            state: NativeGlState::default(),
            textures: NativeGlTextures::default(),
            primitive_scratch: RenderPrimitiveScratch::new(),
            batch_planner,
            batch_scratch: BatchScratch::new(),
            submission_planner: SubmissionPlanner::new(),
            submission_scratch: SubmissionScratch::new(),
            buffer_capacity: BufferCapacityState::new(),
            texture_residency: TextureResidency::new(),
            texture_policy: TextureResidencyPolicy::default(),
            texture_scratch: TextureResidencyScratch::new(),
            next_drawable_frame: 0,
            diagnostics: NativeGlDiagnostics::default(),
            max_texture_size,
        })
    }

    pub(crate) fn backend_caps(&self) -> RendererBackendCaps {
        RendererBackendCaps {
            max_texture_size: UVec2::splat(self.max_texture_size),
            max_logical_viewport_size: UVec2::splat(MAX_LOGICAL_VIEWPORT_SIDE),
        }
    }

    pub(crate) fn render(
        &mut self,
        renderer: &mut Renderer,
        physical_output_size: UVec2,
    ) -> anyhow::Result<RenderStats> {
        let result = self.render_inner(renderer, physical_output_size);
        self.clear_frame_scratch();
        result
    }

    fn render_inner(
        &mut self,
        renderer: &mut Renderer,
        physical_output_size: UVec2,
    ) -> anyhow::Result<RenderStats> {
        self.reset_frame_diagnostics();
        let viewport = renderer.viewport();
        let fit = viewport.fit_to_physical_output(physical_output_size);
        let Some(frame_target) = GlFrameTarget::drawable(
            fit,
            GlLogicalResolution::from_uvec2(viewport.size),
            FramebufferIntent::UseCurrentDrawable,
            ScissorOrigin::UpperLeft,
        ) else {
            self.submission_planner
                .skip_surface_unavailable(&mut self.submission_scratch);
            self.texture_residency
                .skip_surface_unavailable(&mut self.texture_scratch);
            return Ok(RenderStats::default());
        };

        extract_render_primitives_into(
            renderer,
            RendererOutputContext::from_projection_fit(fit),
            &mut self.primitive_scratch,
        );
        let batch_frame = self
            .batch_planner
            .build_frame_into(self.primitive_scratch.as_slice(), &mut self.batch_scratch)?;
        let batch_stats = batch_frame.stats();
        self.diagnostics.render_batches = batch_stats.batches;

        let submission_plan = self.submission_planner.plan_frame_into(
            frame_target,
            renderer.clear_color().into(),
            batch_frame,
            &self.buffer_capacity,
            &mut self.submission_scratch,
        )?;
        let buffer_plan = submission_plan.buffer_upload_plan();
        let drawable_frame = DrawableFrameIndex::new(self.next_drawable_frame);
        let texture_plan = self
            .texture_residency
            .plan_submission_drawable_batches_into(
                drawable_frame,
                batch_frame.batches(),
                submission_plan.drawable_batches(),
                &self.texture_policy,
                &mut self.texture_scratch,
            )?;

        let (applied_buffer_actions, buffer_result) = self.buffers.apply_actions(
            &self.gl,
            &buffer_plan,
            batch_frame.vertices(),
            batch_frame.indices(),
        );
        self.buffer_capacity
            .commit_applied_buffer_actions(buffer_plan.actions(), applied_buffer_actions);
        buffer_result?;
        self.diagnostics.buffer_data_calls = self.buffers.diagnostics().buffer_data_calls;
        self.diagnostics.buffer_sub_data_calls = self.buffers.diagnostics().buffer_sub_data_calls;
        self.diagnostics.buffer_sub_data_bytes = self.buffers.diagnostics().buffer_sub_data_bytes;
        let public_buffer_uploads = applied_buffer_actions.get() as u32;

        self.program
            .bind_for_frame(&self.gl, frame_target.logical_resolution().as_uvec2());
        self.buffers.bind_for_draw(&self.gl);
        let outcome = submit_commands(
            &self.gl,
            &mut self.program,
            &mut self.state,
            &mut self.textures,
            submission_plan.commands(),
            texture_plan.actions(),
            batch_frame,
        );

        let applied_texture_actions = texture_plan.applied_prefix(outcome.applied_texture_actions);
        drop(texture_plan);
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
        self.diagnostics.texture_binds = outcome.texture_binds;
        self.diagnostics.sampler_changes = outcome.sampler_changes;
        self.diagnostics.state_commands = submission_plan.stats().state_commands;
        self.diagnostics.effective_state_changes = self.state.effective_change_count();
        self.diagnostics.attribute_pointer_applications = self.program.attribute_applications();

        Ok(map_render_stats(
            batch_stats,
            &outcome,
            public_buffer_uploads,
        ))
    }

    pub(crate) fn capture_rgba8(&self, size: UVec2) -> anyhow::Result<Vec<u8>> {
        let mut pixels = vec![0u8; checked_capture_rgba8_len(size)?];
        unsafe {
            self.gl.read_pixels(
                0,
                0,
                size.x as i32,
                size.y as i32,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelPackData::Slice(Some(&mut pixels)),
            );
            let error = self.gl.get_error();
            if error != glow::NO_ERROR {
                anyhow::bail!("native OpenGL capture read_pixels failed with error 0x{error:04x}");
            }
        }
        flip_rgba8_rows_to_top_left_origin(&mut pixels, size)?;
        Ok(pixels)
    }

    pub(crate) fn reset_cached_gpu_state(&mut self) {
        self.textures.delete_all_with_current_context(&self.gl);
        self.texture_residency
            .forget_all_after_context_loss(&mut self.texture_scratch);
        self.buffer_capacity.forget_after_context_loss();
        self.buffers.forget_after_context_loss();
        self.state.invalidate();
        self.program.invalidate_attribute_cache();
        self.clear_frame_scratch();
    }

    pub(crate) fn diagnostics(&self) -> NativeGlDiagnostics {
        self.diagnostics
    }

    fn clear_frame_scratch(&mut self) {
        self.texture_scratch.clear();
        self.submission_scratch.clear();
        self.batch_scratch.clear();
        self.primitive_scratch.clear();
    }

    fn reset_frame_diagnostics(&mut self) {
        self.buffers.reset_frame_diagnostics();
        self.textures.reset_frame_diagnostics();
        self.state.reset_frame_diagnostics();
        self.program.reset_frame_diagnostics();
        self.diagnostics = NativeGlDiagnostics::default();
    }
}

impl Drop for NativeGl {
    fn drop(&mut self) {
        self.textures.delete_all_with_current_context(&self.gl);
        self.buffers.delete_with_current_context(&self.gl);
        self.program.delete_with_current_context(&self.gl);
    }
}

#[derive(Default)]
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

fn submit_commands(
    gl: &glow::Context,
    program: &mut StandardProgram,
    state: &mut NativeGlState,
    textures: &mut NativeGlTextures,
    commands: &[SubmissionCommand],
    texture_actions: &[engine_gl::TextureAction],
    batch_frame: &engine_gl::BatchFrame,
) -> SubmitOutcome {
    let mut next_texture_action = 0usize;
    let mut outcome = SubmitOutcome::default();

    for command in commands {
        match *command {
            SubmissionCommand::State(command) => {
                if let Err(error) = state.apply(gl, program.uniforms(), command) {
                    outcome.applied_texture_actions = next_texture_action;
                    outcome.error = Some(error);
                    return outcome;
                }
            }
            SubmissionCommand::Draw(draw) => {
                let texture_outcome = match textures.apply_actions_until_ordinal(
                    gl,
                    texture_actions,
                    next_texture_action,
                    draw.draw_ordinal(),
                ) {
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

                let Some(batch) = batch_frame.batches().get(draw.batch_index().get()) else {
                    outcome.applied_texture_actions = next_texture_action;
                    outcome.error =
                        Some(anyhow::anyhow!("draw command referenced a missing batch"));
                    return outcome;
                };
                let key = engine_gl::ResidentTextureKey::new(batch.texture.identity());
                match textures.bind_for_draw(gl, key) {
                    Ok(true) => outcome.texture_binds += 1,
                    Ok(false) => {}
                    Err(error) => {
                        outcome.applied_texture_actions = next_texture_action;
                        outcome.error = Some(error);
                        return outcome;
                    }
                }
                if let Err(error) = program.apply_vertex_layout(gl, draw.vertex_base()) {
                    outcome.applied_texture_actions = next_texture_action;
                    outcome.error = Some(error);
                    return outcome;
                }
                unsafe {
                    gl.draw_elements(
                        glow::TRIANGLES,
                        draw.index_count().get() as i32,
                        glow::UNSIGNED_SHORT,
                        draw.index_offset().get() as i32,
                    );
                }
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
        buffer_uploads,
        uploaded_vertex_bytes: batch_stats.uploaded_vertex_bytes,
        path: match batch_stats.path {
            RenderPathStats::DynamicVertex => RenderPath::DynamicVertex,
        },
    }
}

fn checked_capture_rgba8_len(size: UVec2) -> anyhow::Result<usize> {
    (size.x as usize)
        .checked_mul(size.y as usize)
        .and_then(|pixels| pixels.checked_mul(4))
        .ok_or_else(|| {
            anyhow::anyhow!(
                "native OpenGL RGBA8 capture byte length overflowed for {}x{}",
                size.x,
                size.y
            )
        })
}

fn flip_rgba8_rows_to_top_left_origin(pixels: &mut [u8], size: UVec2) -> anyhow::Result<()> {
    let row_len = (size.x as usize)
        .checked_mul(4)
        .ok_or_else(|| anyhow::anyhow!("native OpenGL RGBA8 capture row length overflowed"))?;
    let expected_len = row_len
        .checked_mul(size.y as usize)
        .ok_or_else(|| anyhow::anyhow!("native OpenGL RGBA8 capture byte length overflowed"))?;
    if pixels.len() != expected_len {
        anyhow::bail!(
            "native OpenGL RGBA8 capture row flip got {} bytes, expected {}",
            pixels.len(),
            expected_len
        );
    }

    for top in 0..(size.y as usize / 2) {
        let bottom = size.y as usize - 1 - top;
        let top_offset = top * row_len;
        let bottom_offset = bottom * row_len;
        for byte in 0..row_len {
            pixels.swap(top_offset + byte, bottom_offset + byte);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capture_rgba8_byte_length_is_checked() {
        assert_eq!(
            checked_capture_rgba8_len(UVec2::new(320, 180)).unwrap(),
            230_400
        );

        let error = checked_capture_rgba8_len(UVec2::new(u32::MAX, u32::MAX))
            .expect_err("oversized capture dimensions should overflow");
        assert!(error.to_string().contains("overflowed"));
    }

    #[test]
    fn capture_rgba8_rows_are_flipped_to_top_left_origin() {
        let mut pixels = vec![1, 0, 0, 255, 2, 0, 0, 255, 3, 0, 0, 255, 4, 0, 0, 255];

        flip_rgba8_rows_to_top_left_origin(&mut pixels, UVec2::new(2, 2)).unwrap();

        assert_eq!(
            pixels,
            vec![3, 0, 0, 255, 4, 0, 0, 255, 1, 0, 0, 255, 2, 0, 0, 255,]
        );
    }

    #[test]
    fn capture_rgba8_row_flip_rejects_mismatched_buffers() {
        let mut pixels = vec![0; 12];
        let error = flip_rgba8_rows_to_top_left_origin(&mut pixels, UVec2::new(2, 2))
            .expect_err("mismatched capture buffers should fail");

        assert!(error.to_string().contains("row flip got 12 bytes"));
    }
}
