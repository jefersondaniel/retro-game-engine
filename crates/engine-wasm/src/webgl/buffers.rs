//! WebGL geometry buffers, one vertex and index pair per slot.
//!
//! `engine-gl` plans which slots to replace or release (ADR 0052); this module
//! owns the WebGL buffer handles and applies those actions exactly as planned.
//! Uploads are not followed by `getError`, which waits for the GPU process
//! (`upload.rs`, ADR 0082): an action counts as applied once its calls are
//! made, and only a host-side error (no buffer handle, a range outside the
//! frame's data) stops the plan part way.
//! Typed-array views are created only in the immediate upload blocks and are
//! never stored or carried across errors, scratch clearing, or frame returns.

use engine_gl::{
    AppliedBufferActionPrefix, BufferAction, BufferKind, BufferUploadPlan, GeometrySlot,
};
use js_sys::{Float32Array, Uint16Array};
use web_sys::{WebGlBuffer, WebGlRenderingContext};

pub(super) struct WebGlBuffers {
    /// Each geometry slot's buffers, by slot number. Empty entries are slots
    /// the host never saw or has released.
    slots: Vec<Option<SlotBuffers>>,
    diagnostics: BufferDiagnostics,
}

struct SlotBuffers {
    vertex: WebGlBuffer,
    index: WebGlBuffer,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct BufferDiagnostics {
    pub(super) buffer_data_calls: u32,
    pub(super) buffer_data_bytes: u64,
}

/// A run's buffers are read by many draws and replaced from time to time.
const USAGE: u32 = WebGlRenderingContext::DYNAMIC_DRAW;

impl WebGlBuffers {
    pub(super) fn new() -> Self {
        Self {
            slots: Vec::new(),
            diagnostics: BufferDiagnostics::default(),
        }
    }

    /// Bind a slot's buffers for drawing. This makes attribute pointers stale:
    /// they refer to the vertex buffer bound when they were set.
    pub(super) fn bind_slot(
        &self,
        gl: &WebGlRenderingContext,
        slot: GeometrySlot,
    ) -> anyhow::Result<()> {
        let Some(Some(buffers)) = self.slots.get(slot.get() as usize) else {
            anyhow::bail!("draw referenced a geometry slot with no buffers");
        };
        gl.bind_buffer(WebGlRenderingContext::ARRAY_BUFFER, Some(&buffers.vertex));
        gl.bind_buffer(
            WebGlRenderingContext::ELEMENT_ARRAY_BUFFER,
            Some(&buffers.index),
        );
        Ok(())
    }

    pub(super) fn apply_actions(
        &mut self,
        gl: &WebGlRenderingContext,
        plan: &BufferUploadPlan<'_>,
        vertices: &[f32],
        indices: &[u16],
    ) -> (AppliedBufferActionPrefix, anyhow::Result<()>) {
        let (applied, result) =
            super::upload::apply_actions_until_error(plan.actions(), |action| {
                match *action {
                    BufferAction::Release { slot } => self.release(gl, slot),
                    BufferAction::Replace {
                        slot,
                        kind,
                        offset,
                        bytes,
                    } => {
                        let buffers = self.slot_buffers(gl, slot)?;
                        match kind {
                            BufferKind::Vertex => {
                                let from = offset.get() as usize / std::mem::size_of::<f32>();
                                let to = from + bytes.get() as usize / std::mem::size_of::<f32>();
                                let data = vertices.get(from..to).ok_or_else(|| {
                                    anyhow::anyhow!("vertex upload range exceeds the frame's data")
                                })?;
                                gl.bind_buffer(target(kind), Some(&buffers.vertex));
                                // SAFETY: nothing allocates while the view exists.
                                let view = unsafe { Float32Array::view(data) };
                                gl.buffer_data_with_array_buffer_view(target(kind), &view, USAGE);
                            }
                            BufferKind::Index => {
                                let from = offset.get() as usize / std::mem::size_of::<u16>();
                                let to = from + bytes.get() as usize / std::mem::size_of::<u16>();
                                let data = indices.get(from..to).ok_or_else(|| {
                                    anyhow::anyhow!("index upload range exceeds the frame's data")
                                })?;
                                gl.bind_buffer(target(kind), Some(&buffers.index));
                                // SAFETY: nothing allocates while the view exists.
                                let view = unsafe { Uint16Array::view(data) };
                                gl.buffer_data_with_array_buffer_view(target(kind), &view, USAGE);
                            }
                        }
                        self.diagnostics.buffer_data_calls += 1;
                        self.diagnostics.buffer_data_bytes += bytes.get();
                    }
                }
                Ok(())
            });
        (plan.applied_prefix(applied), result)
    }

    /// The slot's buffers, created on first use.
    fn slot_buffers(
        &mut self,
        gl: &WebGlRenderingContext,
        slot: GeometrySlot,
    ) -> anyhow::Result<&SlotBuffers> {
        let index = slot.get() as usize;
        if index >= self.slots.len() {
            self.slots.resize_with(index + 1, || None);
        }
        if self.slots[index].is_none() {
            let vertex = gl
                .create_buffer()
                .ok_or_else(|| anyhow::anyhow!("failed to create a vertex buffer"))?;
            let Some(index_buffer) = gl.create_buffer() else {
                gl.delete_buffer(Some(&vertex));
                anyhow::bail!("failed to create an index buffer");
            };
            self.slots[index] = Some(SlotBuffers {
                vertex,
                index: index_buffer,
            });
        }
        Ok(self.slots[index].as_ref().expect("just created"))
    }

    fn release(&mut self, gl: &WebGlRenderingContext, slot: GeometrySlot) {
        let Some(buffers) = self
            .slots
            .get_mut(slot.get() as usize)
            .and_then(Option::take)
        else {
            return;
        };
        gl.delete_buffer(Some(&buffers.vertex));
        gl.delete_buffer(Some(&buffers.index));
    }

    pub(super) fn delete_with_current_context(&mut self, gl: &WebGlRenderingContext) {
        for buffers in self.slots.drain(..).flatten() {
            gl.delete_buffer(Some(&buffers.vertex));
            gl.delete_buffer(Some(&buffers.index));
        }
        self.diagnostics = BufferDiagnostics::default();
    }

    /// Drop handles of a lost context without calling the API on them.
    pub(super) fn forget_after_context_loss(&mut self) {
        self.slots.clear();
        self.diagnostics = BufferDiagnostics::default();
    }

    pub(super) fn reset_frame_diagnostics(&mut self) {
        self.diagnostics = BufferDiagnostics::default();
    }

    pub(super) fn diagnostics(&self) -> BufferDiagnostics {
        self.diagnostics
    }
}

fn target(kind: BufferKind) -> u32 {
    match kind {
        BufferKind::Vertex => WebGlRenderingContext::ARRAY_BUFFER,
        BufferKind::Index => WebGlRenderingContext::ELEMENT_ARRAY_BUFFER,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buffer_targets_are_kind_specific() {
        assert_eq!(
            target(BufferKind::Vertex),
            WebGlRenderingContext::ARRAY_BUFFER
        );
        assert_eq!(
            target(BufferKind::Index),
            WebGlRenderingContext::ELEMENT_ARRAY_BUFFER
        );
    }
}
