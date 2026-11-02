//! WebGL dynamic vertex/index buffer actions.
//!
//! `engine-gl` plans semantic grow and sub-data actions; this module owns the
//! WebGL buffer handles and applies those actions exactly as planned. Typed-array
//! views are created only in the immediate upload blocks and are never stored or
//! carried across errors, scratch clearing, or frame returns.

use engine_gl::{AppliedBufferActionPrefix, BufferAction, BufferKind, BufferUploadPlan};
use js_sys::{Float32Array, Uint16Array};
use web_sys::{WebGlBuffer, WebGlRenderingContext};

pub(super) struct WebGlBuffers {
    vertex: WebGlBuffer,
    index: WebGlBuffer,
    diagnostics: BufferDiagnostics,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct BufferDiagnostics {
    pub(super) buffer_data_calls: u32,
    pub(super) buffer_sub_data_calls: u32,
    pub(super) buffer_sub_data_bytes: u64,
}

impl WebGlBuffers {
    pub(super) fn new(gl: &WebGlRenderingContext) -> anyhow::Result<Self> {
        let vertex = gl
            .create_buffer()
            .ok_or_else(|| anyhow::anyhow!("failed to create sprite vertex buffer"))?;
        let Some(index) = gl.create_buffer() else {
            gl.delete_buffer(Some(&vertex));
            anyhow::bail!("failed to create sprite index buffer");
        };
        Ok(Self {
            vertex,
            index,
            diagnostics: BufferDiagnostics::default(),
        })
    }

    pub(super) fn bind_for_draw(&self, gl: &WebGlRenderingContext) {
        gl.bind_buffer(WebGlRenderingContext::ARRAY_BUFFER, Some(&self.vertex));
        gl.bind_buffer(
            WebGlRenderingContext::ELEMENT_ARRAY_BUFFER,
            Some(&self.index),
        );
    }

    pub(super) fn apply_actions(
        &mut self,
        gl: &WebGlRenderingContext,
        plan: &BufferUploadPlan<'_>,
        vertices: &[f32],
        indices: &[u16],
    ) -> (AppliedBufferActionPrefix, anyhow::Result<()>) {
        self.bind_for_draw(gl);
        let (applied, result) = super::upload::apply_checked_actions(plan.actions(), |action| {
            match *action {
                BufferAction::Grow {
                    kind, new_capacity, ..
                } => {
                    gl.buffer_data_with_i32(
                        target(kind),
                        i32::try_from(new_capacity.get()).map_err(|_| {
                            anyhow::anyhow!("buffer capacity exceeds GL signed size limit")
                        })?,
                        WebGlRenderingContext::STREAM_DRAW,
                    );
                    self.diagnostics.buffer_data_calls += 1;
                }
                // Only the part from `offset` on changed; the buffer still
                // holds the rest from earlier frames.
                BufferAction::UploadSubData {
                    kind,
                    offset,
                    bytes,
                } => {
                    match kind {
                        BufferKind::Vertex => {
                            let from = offset.get() as usize / std::mem::size_of::<f32>();
                            let data = vertices.get(from..).ok_or_else(|| {
                                anyhow::anyhow!("vertex upload starts past the frame's data")
                            })?;
                            upload_vertices(gl, offset.get() as i32, data);
                        }
                        BufferKind::Index => {
                            let from = offset.get() as usize / std::mem::size_of::<u16>();
                            let data = indices.get(from..).ok_or_else(|| {
                                anyhow::anyhow!("index upload starts past the frame's data")
                            })?;
                            upload_indices(gl, offset.get() as i32, data);
                        }
                    }
                    self.diagnostics.buffer_sub_data_calls += 1;
                    self.diagnostics.buffer_sub_data_bytes += bytes.get();
                }
            }
            super::upload::check_error(gl.get_error(), "buffer allocation/upload")
        });
        (plan.applied_prefix(applied), result)
    }

    pub(super) fn delete_with_current_context(&mut self, gl: &WebGlRenderingContext) {
        gl.delete_buffer(Some(&self.vertex));
        gl.delete_buffer(Some(&self.index));
        self.diagnostics = BufferDiagnostics::default();
    }

    pub(super) fn forget_after_context_loss(&mut self) {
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

fn upload_vertices(gl: &WebGlRenderingContext, offset: i32, vertices: &[f32]) {
    let vertex_array = unsafe { Float32Array::view(vertices) };
    gl.buffer_sub_data_with_i32_and_array_buffer_view(
        WebGlRenderingContext::ARRAY_BUFFER,
        offset,
        &vertex_array,
    );
}

fn upload_indices(gl: &WebGlRenderingContext, offset: i32, indices: &[u16]) {
    let index_array = unsafe { Uint16Array::view(indices) };
    gl.buffer_sub_data_with_i32_and_array_buffer_view(
        WebGlRenderingContext::ELEMENT_ARRAY_BUFFER,
        offset,
        &index_array,
    );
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
