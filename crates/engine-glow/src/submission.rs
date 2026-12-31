//! Execute ordered shared plans and map driver diagnostics to public stats.
//! Draws whose texture upload the residency plan deferred (ADR 0020) are
//! skipped; every other draw is submitted in order. GPU resource allocation
//! and state translation stay in their sibling modules.
use crate::{buffers::GlBuffers, shader::ShaderPrograms, state::GlState, textures::GlTextures};
use engine_core::{RenderPrimitiveStats, RenderStats};
use engine_gl::{
    DrawCommand, EdgeRepeat, GeometrySlot, ScissorCommand, StateCommand, SubmissionCommand,
    TextureActionPlan,
};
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

/// Runs `commands`, then draws the frame again past each of `edges`.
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
    edges: &[EdgeRepeat],
) -> SubmitOutcome {
    let texture_actions = texture_plan.actions();
    let mut next_texture_action = 0usize;
    let mut outcome = SubmitOutcome::default();
    let mut draws = Draws {
        gl,
        buffers,
        batch_frame,
        bound_slot: None,
    };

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

                match draws.draw(program, textures, draw) {
                    Ok(binds) => outcome.texture_binds += binds,
                    Err(error) => {
                        outcome.applied_texture_actions = next_texture_action;
                        outcome.error = Some(error);
                        return outcome;
                    }
                }
                outcome.draw_calls += 1;
            }
        }
    }

    // Before the trailing actions, which may delete textures.
    for edge in edges {
        match repeat_edge(
            program,
            state,
            textures,
            commands,
            texture_plan,
            *edge,
            &mut draws,
        ) {
            Ok(repeated) => {
                outcome.draw_calls += repeated.draw_calls;
                outcome.texture_binds += repeated.texture_binds;
            }
            Err(error) => {
                outcome.applied_texture_actions = next_texture_action;
                outcome.error = Some(error);
                return outcome;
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

/// What a frame's draws read, and the geometry bound for the last of them.
struct Draws<'a> {
    gl: &'a glow::Context,
    buffers: &'a GlBuffers,
    batch_frame: &'a engine_gl::BatchFrame,
    bound_slot: Option<GeometrySlot>,
}

impl Draws<'_> {
    /// Draws a batch whose textures are on the GPU, with the state set
    /// before. Gives how many textures it bound.
    fn draw(
        &mut self,
        program: &mut ShaderPrograms,
        textures: &mut GlTextures,
        draw: DrawCommand,
    ) -> anyhow::Result<u32> {
        let gl = self.gl;
        let batch = self
            .batch_frame
            .batches()
            .get(draw.batch_index().get())
            .ok_or_else(|| anyhow::anyhow!("draw command referenced a missing batch"))?;
        let mut binds = 0;
        let key = engine_gl::ResidentTextureKey::new(batch.texture.identity());
        binds += u32::from(textures.bind_for_draw(gl, key)?);
        if let Some(palette) = batch.texture.palette_identity() {
            let key = engine_gl::ResidentTextureKey::new(palette);
            binds += u32::from(textures.bind_palette_for_draw(gl, key)?);
        }
        if self.bound_slot != Some(draw.geometry()) {
            self.buffers.bind_slot(gl, draw.geometry())?;
            // Attribute pointers refer to the buffer bound when set.
            program.forget_vertex_base();
            self.bound_slot = Some(draw.geometry());
        }
        program.apply_vertex_layout(gl, draw.vertex_base())?;
        unsafe {
            gl.draw_elements(
                glow::TRIANGLES,
                draw.index_count().get() as i32,
                glow::UNSIGNED_SHORT,
                draw.index_offset().get() as i32,
            );
        }
        Ok(binds)
    }
}

#[derive(Default)]
struct RepeatedDraws {
    draw_calls: u32,
    texture_binds: u32,
}

/// Draws a frame just drawn again past one of its edges, over the clear
/// color its clear left there. Draws whose clip stays off the edge are left
/// out.
fn repeat_edge(
    program: &mut ShaderPrograms,
    state: &mut GlState,
    textures: &mut GlTextures,
    commands: &[SubmissionCommand],
    texture_plan: &TextureActionPlan<'_>,
    edge: EdgeRepeat,
    draws: &mut Draws<'_>,
) -> anyhow::Result<RepeatedDraws> {
    let mut repeated = RepeatedDraws::default();
    let mut reaches_edge = true;
    for command in commands {
        match *command {
            SubmissionCommand::State(command) => {
                let command = match command {
                    StateCommand::BindFramebuffer(_)
                    | StateCommand::ClearColor(_)
                    | StateCommand::Clear(_) => continue,
                    StateCommand::Viewport(viewport) => {
                        StateCommand::Viewport(edge.viewport(viewport))
                    }
                    StateCommand::Scissor(scissor) => {
                        let reached = match scissor {
                            ScissorCommand::Disable => Some(edge.strip()),
                            ScissorCommand::Enable(rect) => edge.scissor(rect),
                        };
                        reaches_edge = reached.is_some();
                        let Some(rect) = reached else { continue };
                        StateCommand::Scissor(ScissorCommand::Enable(rect))
                    }
                    other => other,
                };
                state.apply(draws.gl, program, command)?;
            }
            SubmissionCommand::Draw(draw) => {
                if !reaches_edge || texture_plan.is_draw_deferred(draw.draw_ordinal()) {
                    continue;
                }
                repeated.texture_binds += draws.draw(program, textures, draw)?;
                repeated.draw_calls += 1;
            }
        }
    }
    Ok(repeated)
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
