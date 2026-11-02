//! Pure dynamic vertex/index buffer upload planning.
//!
//! OpenGL-family hosts own actual buffer objects. This module only mirrors known
//! byte capacities, plans grow/subdata actions for a `BatchFrame`, and commits
//! capacity metadata after hosts report which grow actions succeeded. It does not
//! implement budgets, chunking, ring buffers, fences, map-buffer/orphaning, or
//! backend handle lifecycle.

use crate::{BatchFrame, GlPlanError};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GpuBufferByteCount(u64);

impl GpuBufferByteCount {
    pub const fn new(bytes: u64) -> Self {
        Self(bytes)
    }

    pub const fn get(self) -> u64 {
        self.0
    }

    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GpuBufferByteCapacity(u64);

impl GpuBufferByteCapacity {
    pub const fn new(bytes: u64) -> Self {
        Self(bytes)
    }

    pub const fn get(self) -> u64 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BufferUsageBytes {
    pub vertex: GpuBufferByteCount,
    pub index: GpuBufferByteCount,
}

impl BufferUsageBytes {
    pub fn from_batch_frame(frame: &BatchFrame) -> Self {
        Self {
            vertex: GpuBufferByteCount::new(byte_len::<f32>(frame.vertices().len())),
            index: GpuBufferByteCount::new(byte_len::<u16>(frame.indices().len())),
        }
    }

    pub const fn is_empty(self) -> bool {
        self.vertex.is_empty() && self.index.is_empty()
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BufferCapacityState {
    vertex: GpuBufferByteCapacity,
    index: GpuBufferByteCapacity,
}

impl BufferCapacityState {
    pub const fn new() -> Self {
        Self {
            vertex: GpuBufferByteCapacity::new(0),
            index: GpuBufferByteCapacity::new(0),
        }
    }

    pub const fn vertex_capacity(self) -> GpuBufferByteCapacity {
        self.vertex
    }

    pub const fn index_capacity(self) -> GpuBufferByteCapacity {
        self.index
    }

    pub fn forget_after_context_loss(&mut self) {
        *self = Self::new();
    }

    pub fn clear_after_valid_context_destroy(&mut self) {
        *self = Self::new();
    }

    pub fn commit_applied_buffer_actions(
        &mut self,
        actions: &[BufferAction],
        applied: AppliedBufferActionPrefix,
    ) {
        for action in actions.iter().take(applied.get().min(actions.len())) {
            match *action {
                BufferAction::Grow {
                    kind: BufferKind::Vertex,
                    new_capacity,
                    ..
                } => self.vertex = self.vertex.max(new_capacity),
                BufferAction::Grow {
                    kind: BufferKind::Index,
                    new_capacity,
                    ..
                } => self.index = self.index.max(new_capacity),
                BufferAction::UploadSubData { .. } => {}
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BufferKind {
    Vertex,
    Index,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BufferAction {
    Grow {
        kind: BufferKind,
        used: GpuBufferByteCount,
        previous_capacity: GpuBufferByteCapacity,
        new_capacity: GpuBufferByteCapacity,
    },
    /// Upload `bytes` of the frame's data starting at byte `offset`; the
    /// buffer already holds the data before it from an earlier frame.
    UploadSubData {
        kind: BufferKind,
        offset: GpuBufferByteCount,
        bytes: GpuBufferByteCount,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AppliedBufferActionPrefix(usize);

impl AppliedBufferActionPrefix {
    pub const fn none() -> Self {
        Self(0)
    }

    const fn new(actions: usize) -> Self {
        Self(actions)
    }

    pub const fn get(self) -> usize {
        self.0
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BufferUsageStats {
    pub used: BufferUsageBytes,
    pub retained_capacity: BufferCapacityState,
    pub grow_actions: u32,
    pub subdata_actions: u32,
}

#[derive(Debug)]
pub struct BufferUploadPlan<'a> {
    actions: &'a [BufferAction],
    stats: BufferUsageStats,
}

impl<'a> BufferUploadPlan<'a> {
    pub(crate) const fn new(actions: &'a [BufferAction], stats: BufferUsageStats) -> Self {
        Self { actions, stats }
    }

    pub fn actions(&self) -> &'a [BufferAction] {
        self.actions
    }

    pub const fn stats(&self) -> BufferUsageStats {
        self.stats
    }

    pub fn applied_prefix(&self, actions: usize) -> AppliedBufferActionPrefix {
        AppliedBufferActionPrefix::new(actions.min(self.actions.len()))
    }

    pub fn all_actions_applied(&self) -> AppliedBufferActionPrefix {
        AppliedBufferActionPrefix::new(self.actions.len())
    }
}

/// Plan grow and upload actions for a frame whose data before `upload_from`
/// (vertex floats, indices) is already in the buffers. Growing a buffer
/// discards its contents, so a grown buffer uploads everything.
pub(crate) fn plan_buffer_uploads_into(
    usage: BufferUsageBytes,
    upload_from: (usize, usize),
    capacities: &BufferCapacityState,
    actions: &mut Vec<BufferAction>,
) -> anyhow::Result<BufferUsageStats> {
    let start_len = actions.len();
    let vertex_grows = plan_grow(BufferKind::Vertex, usage.vertex, capacities.vertex, actions)?;
    let index_grows = plan_grow(BufferKind::Index, usage.index, capacities.index, actions)?;
    let vertex_from = if vertex_grows {
        0
    } else {
        byte_len::<f32>(upload_from.0)
    };
    let index_from = if index_grows {
        0
    } else {
        byte_len::<u16>(upload_from.1)
    };
    plan_upload(BufferKind::Vertex, vertex_from, usage.vertex, actions)?;
    plan_upload(BufferKind::Index, index_from, usage.index, actions)?;
    let planned = &actions[start_len..];
    Ok(BufferUsageStats {
        used: usage,
        retained_capacity: *capacities,
        grow_actions: planned
            .iter()
            .filter(|action| matches!(action, BufferAction::Grow { .. }))
            .count() as u32,
        subdata_actions: planned
            .iter()
            .filter(|action| matches!(action, BufferAction::UploadSubData { .. }))
            .count() as u32,
    })
}

/// Returns whether the buffer grows.
fn plan_grow(
    kind: BufferKind,
    used: GpuBufferByteCount,
    previous: GpuBufferByteCapacity,
    actions: &mut Vec<BufferAction>,
) -> anyhow::Result<bool> {
    if used.is_empty() || used.get() <= previous.get() {
        return Ok(false);
    }
    push_action(
        actions,
        BufferAction::Grow {
            kind,
            used,
            previous_capacity: previous,
            new_capacity: grow_capacity(previous, used),
        },
    )?;
    Ok(true)
}

fn plan_upload(
    kind: BufferKind,
    from: u64,
    used: GpuBufferByteCount,
    actions: &mut Vec<BufferAction>,
) -> anyhow::Result<()> {
    if used.get() <= from {
        return Ok(());
    }
    push_action(
        actions,
        BufferAction::UploadSubData {
            kind,
            offset: GpuBufferByteCount::new(from),
            bytes: GpuBufferByteCount::new(used.get() - from),
        },
    )
}

fn grow_capacity(
    previous: GpuBufferByteCapacity,
    used: GpuBufferByteCount,
) -> GpuBufferByteCapacity {
    GpuBufferByteCapacity::new(used.get().max(previous.get().saturating_mul(2)))
}

fn push_action(actions: &mut Vec<BufferAction>, action: BufferAction) -> anyhow::Result<()> {
    actions
        .try_reserve(1)
        .map_err(|_| GlPlanError::capacity("buffer actions"))?;
    actions.push(action);
    Ok(())
}

fn byte_len<T>(len: usize) -> u64 {
    (len as u64).saturating_mul(std::mem::size_of::<T>() as u64)
}
