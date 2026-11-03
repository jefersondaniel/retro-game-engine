//! Shared OpenGL/GLES geometry buffers, one vertex and index pair per slot.
//!
//! `engine-gl` plans which slots to replace or release (ADR 0052); this module
//! owns the buffer objects and applies those actions. On desktop core profiles
//! the element-buffer binding and attribute pointers live in a vertex array
//! object and there is no default one, so `GlBuffers` owns a VAO there. Other
//! profiles keep using the default VAO, which the GLES2/WebGL1 baseline requires.

use engine_gl::{
    AppliedBufferActionPrefix, BufferAction, BufferKind, BufferUploadPlan, GeometrySlot,
};
use glow::HasContext;

pub(super) struct GlBuffers {
    /// Each geometry slot's vertex and index buffers, by slot number. Empty
    /// entries are slots the host never saw or has released.
    slots: Vec<Option<SlotBuffers>>,
    vertex_array: Option<glow::NativeVertexArray>,
    diagnostics: BufferDiagnostics,
}

#[derive(Clone, Copy)]
struct SlotBuffers {
    vertex: glow::NativeBuffer,
    index: glow::NativeBuffer,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct BufferDiagnostics {
    pub(super) buffer_data_calls: u32,
    pub(super) buffer_data_bytes: u64,
}

impl GlBuffers {
    pub(super) fn new(gl: &glow::Context, owned_vertex_array: bool) -> anyhow::Result<Self> {
        let vertex_array = if owned_vertex_array {
            Some(unsafe { gl.create_vertex_array() }.map_err(anyhow::Error::msg)?)
        } else {
            None
        };
        Ok(Self {
            slots: Vec::new(),
            vertex_array,
            diagnostics: BufferDiagnostics::default(),
        })
    }

    /// Bind what the frame's vertex attribute state belongs to. Which buffers
    /// are bound changes with each draw's slot (`bind_slot`).
    pub(super) fn bind_for_draw(&self, gl: &glow::Context) {
        unsafe {
            if let Some(vertex_array) = self.vertex_array {
                gl.bind_vertex_array(Some(vertex_array));
            }
        }
    }

    /// Bind a slot's buffers for drawing. This makes attribute pointers stale:
    /// they refer to the vertex buffer bound when they were set.
    pub(super) fn bind_slot(&self, gl: &glow::Context, slot: GeometrySlot) -> anyhow::Result<()> {
        let buffers = self
            .slots
            .get(slot.get() as usize)
            .copied()
            .flatten()
            .ok_or_else(|| anyhow::anyhow!("draw referenced a geometry slot with no buffers"))?;
        unsafe {
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(buffers.vertex));
            gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(buffers.index));
        }
        Ok(())
    }

    pub(super) fn apply_actions(
        &mut self,
        gl: &glow::Context,
        plan: &BufferUploadPlan<'_>,
        vertices: &[f32],
        indices: &[u16],
    ) -> (AppliedBufferActionPrefix, anyhow::Result<()>) {
        self.bind_for_draw(gl);
        let (applied, result) = super::upload::apply_checked_actions(plan.actions(), |action| {
            match *action {
                BufferAction::Release { slot } => self.release(gl, slot),
                BufferAction::Replace {
                    slot,
                    kind,
                    offset,
                    bytes,
                } => {
                    let buffers = self.slot_buffers(gl, slot)?;
                    let data = unsafe {
                        match kind {
                            BufferKind::Vertex => std::slice::from_raw_parts(
                                vertices.as_ptr().cast::<u8>(),
                                std::mem::size_of_val(vertices),
                            ),
                            BufferKind::Index => std::slice::from_raw_parts(
                                indices.as_ptr().cast::<u8>(),
                                std::mem::size_of_val(indices),
                            ),
                        }
                    };
                    let start = usize::try_from(offset.get())?;
                    let end = start + usize::try_from(bytes.get())?;
                    let data = data.get(start..end).ok_or_else(|| {
                        anyhow::anyhow!("buffer upload range exceeds the frame's data")
                    })?;
                    let buffer = match kind {
                        BufferKind::Vertex => buffers.vertex,
                        BufferKind::Index => buffers.index,
                    };
                    // Replacing the whole store is what stays cheap on the
                    // low-end GPUs we measured; a partial update of a buffer in
                    // use can cost time proportional to its size (ADR 0052).
                    unsafe {
                        gl.bind_buffer(target(kind), Some(buffer));
                        gl.buffer_data_u8_slice(target(kind), data, USAGE);
                    }
                    self.diagnostics.buffer_data_calls += 1;
                    self.diagnostics.buffer_data_bytes += bytes.get();
                }
            }
            super::upload::check_error(unsafe { gl.get_error() }, "buffer upload")
        });
        (plan.applied_prefix(applied), result)
    }

    fn slot_buffers(
        &mut self,
        gl: &glow::Context,
        slot: GeometrySlot,
    ) -> anyhow::Result<SlotBuffers> {
        let index = slot.get() as usize;
        if index >= self.slots.len() {
            self.slots.resize(index + 1, None);
        }
        if let Some(buffers) = self.slots[index] {
            return Ok(buffers);
        }
        let buffers = unsafe {
            let vertex = gl.create_buffer().map_err(anyhow::Error::msg)?;
            match gl.create_buffer() {
                Ok(index) => SlotBuffers { vertex, index },
                Err(error) => {
                    gl.delete_buffer(vertex);
                    return Err(anyhow::Error::msg(error));
                }
            }
        };
        self.slots[index] = Some(buffers);
        Ok(buffers)
    }

    fn release(&mut self, gl: &glow::Context, slot: GeometrySlot) {
        let Some(buffers) = self
            .slots
            .get_mut(slot.get() as usize)
            .and_then(Option::take)
        else {
            return;
        };
        unsafe {
            gl.delete_buffer(buffers.vertex);
            gl.delete_buffer(buffers.index);
        }
    }

    pub(super) fn forget_after_context_loss(&mut self) {
        self.diagnostics = BufferDiagnostics::default();
    }

    pub(super) fn delete_with_current_context(&mut self, gl: &glow::Context) {
        unsafe {
            for buffers in self.slots.drain(..).flatten() {
                gl.delete_buffer(buffers.vertex);
                gl.delete_buffer(buffers.index);
            }
            if let Some(vertex_array) = self.vertex_array.take() {
                gl.delete_vertex_array(vertex_array);
            }
        }
        self.diagnostics = BufferDiagnostics::default();
    }

    pub(super) fn reset_frame_diagnostics(&mut self) {
        self.diagnostics = BufferDiagnostics::default();
    }

    pub(super) fn diagnostics(&self) -> BufferDiagnostics {
        self.diagnostics
    }
}

/// A run's buffers are read by many draws and replaced from time to time.
const USAGE: u32 = glow::DYNAMIC_DRAW;

fn target(kind: BufferKind) -> u32 {
    match kind {
        BufferKind::Vertex => glow::ARRAY_BUFFER,
        BufferKind::Index => glow::ELEMENT_ARRAY_BUFFER,
    }
}
