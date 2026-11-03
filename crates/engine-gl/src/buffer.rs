//! Pure GPU geometry planning: which buffers each frame replaces.
//!
//! Hosts own the buffer objects. Each run of the frame's draw order keeps its
//! geometry in a slot of its own, a vertex and an index buffer, and a changed
//! run replaces that slot's whole store with `bufferData` (ADR 0052). Buffers
//! are never partly updated: on Mali-450 and Adreno 308 that costs time
//! proportional to the buffer's size, and a shared buffer would make every
//! change pay for all the geometry in it. Later frames draw the slot as is.
//! This module only turns a `BatchFrame`'s uploads into actions.

use crate::{BatchFrame, GlPlanError};

/// A pair of GPU buffers holding one run's geometry. Slots are reused, so a
/// slot's number means nothing beyond the frame's actions and draws.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GeometrySlot(u32);

impl GeometrySlot {
    pub const fn new(slot: u32) -> Self {
        Self(slot)
    }

    pub const fn get(self) -> u32 {
        self.0
    }
}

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

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BufferUsageBytes {
    pub vertex: GpuBufferByteCount,
    pub index: GpuBufferByteCount,
}

impl BufferUsageBytes {
    /// The bytes a frame sends: only runs that changed have geometry in it.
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BufferKind {
    Vertex,
    Index,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BufferAction {
    /// Replace the whole store of `slot`'s `kind` buffer with `bytes` of the
    /// frame's data from byte `offset`, creating the slot's buffers if needed.
    Replace {
        slot: GeometrySlot,
        kind: BufferKind,
        offset: GpuBufferByteCount,
        bytes: GpuBufferByteCount,
    },
    /// Delete the buffers of a slot no run uses any more. A slot the host has
    /// no buffers for, such as after a lost context, needs nothing.
    Release { slot: GeometrySlot },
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
    pub replace_actions: u32,
    pub release_actions: u32,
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

/// Plan a frame's buffer actions. Releases come first, so a slot released and
/// reused in one frame gets new buffers.
pub(crate) fn plan_buffer_actions_into(
    frame: &BatchFrame,
    actions: &mut Vec<BufferAction>,
) -> anyhow::Result<BufferUsageStats> {
    let mut stats = BufferUsageStats {
        used: BufferUsageBytes::from_batch_frame(frame),
        ..BufferUsageStats::default()
    };
    for &slot in &frame.uploads.releases {
        push_action(actions, BufferAction::Release { slot })?;
        stats.release_actions += 1;
    }
    for upload in &frame.uploads.runs {
        if let Some(range) = &upload.vertices {
            let (offset, bytes) = (byte_len::<f32>(range.start), byte_len::<f32>(range.len()));
            push_replace(actions, upload.slot, BufferKind::Vertex, offset, bytes)?;
            stats.replace_actions += 1;
        }
        if let Some(range) = &upload.indices {
            let (offset, bytes) = (byte_len::<u16>(range.start), byte_len::<u16>(range.len()));
            push_replace(actions, upload.slot, BufferKind::Index, offset, bytes)?;
            stats.replace_actions += 1;
        }
    }
    Ok(stats)
}

fn push_replace(
    actions: &mut Vec<BufferAction>,
    slot: GeometrySlot,
    kind: BufferKind,
    offset: u64,
    bytes: u64,
) -> anyhow::Result<()> {
    push_action(
        actions,
        BufferAction::Replace {
            slot,
            kind,
            offset: GpuBufferByteCount::new(offset),
            bytes: GpuBufferByteCount::new(bytes),
        },
    )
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
