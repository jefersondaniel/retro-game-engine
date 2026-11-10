//! Retained submission command planning for OpenGL-family host renderers.
//!
//! `SubmissionPlanner` combines a drawable frame target, a `BatchFrame`, the
//! clear color (or none, to draw over the frame before), buffer capacity mirrors, and reusable scratch into a borrowed plan of
//! semantic target/state commands, buffer upload actions, drawable batch metadata,
//! and named-unit draw commands. The plan remains pure Rust; actual GL/WebGL/GLES
//! calls and resource handles stay in host crates.

use engine_core::{project_logical_clip_to_physical_scissor, ScissorProjectionInput};

use crate::buffer::{plan_buffer_actions_into, BufferAction, BufferUsageStats, GeometrySlot};
use crate::state::{
    gl_scissor_from_y_down, lower_blend, BlendCommand, ClearCommand, GlClearColor, GlScissorRect,
    GlViewport, LayerTransform, RepeatUniforms, ScissorCommand, SourceScale, StateCommand,
};
use crate::{
    Batch, BatchFrame, BufferUploadPlan, GlFrameTarget, GlPlanError, TextureUseOrdinal,
    FLOATS_PER_VERTEX,
};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct BatchIndex(usize);

impl BatchIndex {
    pub const fn new(index: usize) -> Self {
        Self(index)
    }

    pub const fn get(self) -> usize {
        self.0
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct IndexCount(u32);

impl IndexCount {
    pub const fn new(count: u32) -> Self {
        Self(count)
    }

    pub const fn get(self) -> u32 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct IndexBufferByteOffset(u64);

impl IndexBufferByteOffset {
    pub const fn new(bytes: u64) -> Self {
        Self(bytes)
    }

    pub const fn get(self) -> u64 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct VertexBase(u32);

impl VertexBase {
    pub const fn new(vertices: u32) -> Self {
        Self(vertices)
    }

    pub const fn get(self) -> u32 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct DrawOrdinal(u32);

impl DrawOrdinal {
    pub const fn new(index: u32) -> Self {
        Self(index)
    }

    pub const fn get(self) -> u32 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DrawableBatch {
    batch_index: BatchIndex,
    draw_ordinal: DrawOrdinal,
    texture_ordinal: TextureUseOrdinal,
}

impl DrawableBatch {
    pub(crate) const fn new(
        batch_index: BatchIndex,
        draw_ordinal: DrawOrdinal,
        texture_ordinal: TextureUseOrdinal,
    ) -> Self {
        Self {
            batch_index,
            draw_ordinal,
            texture_ordinal,
        }
    }

    pub const fn batch_index(self) -> BatchIndex {
        self.batch_index
    }

    pub const fn draw_ordinal(self) -> DrawOrdinal {
        self.draw_ordinal
    }

    pub const fn texture_ordinal(self) -> TextureUseOrdinal {
        self.texture_ordinal
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DrawCommand {
    batch_index: BatchIndex,
    draw_ordinal: DrawOrdinal,
    index_count: IndexCount,
    index_offset: IndexBufferByteOffset,
    geometry: GeometrySlot,
    vertex_base: VertexBase,
    scissor: GlScissorRect,
}

impl DrawCommand {
    pub const fn batch_index(self) -> BatchIndex {
        self.batch_index
    }

    pub const fn draw_ordinal(self) -> DrawOrdinal {
        self.draw_ordinal
    }

    pub const fn index_count(self) -> IndexCount {
        self.index_count
    }

    pub const fn index_offset(self) -> IndexBufferByteOffset {
        self.index_offset
    }

    /// The buffers `index_offset` and `vertex_base` refer to. Binding other
    /// buffers makes vertex attribute pointers stale.
    pub const fn geometry(self) -> GeometrySlot {
        self.geometry
    }

    pub const fn vertex_base(self) -> VertexBase {
        self.vertex_base
    }

    pub const fn scissor(self) -> GlScissorRect {
        self.scissor
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SubmissionCommand {
    State(StateCommand),
    Draw(DrawCommand),
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SubmissionStats {
    pub state_commands: u32,
    pub draw_commands: u32,
    pub drawable_batches: u32,
    pub culled_batches: u32,
    pub buffer_usage: BufferUsageStats,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SubmissionScratchCapacities {
    pub commands: usize,
    pub state_commands: usize,
    pub draw_commands: usize,
    pub drawable_batches: usize,
    pub buffer_actions: usize,
}

impl SubmissionScratchCapacities {
    pub const fn for_batches(batches: usize) -> Self {
        Self {
            commands: 5usize.saturating_add(batches.saturating_mul(7)),
            state_commands: 5usize.saturating_add(batches.saturating_mul(6)),
            draw_commands: batches,
            drawable_batches: batches,
            buffer_actions: 4,
        }
    }
}

#[derive(Debug, Default)]
pub struct SubmissionScratch {
    commands: Vec<SubmissionCommand>,
    state_commands: Vec<StateCommand>,
    draw_commands: Vec<DrawCommand>,
    drawable_batches: Vec<DrawableBatch>,
    buffer_actions: Vec<BufferAction>,
    stats: SubmissionStats,
}

impl SubmissionScratch {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_capacities(capacities: SubmissionScratchCapacities) -> anyhow::Result<Self> {
        let mut scratch = Self::new();
        scratch.reserve(capacities)?;
        Ok(scratch)
    }

    pub fn reserve(&mut self, capacities: SubmissionScratchCapacities) -> anyhow::Result<()> {
        reserve_vec(
            &mut self.commands,
            capacities.commands,
            "submission commands",
        )?;
        reserve_vec(
            &mut self.state_commands,
            capacities.state_commands,
            "state commands",
        )?;
        reserve_vec(
            &mut self.draw_commands,
            capacities.draw_commands,
            "draw commands",
        )?;
        reserve_vec(
            &mut self.drawable_batches,
            capacities.drawable_batches,
            "drawable batches",
        )?;
        reserve_vec(
            &mut self.buffer_actions,
            capacities.buffer_actions,
            "buffer actions",
        )?;
        Ok(())
    }

    pub fn clear(&mut self) {
        self.commands.clear();
        self.state_commands.clear();
        self.draw_commands.clear();
        self.drawable_batches.clear();
        self.buffer_actions.clear();
        self.stats = SubmissionStats::default();
    }

    pub fn release_capacity(&mut self) {
        self.commands = Vec::new();
        self.state_commands = Vec::new();
        self.draw_commands = Vec::new();
        self.drawable_batches = Vec::new();
        self.buffer_actions = Vec::new();
        self.stats = SubmissionStats::default();
    }

    pub fn capacities(&self) -> SubmissionScratchCapacities {
        SubmissionScratchCapacities {
            commands: self.commands.capacity(),
            state_commands: self.state_commands.capacity(),
            draw_commands: self.draw_commands.capacity(),
            drawable_batches: self.drawable_batches.capacity(),
            buffer_actions: self.buffer_actions.capacity(),
        }
    }
}

#[derive(Debug, Default)]
pub struct SubmissionPlanner;

impl SubmissionPlanner {
    pub const fn new() -> Self {
        Self
    }

    pub fn skip_surface_unavailable<'a>(
        &self,
        scratch: &'a mut SubmissionScratch,
    ) -> SubmissionPlan<'a> {
        scratch.clear();
        SubmissionPlan { scratch }
    }

    /// Plan a frame on `frame_target`. `clear` is the color the frame starts
    /// from, or `None` to draw over what the target already holds: only an
    /// offscreen image the host keeps holds the frame before (ADR 0060).
    pub fn plan_frame_into<'a>(
        &self,
        frame_target: GlFrameTarget,
        clear: Option<GlClearColor>,
        batch_frame: &BatchFrame,
        scratch: &'a mut SubmissionScratch,
    ) -> anyhow::Result<SubmissionPlan<'a>> {
        scratch.clear();
        if let Err(error) = plan_frame_inner(frame_target, clear, batch_frame, 0, scratch) {
            scratch.clear();
            return Err(error);
        }
        Ok(SubmissionPlan { scratch })
    }

    /// Plan a frame that leaves the target as it holds the last one
    /// (`Renderer::repeat_frame`, ADR 0060): no clear, and of `batch_frame`
    /// only its prewarm batches are drawn, whose zero-area quads draw nothing
    /// but still upload their textures, so a game waiting for uploads keeps
    /// progressing. Every frame builder marks where those start: the layer
    /// run cache and `BatchPlanner::build_frame_with_prewarm_into` keep them
    /// apart, and a frame from `BatchPlanner::build_frame_into` has none, so
    /// its repeat draws nothing.
    pub fn plan_repeat_frame_into<'a>(
        &self,
        frame_target: GlFrameTarget,
        batch_frame: &BatchFrame,
        scratch: &'a mut SubmissionScratch,
    ) -> anyhow::Result<SubmissionPlan<'a>> {
        scratch.clear();
        let first_drawn_batch = batch_frame.first_prewarm_batch;
        if let Err(error) =
            plan_frame_inner(frame_target, None, batch_frame, first_drawn_batch, scratch)
        {
            scratch.clear();
            return Err(error);
        }
        Ok(SubmissionPlan { scratch })
    }
}

#[derive(Debug)]
pub struct SubmissionPlan<'a> {
    scratch: &'a SubmissionScratch,
}

impl<'a> SubmissionPlan<'a> {
    pub fn commands(&self) -> &'a [SubmissionCommand] {
        &self.scratch.commands
    }

    pub fn state_commands(&self) -> &'a [StateCommand] {
        &self.scratch.state_commands
    }

    pub fn draw_commands(&self) -> &'a [DrawCommand] {
        &self.scratch.draw_commands
    }

    pub fn drawable_batches(&self) -> &'a [DrawableBatch] {
        &self.scratch.drawable_batches
    }

    pub fn buffer_upload_plan(&self) -> BufferUploadPlan<'a> {
        BufferUploadPlan::new(
            &self.scratch.buffer_actions,
            self.scratch.stats.buffer_usage,
        )
    }

    pub fn stats(&self) -> SubmissionStats {
        self.scratch.stats
    }
}

fn plan_frame_inner(
    frame_target: GlFrameTarget,
    clear: Option<GlClearColor>,
    batch_frame: &BatchFrame,
    first_drawn_batch: usize,
    scratch: &mut SubmissionScratch,
) -> anyhow::Result<()> {
    scratch.reserve(SubmissionScratchCapacities::for_batches(
        batch_frame.batches().len(),
    ))?;
    begin_frame(frame_target, clear, scratch)?;
    scratch.stats.buffer_usage =
        plan_buffer_actions_into(batch_frame, &mut scratch.buffer_actions)?;
    if frame_target.has_content() {
        plan_draws(
            frame_target,
            batch_frame.batches(),
            first_drawn_batch,
            scratch,
        )?;
    } else {
        scratch.stats.culled_batches = batch_frame.batches().len() as u32;
    }
    scratch.stats.state_commands = scratch.state_commands.len() as u32;
    scratch.stats.draw_commands = scratch.draw_commands.len() as u32;
    scratch.stats.drawable_batches = scratch.drawable_batches.len() as u32;
    Ok(())
}

fn begin_frame(
    target: GlFrameTarget,
    clear: Option<GlClearColor>,
    scratch: &mut SubmissionScratch,
) -> anyhow::Result<()> {
    push_state(
        scratch,
        StateCommand::BindFramebuffer(target.framebuffer_intent()),
    )?;
    push_state(scratch, StateCommand::Scissor(ScissorCommand::Disable))?;
    if let Some(color) = clear {
        push_state(scratch, StateCommand::ClearColor(color))?;
        push_state(
            scratch,
            StateCommand::Clear(ClearCommand::full_target(target)),
        )?;
    }
    push_state(
        scratch,
        StateCommand::Viewport(GlViewport::from_target_content(target)),
    )
}

fn plan_draws(
    target: GlFrameTarget,
    batches: &[Batch],
    first_drawn_batch: usize,
    scratch: &mut SubmissionScratch,
) -> anyhow::Result<()> {
    let mut current_blend: Option<BlendCommand> = None;
    let mut current_source_scale: Option<SourceScale> = None;
    let mut current_transform: Option<LayerTransform> = None;
    let mut current_color: Option<engine_core::LayerColor> = None;
    let mut current_scissor: Option<GlScissorRect> = None;
    let mut current_shader: Option<crate::ShaderVariant> = None;
    let mut current_repeat: Option<RepeatUniforms> = None;

    for (batch_index, batch) in batches.iter().enumerate() {
        if batch_index < first_drawn_batch {
            scratch.stats.culled_batches += 1;
            continue;
        }
        let Some(scissor) = drawable_scissor(target, batch) else {
            scratch.stats.culled_batches += 1;
            continue;
        };
        let draw_ordinal = DrawOrdinal::new(scratch.draw_commands.len() as u32);
        let texture_ordinal = TextureUseOrdinal::new(draw_ordinal.get());
        push_drawable_batch(
            scratch,
            DrawableBatch::new(BatchIndex::new(batch_index), draw_ordinal, texture_ordinal),
        )?;

        let blend = lower_blend(batch.key.state.blend);
        if current_blend != Some(blend) {
            push_state(scratch, StateCommand::Blend(blend))?;
            current_blend = Some(blend);
        }
        if current_source_scale != Some(blend.source_scale) {
            push_state(scratch, StateCommand::SourceScale(blend.source_scale))?;
            current_source_scale = Some(blend.source_scale);
        }
        if current_scissor != Some(scissor) {
            push_state(
                scratch,
                StateCommand::Scissor(ScissorCommand::Enable(scissor)),
            )?;
            current_scissor = Some(scissor);
        }
        let program = batch.program();
        if current_shader != Some(program) {
            push_state(scratch, StateCommand::Program(program))?;
            current_shader = Some(program);
        }
        let repeat = RepeatUniforms {
            rect: batch.repeat_rect,
            wrap: batch.key.wrap,
            seams: batch.repeat_seams,
        };
        if program.repeat && current_repeat != Some(repeat) {
            push_state(scratch, StateCommand::Repeat(repeat))?;
            current_repeat = Some(repeat);
        }
        if current_transform != Some(batch.transform) {
            push_state(scratch, StateCommand::LayerTransform(batch.transform))?;
            current_transform = Some(batch.transform);
        }
        if current_color != Some(batch.color) {
            push_state(scratch, StateCommand::LayerColor(batch.color))?;
            current_color = Some(batch.color);
        }

        let draw = DrawCommand {
            batch_index: BatchIndex::new(batch_index),
            draw_ordinal,
            index_count: IndexCount::new(batch.index_count as u32),
            index_offset: IndexBufferByteOffset::new(
                (batch.start_index as u64).saturating_mul(std::mem::size_of::<u16>() as u64),
            ),
            geometry: batch.geometry,
            vertex_base: VertexBase::new(batch.start_vertex as u32),
            scissor,
        };
        push_draw(scratch, draw)?;
    }
    Ok(())
}

fn drawable_scissor(target: GlFrameTarget, batch: &Batch) -> Option<GlScissorRect> {
    let y_down = match batch.key.state.clip {
        Some(logical_clip) => project_logical_clip_to_physical_scissor(ScissorProjectionInput {
            logical_clip,
            fit: target.projection_fit(),
            physical_output_size: target.physical_size().as_uvec2(),
        })?,
        None => target.content_rect().y_down(),
    };
    let scissor = gl_scissor_from_y_down(y_down, target);
    (!scissor.is_empty()).then_some(scissor)
}

fn push_state(scratch: &mut SubmissionScratch, command: StateCommand) -> anyhow::Result<()> {
    scratch
        .state_commands
        .try_reserve(1)
        .map_err(|_| GlPlanError::capacity("state commands"))?;
    scratch
        .commands
        .try_reserve(1)
        .map_err(|_| GlPlanError::capacity("submission commands"))?;
    scratch.state_commands.push(command);
    scratch.commands.push(SubmissionCommand::State(command));
    Ok(())
}

fn push_draw(scratch: &mut SubmissionScratch, command: DrawCommand) -> anyhow::Result<()> {
    scratch
        .draw_commands
        .try_reserve(1)
        .map_err(|_| GlPlanError::capacity("draw commands"))?;
    scratch
        .commands
        .try_reserve(1)
        .map_err(|_| GlPlanError::capacity("submission commands"))?;
    scratch.draw_commands.push(command);
    scratch.commands.push(SubmissionCommand::Draw(command));
    Ok(())
}

fn push_drawable_batch(
    scratch: &mut SubmissionScratch,
    batch: DrawableBatch,
) -> anyhow::Result<()> {
    scratch
        .drawable_batches
        .try_reserve(1)
        .map_err(|_| GlPlanError::capacity("drawable batches"))?;
    scratch.drawable_batches.push(batch);
    Ok(())
}

fn reserve_vec<T>(vec: &mut Vec<T>, desired: usize, what: &'static str) -> anyhow::Result<()> {
    let additional = if vec.capacity() >= desired {
        0
    } else {
        desired.saturating_sub(vec.len())
    };
    vec.try_reserve(additional)
        .map_err(|_| GlPlanError::capacity(what))?;
    Ok(())
}

#[allow(dead_code)]
const _: usize = FLOATS_PER_VERTEX;

#[cfg(test)]
mod tests;
