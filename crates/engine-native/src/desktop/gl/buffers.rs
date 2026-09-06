//! Native OpenGL dynamic vertex/index buffer actions.

use engine_gl::{AppliedBufferActionPrefix, BufferAction, BufferKind, BufferUploadPlan};
use glow::HasContext;

pub(super) struct NativeGlBuffers {
    vertex: glow::NativeBuffer,
    index: glow::NativeBuffer,
    diagnostics: BufferDiagnostics,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct BufferDiagnostics {
    pub(super) buffer_data_calls: u32,
    pub(super) buffer_sub_data_calls: u32,
    pub(super) buffer_sub_data_bytes: u64,
}

impl NativeGlBuffers {
    pub(super) fn new(gl: &glow::Context) -> anyhow::Result<Self> {
        unsafe {
            let vertex = gl.create_buffer().map_err(anyhow::Error::msg)?;
            let index = match gl.create_buffer() {
                Ok(index) => index,
                Err(error) => {
                    gl.delete_buffer(vertex);
                    return Err(anyhow::Error::msg(error));
                }
            };
            Ok(Self {
                vertex,
                index,
                diagnostics: BufferDiagnostics::default(),
            })
        }
    }

    pub(super) fn bind_for_draw(&self, gl: &glow::Context) {
        unsafe {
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
                BufferAction::UploadSubData { kind, bytes } => unsafe {
                    match kind {
                        BufferKind::Vertex => {
                            let data = std::slice::from_raw_parts(
                                vertices.as_ptr().cast::<u8>(),
                                std::mem::size_of_val(vertices),
                            );
                            gl.buffer_sub_data_u8_slice(glow::ARRAY_BUFFER, 0, data);
                        }
                        BufferKind::Index => {
                            let data = std::slice::from_raw_parts(
                                indices.as_ptr().cast::<u8>(),
                                std::mem::size_of_val(indices),
                            );
                            gl.buffer_sub_data_u8_slice(glow::ELEMENT_ARRAY_BUFFER, 0, data);
                        }
                    }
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
