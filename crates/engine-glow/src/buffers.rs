//! Shared OpenGL/GLES dynamic vertex/index buffer actions.
//!
//! On desktop core profiles the element-buffer binding and attribute pointers
//! live in a vertex array object and there is no default one, so `GlBuffers`
//! owns a VAO there and binds it before the buffers. Other profiles keep using
//! the default VAO, which the GLES2/WebGL1 baseline requires.

use engine_gl::{AppliedBufferActionPrefix, BufferAction, BufferKind, BufferUploadPlan};
use glow::HasContext;

pub(super) struct GlBuffers {
    vertex: glow::NativeBuffer,
    index: glow::NativeBuffer,
    vertex_array: Option<glow::NativeVertexArray>,
    diagnostics: BufferDiagnostics,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct BufferDiagnostics {
    pub(super) buffer_data_calls: u32,
    pub(super) buffer_sub_data_calls: u32,
    pub(super) buffer_sub_data_bytes: u64,
}

impl GlBuffers {
    pub(super) fn new(gl: &glow::Context, owned_vertex_array: bool) -> anyhow::Result<Self> {
        unsafe {
            let vertex = gl.create_buffer().map_err(anyhow::Error::msg)?;
            let index = match gl.create_buffer() {
                Ok(index) => index,
                Err(error) => {
                    gl.delete_buffer(vertex);
                    return Err(anyhow::Error::msg(error));
                }
            };
            let vertex_array = if owned_vertex_array {
                match gl.create_vertex_array() {
                    Ok(vertex_array) => Some(vertex_array),
                    Err(error) => {
                        gl.delete_buffer(vertex);
                        gl.delete_buffer(index);
                        return Err(anyhow::Error::msg(error));
                    }
                }
            } else {
                None
            };
            Ok(Self {
                vertex,
                index,
                vertex_array,
                diagnostics: BufferDiagnostics::default(),
            })
        }
    }

    pub(super) fn bind_for_draw(&self, gl: &glow::Context) {
        unsafe {
            if let Some(vertex_array) = self.vertex_array {
                gl.bind_vertex_array(Some(vertex_array));
            }
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.vertex));
            gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(self.index));
        }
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
                BufferAction::Grow {
                    kind, new_capacity, ..
                } => unsafe {
                    gl.buffer_data_size(
                        target(kind),
                        i32::try_from(new_capacity.get()).map_err(|_| {
                            anyhow::anyhow!("buffer capacity exceeds GL signed size limit")
                        })?,
                        glow::STREAM_DRAW,
                    );
                    self.diagnostics.buffer_data_calls += 1;
                },
                BufferAction::UploadSubData {
                    kind,
                    offset,
                    bytes,
                } => unsafe {
                    // Only the part from `offset` on changed; the buffer
                    // still holds the rest from earlier frames.
                    let data = match kind {
                        BufferKind::Vertex => std::slice::from_raw_parts(
                            vertices.as_ptr().cast::<u8>(),
                            std::mem::size_of_val(vertices),
                        ),
                        BufferKind::Index => std::slice::from_raw_parts(
                            indices.as_ptr().cast::<u8>(),
                            std::mem::size_of_val(indices),
                        ),
                    };
                    let start = usize::try_from(offset.get())?;
                    let end = start + usize::try_from(bytes.get())?;
                    let data = data.get(start..end).ok_or_else(|| {
                        anyhow::anyhow!("buffer upload range exceeds the frame's data")
                    })?;
                    let offset = i32::try_from(offset.get())
                        .map_err(|_| anyhow::anyhow!("buffer offset exceeds GL limits"))?;
                    gl.buffer_sub_data_u8_slice(target(kind), offset, data);
                    self.diagnostics.buffer_sub_data_calls += 1;
                    self.diagnostics.buffer_sub_data_bytes += bytes.get();
                },
            }
            super::upload::check_error(unsafe { gl.get_error() }, "buffer allocation/upload")
        });
        (plan.applied_prefix(applied), result)
    }

    pub(super) fn forget_after_context_loss(&mut self) {
        self.diagnostics = BufferDiagnostics::default();
    }

    pub(super) fn delete_with_current_context(&mut self, gl: &glow::Context) {
        unsafe {
            gl.delete_buffer(self.vertex);
            gl.delete_buffer(self.index);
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

fn target(kind: BufferKind) -> u32 {
    match kind {
        BufferKind::Vertex => glow::ARRAY_BUFFER,
        BufferKind::Index => glow::ELEMENT_ARRAY_BUFFER,
    }
}
