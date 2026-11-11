//! Execute ordered shared plans and map driver diagnostics to public stats.
//! Draws whose texture upload the residency plan deferred (ADR 0020) are
//! skipped; every other draw is submitted in order. GPU resource allocation
//! and state translation stay in their sibling modules.
use crate::{buffers::GlBuffers, shader::ShaderPrograms, state::GlState, textures::GlTextures};
use engine_core::{RenderPrimitiveStats, RenderStats};
use engine_gl::{GeometrySlot, SubmissionCommand, TextureActionPlan};
use glow::HasContext;

#[derive(Default)]
pub(super) struct SubmitOutcome {
    pub(super) applied_texture_actions: usize,
    pub(super) full_frame_applied: bool,
    pub(super) draw_calls: u32,
    pub(super) texture_binds: u32,
    pub(super) texture_uploads: u32,
    pub(super) texture_upload_bytes: u64,
    pub(super) sampler_changes: u32,
    pub(super) error: Option<anyhow::Error>,
}

#[allow(clippy::too_many_arguments)]
pub(super) fn submit_commands(
    gl: &glow::Context,
    program: &mut ShaderPrograms,
    state: &mut GlState,
    textures: &mut GlTextures,
    buffers: &GlBuffers,
    commands: &[SubmissionCommand],
    texture_plan: &TextureActionPlan<'_>,
    batch_frame: &engine_gl::BatchFrame,
) -> SubmitOutcome {
    let texture_actions = texture_plan.actions();
    let mut next_texture_action = 0usize;
    let mut outcome = SubmitOutcome::default();
    let mut bound_slot: Option<GeometrySlot> = None;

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
                    Ok(true) => outcome.texture_binds += 1,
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

pub(super) fn map_render_stats(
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
