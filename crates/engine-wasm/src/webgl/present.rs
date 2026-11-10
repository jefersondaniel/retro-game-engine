//! The offscreen image in the browser (ADR 0040, ADR 0049, ADR 0060).
//!
//! Mirrors `engine-glow`'s presenter on WebGL1: the scene renders into an
//! RGBA8 framebuffer object of the logical size, then one nearest-filtered
//! quad draws it over the canvas's content rect after clearing the bars.
//! The image is kept between frames, so a frame that isn't cleared
//! (`ClearMode::Never`) draws over the one before. It starts from the clear
//! color when it is new or resized, and when a frame went straight to the
//! canvas since it was last drawn into. The quad buffer keeps its quad: it
//! is sent again only when the canvas or the fit changes, or the buffer is
//! new (`PresentQuadUpload`).
//! Objects are created on first use, resized with the logical viewport, and
//! dropped without delete calls after context loss. Callers invalidate their
//! cached WebGL state and disable the standard vertex attributes first:
//! WebGL rejects draws with enabled attributes that lack data.

use engine_core::{Color, PresentColor, PresentFilter, ProjectionFit, UVec2};
use engine_gl::{
    present_shader_source, PresentPass, PresentQuadUpload, ShaderDialect, PRESENT_ADD_UNIFORM,
    PRESENT_MULTIPLY_UNIFORM, PRESENT_POSITION_ATTRIBUTE, PRESENT_POSITION_LOCATION,
    PRESENT_TEXTURE_UNIFORM, PRESENT_TEX_COORD_ATTRIBUTE, PRESENT_TEX_COORD_LOCATION,
    PRESENT_VERTEX_FLOATS,
};
use web_sys::{
    WebGlBuffer, WebGlFramebuffer, WebGlProgram, WebGlRenderingContext as Gl, WebGlTexture,
    WebGlUniformLocation,
};

pub(super) struct LogicalPresenter {
    program: WebGlProgram,
    texture_uniform: Option<WebGlUniformLocation>,
    multiply_uniform: Option<WebGlUniformLocation>,
    add_uniform: Option<WebGlUniformLocation>,
    quad: WebGlBuffer,
    /// Whether `quad` holds the quad for the last fit presented.
    quad_upload: PresentQuadUpload,
    target: Option<Target>,
}

struct Target {
    framebuffer: WebGlFramebuffer,
    texture: WebGlTexture,
    size: UVec2,
    filter: PresentFilter,
    /// Whether the image holds the last frame shown: false once a frame
    /// went straight to the canvas.
    holds_last_frame: bool,
}

impl LogicalPresenter {
    pub(super) fn new(gl: &Gl) -> anyhow::Result<Self> {
        let (vertex, fragment) = present_shader_source(ShaderDialect::GlslEs100);
        let vertex = super::shader::compile_shader(gl, Gl::VERTEX_SHADER, &vertex)?;
        let fragment = match super::shader::compile_shader(gl, Gl::FRAGMENT_SHADER, &fragment) {
            Ok(fragment) => fragment,
            Err(error) => {
                gl.delete_shader(Some(&vertex));
                return Err(error);
            }
        };
        let program = gl
            .create_program()
            .ok_or_else(|| anyhow::anyhow!("failed to create the present program"))?;
        gl.attach_shader(&program, &vertex);
        gl.attach_shader(&program, &fragment);
        gl.bind_attrib_location(
            &program,
            PRESENT_POSITION_LOCATION,
            PRESENT_POSITION_ATTRIBUTE,
        );
        gl.bind_attrib_location(
            &program,
            PRESENT_TEX_COORD_LOCATION,
            PRESENT_TEX_COORD_ATTRIBUTE,
        );
        gl.link_program(&program);
        gl.delete_shader(Some(&vertex));
        gl.delete_shader(Some(&fragment));
        let linked = gl
            .get_program_parameter(&program, Gl::LINK_STATUS)
            .as_bool()
            .unwrap_or(false);
        if !linked {
            let log = gl.get_program_info_log(&program).unwrap_or_default();
            gl.delete_program(Some(&program));
            anyhow::bail!("present program link failed: {log}");
        }
        let Some(quad) = gl.create_buffer() else {
            gl.delete_program(Some(&program));
            anyhow::bail!("failed to create the present quad buffer");
        };
        Ok(Self {
            texture_uniform: gl.get_uniform_location(&program, PRESENT_TEXTURE_UNIFORM),
            multiply_uniform: gl.get_uniform_location(&program, PRESENT_MULTIPLY_UNIFORM),
            add_uniform: gl.get_uniform_location(&program, PRESENT_ADD_UNIFORM),
            program,
            quad,
            quad_upload: PresentQuadUpload::default(),
            target: None,
        })
    }

    /// Bind the target for the scene, creating or resizing it. Gives whether
    /// it holds the last frame shown; when it doesn't, it is filled with
    /// `clear` first. Either way it holds this frame afterwards. Callers
    /// invalidate their cached clear color, scissor and framebuffer state.
    pub(super) fn begin(&mut self, gl: &Gl, size: UVec2, clear: Color) -> anyhow::Result<bool> {
        if self.target.as_ref().map(|target| target.size) != Some(size) {
            self.delete_target(gl);
            self.target = Some(create_target(gl, size)?);
        }
        let target = self.target.as_mut().expect("target created above");
        gl.bind_framebuffer(Gl::FRAMEBUFFER, Some(&target.framebuffer));
        let held = target.holds_last_frame;
        if !held {
            gl.disable(Gl::SCISSOR_TEST);
            gl.clear_color(clear.r, clear.g, clear.b, clear.a);
            gl.clear(Gl::COLOR_BUFFER_BIT);
        }
        target.holds_last_frame = true;
        Ok(held)
    }

    /// A frame went straight to the canvas: the image no longer holds the
    /// last frame shown.
    pub(super) fn forget_last_frame(&mut self) {
        if let Some(target) = &mut self.target {
            target.holds_last_frame = false;
        }
    }

    /// Draw the target onto the canvas at `fit`, changed by `color` on the
    /// way. Gives what the pass submitted: nothing when there is no target
    /// to draw.
    pub(super) fn present(
        &mut self,
        gl: &Gl,
        fit: ProjectionFit,
        clear: [f32; 4],
        filter: PresentFilter,
        color: PresentColor,
    ) -> PresentPass {
        let Some(target) = &mut self.target else {
            return PresentPass::default();
        };
        let output = fit.physical_output_size;
        let stride = (PRESENT_VERTEX_FLOATS * 4) as i32;
        gl.bind_framebuffer(Gl::FRAMEBUFFER, None);
        gl.viewport(0, 0, output.x as i32, output.y as i32);
        gl.disable(Gl::SCISSOR_TEST);
        gl.disable(Gl::BLEND);
        gl.clear_color(clear[0], clear[1], clear[2], clear[3]);
        gl.clear(Gl::COLOR_BUFFER_BIT);
        gl.use_program(Some(&self.program));
        gl.active_texture(Gl::TEXTURE0);
        gl.bind_texture(Gl::TEXTURE_2D, Some(&target.texture));
        if target.filter != filter {
            let value = match filter {
                PresentFilter::Nearest => Gl::NEAREST,
                PresentFilter::Linear => Gl::LINEAR,
            };
            gl.tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_MIN_FILTER, value as i32);
            gl.tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_MAG_FILTER, value as i32);
            target.filter = filter;
        }
        gl.uniform1i(self.texture_uniform.as_ref(), 0);
        let (multiply, add) = (color.multiply_color(), color.add_color());
        gl.uniform3f(
            self.multiply_uniform.as_ref(),
            multiply.r,
            multiply.g,
            multiply.b,
        );
        gl.uniform3f(self.add_uniform.as_ref(), add.r, add.g, add.b);
        gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&self.quad));
        let uploaded = match self.quad_upload.bytes_to_upload(fit) {
            Some(bytes) => {
                // SAFETY: the view lives only for this call, and nothing
                // allocates in wasm memory before WebGL copies it.
                unsafe {
                    let view = js_sys::Uint8Array::view(&bytes);
                    gl.buffer_data_with_array_buffer_view(Gl::ARRAY_BUFFER, &view, Gl::STATIC_DRAW);
                }
                bytes.len()
            }
            None => 0,
        };
        for (location, offset) in [
            (PRESENT_POSITION_LOCATION, 0),
            (PRESENT_TEX_COORD_LOCATION, 8),
        ] {
            gl.enable_vertex_attrib_array(location);
            gl.vertex_attrib_pointer_with_i32(location, 2, Gl::FLOAT, false, stride, offset);
        }
        gl.draw_arrays(Gl::TRIANGLE_STRIP, 0, 4);
        gl.disable_vertex_attrib_array(PRESENT_POSITION_LOCATION);
        gl.disable_vertex_attrib_array(PRESENT_TEX_COORD_LOCATION);
        PresentPass::drawn(uploaded)
    }

    fn delete_target(&mut self, gl: &Gl) {
        if let Some(target) = self.target.take() {
            gl.delete_framebuffer(Some(&target.framebuffer));
            gl.delete_texture(Some(&target.texture));
        }
    }

    pub(super) fn delete_with_current_context(mut self, gl: &Gl) {
        self.delete_target(gl);
        gl.delete_buffer(Some(&self.quad));
        gl.delete_program(Some(&self.program));
    }
}

fn create_target(gl: &Gl, size: UVec2) -> anyhow::Result<Target> {
    let texture = gl
        .create_texture()
        .ok_or_else(|| anyhow::anyhow!("failed to create the logical-resolution texture"))?;
    gl.bind_texture(Gl::TEXTURE_2D, Some(&texture));
    let allocated = gl.tex_image_2d_with_i32_and_i32_and_i32_and_format_and_type_and_opt_u8_array(
        Gl::TEXTURE_2D,
        0,
        Gl::RGBA as i32,
        size.x as i32,
        size.y as i32,
        0,
        Gl::RGBA,
        Gl::UNSIGNED_BYTE,
        None,
    );
    if let Err(error) = allocated {
        gl.delete_texture(Some(&texture));
        anyhow::bail!("allocating the logical-resolution texture failed: {error:?}");
    }
    for (parameter, value) in [
        (Gl::TEXTURE_MIN_FILTER, Gl::NEAREST),
        (Gl::TEXTURE_MAG_FILTER, Gl::NEAREST),
        (Gl::TEXTURE_WRAP_S, Gl::CLAMP_TO_EDGE),
        (Gl::TEXTURE_WRAP_T, Gl::CLAMP_TO_EDGE),
    ] {
        gl.tex_parameteri(Gl::TEXTURE_2D, parameter, value as i32);
    }
    let Some(framebuffer) = gl.create_framebuffer() else {
        gl.delete_texture(Some(&texture));
        anyhow::bail!("failed to create the logical-resolution framebuffer");
    };
    gl.bind_framebuffer(Gl::FRAMEBUFFER, Some(&framebuffer));
    gl.framebuffer_texture_2d(
        Gl::FRAMEBUFFER,
        Gl::COLOR_ATTACHMENT0,
        Gl::TEXTURE_2D,
        Some(&texture),
        0,
    );
    let status = gl.check_framebuffer_status(Gl::FRAMEBUFFER);
    if status != Gl::FRAMEBUFFER_COMPLETE {
        gl.bind_framebuffer(Gl::FRAMEBUFFER, None);
        gl.delete_framebuffer(Some(&framebuffer));
        gl.delete_texture(Some(&texture));
        anyhow::bail!(
            "offscreen target {}x{} is incomplete (status {status:#x})",
            size.x,
            size.y
        );
    }
    Ok(Target {
        framebuffer,
        texture,
        size,
        filter: PresentFilter::Nearest,
        holds_last_frame: false,
    })
}
