//! The offscreen image of glow hosts (ADR 0040, ADR 0049, ADR 0060).
//!
//! The scene renders into an RGBA8 framebuffer object of the size the render
//! resolution chose, or the larger one a host asked the scene to be drawn
//! at (`GlowRenderer::render_supersampled`); `present` then clears the
//! host's drawable to the bars' color and draws that texture once over the
//! projection fit's content rect with the present filter, linear for a
//! scene drawn larger, and twice more for a frontend's framebuffer, a pixel
//! past two of its edges (ADR 0111). An image the driver refuses, by a GL error when its
//! storage is allocated or an incomplete framebuffer, is an error from
//! `begin`, with no image left behind; `offscreen.rs` decides what then. A
//! GL error already pending when the image is made is not the image's, and
//! `begin` says so apart (`ImageFailure`). The image is kept between frames, so a frame that
//! isn't cleared (`ClearMode::Never`) draws over the one before. It starts
//! from the clear color when it is new or resized, as its texels are
//! undefined, and when a frame went straight to the drawable since it was
//! last drawn into, as it no longer holds the frame before. The program, quad buffer, and target are created
//! on first use and resized with the size chosen. The quad buffer keeps its
//! quad: it is sent again only when the output or the fit changes, or the
//! buffer is new (`PresentQuadUpload`). Callers invalidate their cached
//! GL state afterwards: this pass changes the program, texture binding,
//! array buffer binding, viewport, scissor, blend, and vertex attributes 0
//! and 1.

use engine_core::{Color, PresentColor, PresentFilter, ProjectionFit, UVec2};
use engine_gl::{
    present_shader_source, EdgeRepeat, GlViewport, PresentPass, PresentQuadUpload, ShaderDialect,
    PRESENT_ADD_UNIFORM, PRESENT_MULTIPLY_UNIFORM, PRESENT_POSITION_ATTRIBUTE,
    PRESENT_POSITION_LOCATION, PRESENT_TEXTURE_UNIFORM, PRESENT_TEX_COORD_ATTRIBUTE,
    PRESENT_TEX_COORD_LOCATION, PRESENT_VERTEX_FLOATS,
};
use glow::HasContext;

/// Why the offscreen image could not be bound.
#[derive(Debug)]
pub(super) enum ImageFailure {
    /// The driver refused this image: making the present program failed,
    /// allocating its storage raised a GL error, or its framebuffer is
    /// incomplete. An image only a supersampled scene asked for is optional,
    /// so that frame falls back to the output's size.
    Refused(anyhow::Error),
    /// A GL error was already pending before the image's storage was
    /// allocated: earlier work's, the frontend's or this renderer's, not the
    /// image's. It fails the frame as it would at the next upload check, and
    /// refuses nothing.
    ErrorAlreadyPending(anyhow::Error),
}

impl std::fmt::Display for ImageFailure {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Refused(error) => write!(formatter, "{error:#}"),
            Self::ErrorAlreadyPending(error) => write!(formatter, "{error:#}"),
        }
    }
}

impl std::error::Error for ImageFailure {}

pub(super) struct LogicalPresenter {
    program: glow::NativeProgram,
    texture_uniform: Option<glow::NativeUniformLocation>,
    multiply_uniform: Option<glow::NativeUniformLocation>,
    add_uniform: Option<glow::NativeUniformLocation>,
    quad: glow::NativeBuffer,
    /// Whether `quad` holds the quad for the last fit presented.
    quad_upload: PresentQuadUpload,
    target: Option<Target>,
}

struct Target {
    framebuffer: glow::NativeFramebuffer,
    texture: glow::NativeTexture,
    size: UVec2,
    filter: PresentFilter,
    /// Whether the image holds the last frame shown: false once a frame
    /// went straight to the drawable.
    holds_last_frame: bool,
}

impl LogicalPresenter {
    pub(super) fn new(gl: &glow::Context, dialect: ShaderDialect) -> anyhow::Result<Self> {
        let (vertex, fragment) = present_shader_source(dialect);
        let vertex = super::shader::compile_shader(gl, glow::VERTEX_SHADER, &vertex)?;
        let fragment = match super::shader::compile_shader(gl, glow::FRAGMENT_SHADER, &fragment) {
            Ok(fragment) => fragment,
            Err(error) => {
                unsafe { gl.delete_shader(vertex) };
                return Err(error);
            }
        };
        unsafe {
            let program = gl.create_program().map_err(anyhow::Error::msg)?;
            gl.attach_shader(program, vertex);
            gl.attach_shader(program, fragment);
            gl.bind_attrib_location(
                program,
                PRESENT_POSITION_LOCATION,
                PRESENT_POSITION_ATTRIBUTE,
            );
            gl.bind_attrib_location(
                program,
                PRESENT_TEX_COORD_LOCATION,
                PRESENT_TEX_COORD_ATTRIBUTE,
            );
            gl.link_program(program);
            gl.delete_shader(vertex);
            gl.delete_shader(fragment);
            if !gl.get_program_link_status(program) {
                let log = gl.get_program_info_log(program);
                gl.delete_program(program);
                anyhow::bail!("present program link failed: {log}");
            }
            let quad = match gl.create_buffer() {
                Ok(quad) => quad,
                Err(error) => {
                    gl.delete_program(program);
                    return Err(anyhow::Error::msg(error));
                }
            };
            Ok(Self {
                texture_uniform: gl.get_uniform_location(program, PRESENT_TEXTURE_UNIFORM),
                multiply_uniform: gl.get_uniform_location(program, PRESENT_MULTIPLY_UNIFORM),
                add_uniform: gl.get_uniform_location(program, PRESENT_ADD_UNIFORM),
                program,
                quad,
                quad_upload: PresentQuadUpload::default(),
                target: None,
            })
        }
    }

    /// Bind the target for the scene, creating or resizing it. Gives whether
    /// it holds the last frame shown; when it doesn't, it is filled with
    /// `clear` first. Either way it holds this frame afterwards. Callers
    /// invalidate their cached clear color, scissor and framebuffer state.
    pub(super) fn begin(
        &mut self,
        gl: &glow::Context,
        size: UVec2,
        clear: Color,
    ) -> Result<bool, ImageFailure> {
        if self.target.as_ref().map(|target| target.size) != Some(size) {
            self.delete_target(gl);
            self.target = Some(create_target(gl, size)?);
        }
        let target = self.target.as_mut().expect("target created above");
        unsafe { gl.bind_framebuffer(glow::FRAMEBUFFER, Some(target.framebuffer)) };
        let held = target.holds_last_frame;
        if !held {
            unsafe {
                gl.disable(glow::SCISSOR_TEST);
                gl.clear_color(clear.r, clear.g, clear.b, clear.a);
                gl.clear(glow::COLOR_BUFFER_BIT);
            }
        }
        target.holds_last_frame = true;
        Ok(held)
    }

    /// A frame went straight to the drawable: the image no longer holds the
    /// last frame shown.
    pub(super) fn forget_last_frame(&mut self) {
        if let Some(target) = &mut self.target {
            target.holds_last_frame = false;
        }
    }

    /// Draw the target onto `drawable` (`None` is framebuffer zero) at `fit`,
    /// changed by `color` on the way, and past its right and top edges too
    /// with `repeat_edges` (`EdgeRepeat`). Gives what the pass submitted:
    /// nothing when there is no target to draw.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn present(
        &mut self,
        gl: &glow::Context,
        drawable: Option<glow::NativeFramebuffer>,
        fit: ProjectionFit,
        clear: [f32; 4],
        filter: PresentFilter,
        color: PresentColor,
        repeat_edges: bool,
    ) -> PresentPass {
        let Some(target) = &mut self.target else {
            return PresentPass::default();
        };
        let output = fit.physical_output_size;
        let stride = (PRESENT_VERTEX_FLOATS * 4) as i32;
        unsafe {
            gl.bind_framebuffer(glow::FRAMEBUFFER, drawable);
            gl.viewport(0, 0, output.x as i32, output.y as i32);
            gl.disable(glow::SCISSOR_TEST);
            gl.disable(glow::BLEND);
            gl.clear_color(clear[0], clear[1], clear[2], clear[3]);
            gl.clear(glow::COLOR_BUFFER_BIT);
            gl.use_program(Some(self.program));
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(target.texture));
            if target.filter != filter {
                let value = match filter {
                    PresentFilter::Nearest => glow::NEAREST,
                    PresentFilter::Linear => glow::LINEAR,
                };
                gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, value as i32);
                gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, value as i32);
                target.filter = filter;
            }
            gl.uniform_1_i32(self.texture_uniform.as_ref(), 0);
            let (multiply, add) = (color.multiply_color(), color.add_color());
            gl.uniform_3_f32(
                self.multiply_uniform.as_ref(),
                multiply.r,
                multiply.g,
                multiply.b,
            );
            gl.uniform_3_f32(self.add_uniform.as_ref(), add.r, add.g, add.b);
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.quad));
            let uploaded = match self.quad_upload.bytes_to_upload(fit) {
                Some(bytes) => {
                    gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, &bytes, glow::STATIC_DRAW);
                    bytes.len()
                }
                None => 0,
            };
            for (location, offset) in [
                (PRESENT_POSITION_LOCATION, 0),
                (PRESENT_TEX_COORD_LOCATION, 8),
            ] {
                gl.enable_vertex_attrib_array(location);
                gl.vertex_attrib_pointer_f32(location, 2, glow::FLOAT, false, stride, offset);
            }
            gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
            if repeat_edges {
                gl.enable(glow::SCISSOR_TEST);
                let whole = GlViewport::new(0, 0, output.x, output.y);
                for edge in EdgeRepeat::of_frame(output) {
                    let (viewport, strip) = (edge.viewport(whole), edge.strip());
                    gl.viewport(viewport.x, viewport.y, output.x as i32, output.y as i32);
                    gl.scissor(strip.x, strip.y, strip.width as i32, strip.height as i32);
                    gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
                }
                gl.disable(glow::SCISSOR_TEST);
            }
            gl.disable_vertex_attrib_array(PRESENT_POSITION_LOCATION);
            gl.disable_vertex_attrib_array(PRESENT_TEX_COORD_LOCATION);
            PresentPass::drawn(uploaded)
        }
    }

    fn delete_target(&mut self, gl: &glow::Context) {
        if let Some(target) = self.target.take() {
            unsafe {
                gl.delete_framebuffer(target.framebuffer);
                gl.delete_texture(target.texture);
            }
        }
    }

    pub(super) fn delete_with_current_context(mut self, gl: &glow::Context) {
        self.delete_target(gl);
        unsafe {
            gl.delete_buffer(self.quad);
            gl.delete_program(self.program);
        }
    }
}

/// Make the image's texture and framebuffer. Only an error raised by
/// allocating them is the image's (`ImageFailure::Refused`); one pending
/// before is not, and is given back as it was found. Runs only when the image
/// is made or resized, so the extra error read costs no frame.
fn create_target(gl: &glow::Context, size: UVec2) -> Result<Target, ImageFailure> {
    let named =
        |error: anyhow::Error| error.context(format!("offscreen target {}x{}", size.x, size.y));
    unsafe {
        if let Err(error) =
            super::upload::check_error(gl.get_error(), "work before the offscreen target")
        {
            return Err(ImageFailure::ErrorAlreadyPending(named(error)));
        }
        let refused = |error: anyhow::Error| ImageFailure::Refused(named(error));
        let texture = gl
            .create_texture()
            .map_err(|error| refused(anyhow::Error::msg(error)))?;
        gl.bind_texture(glow::TEXTURE_2D, Some(texture));
        gl.tex_image_2d(
            glow::TEXTURE_2D,
            0,
            glow::RGBA as i32,
            size.x as i32,
            size.y as i32,
            0,
            glow::RGBA,
            glow::UNSIGNED_BYTE,
            glow::PixelUnpackData::Slice(None),
        );
        // A driver short of memory may say so only here, and still call the
        // framebuffer complete below; left queued, the error would fail the
        // frame's next upload instead of refusing the image. Nothing was
        // pending before, so the error is the allocation's.
        if let Err(error) =
            super::upload::check_error(gl.get_error(), "offscreen target allocation")
        {
            gl.delete_texture(texture);
            return Err(refused(error));
        }
        for (parameter, value) in [
            (glow::TEXTURE_MIN_FILTER, glow::NEAREST),
            (glow::TEXTURE_MAG_FILTER, glow::NEAREST),
            (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
            (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
        ] {
            gl.tex_parameter_i32(glow::TEXTURE_2D, parameter, value as i32);
        }
        let framebuffer = match gl.create_framebuffer() {
            Ok(framebuffer) => framebuffer,
            Err(error) => {
                gl.delete_texture(texture);
                return Err(refused(anyhow::Error::msg(error)));
            }
        };
        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(framebuffer));
        gl.framebuffer_texture_2d(
            glow::FRAMEBUFFER,
            glow::COLOR_ATTACHMENT0,
            glow::TEXTURE_2D,
            Some(texture),
            0,
        );
        let status = gl.check_framebuffer_status(glow::FRAMEBUFFER);
        if status != glow::FRAMEBUFFER_COMPLETE {
            gl.delete_framebuffer(framebuffer);
            gl.delete_texture(texture);
            return Err(refused(anyhow::anyhow!(
                "the framebuffer is incomplete (status {status:#x})"
            )));
        }
        Ok(Target {
            framebuffer,
            texture,
            size,
            filter: PresentFilter::Nearest,
            holds_last_frame: false,
        })
    }
}
