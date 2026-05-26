//! WebGL sprite renderer for the wasm host runner.
//!
//! This module translates retained framework render data into immediate WebGL
//! draws. It owns shader setup, texture caching, and sprite source-rect UV math;
//! framework renderer state remains in `engine-core`.

use std::collections::HashMap;

use engine_core::{RenderSprite, Renderer};
use js_sys::Float32Array;
use wasm_bindgen::JsCast;
use web_sys::{
    HtmlCanvasElement, WebGlBuffer, WebGlProgram, WebGlRenderingContext, WebGlShader, WebGlTexture,
    WebGlUniformLocation,
};

use crate::browser::js_error;

pub(crate) struct BrowserGl {
    gl: WebGlRenderingContext,
    program: WebGlProgram,
    vertex_buffer: WebGlBuffer,
    position_location: u32,
    tex_coord_location: u32,
    resolution_uniform: WebGlUniformLocation,
    color_uniform: WebGlUniformLocation,
    textures: HashMap<u64, WebGlTexture>,
}

impl BrowserGl {
    pub(crate) fn new(canvas: &HtmlCanvasElement) -> anyhow::Result<Self> {
        let gl = if let Some(context) = canvas
            .get_context("webgl2")
            .map_err(|error| js_error("failed to request WebGL 2 context", error))?
        {
            context.unchecked_into::<WebGlRenderingContext>()
        } else {
            canvas
                .get_context("webgl")
                .map_err(|error| js_error("failed to request WebGL context", error))?
                .ok_or_else(|| anyhow::anyhow!("browser did not provide WebGL 2 or WebGL context"))?
                .dyn_into::<WebGlRenderingContext>()
                .map_err(|_| anyhow::anyhow!("WebGL context had an unexpected type"))?
        };

        let vertex_shader = compile_shader(
            &gl,
            WebGlRenderingContext::VERTEX_SHADER,
            r#"
            attribute vec2 a_position;
            attribute vec2 a_tex_coord;
            uniform vec2 u_resolution;
            varying vec2 v_tex_coord;

            void main() {
                vec2 zero_to_one = a_position / u_resolution;
                vec2 clip = zero_to_one * 2.0 - 1.0;
                gl_Position = vec4(clip * vec2(1.0, -1.0), 0.0, 1.0);
                v_tex_coord = a_tex_coord;
            }
            "#,
        )?;
        let fragment_shader = compile_shader(
            &gl,
            WebGlRenderingContext::FRAGMENT_SHADER,
            r#"
            precision mediump float;

            uniform sampler2D u_texture;
            uniform vec4 u_color;
            varying vec2 v_tex_coord;

            void main() {
                gl_FragColor = texture2D(u_texture, v_tex_coord) * u_color;
            }
            "#,
        )?;
        let program = link_program(&gl, &vertex_shader, &fragment_shader)?;
        let vertex_buffer = gl
            .create_buffer()
            .ok_or_else(|| anyhow::anyhow!("failed to create sprite vertex buffer"))?;
        let position_location = attrib_location(&gl, &program, "a_position")?;
        let tex_coord_location = attrib_location(&gl, &program, "a_tex_coord")?;
        let resolution_uniform = uniform_location(&gl, &program, "u_resolution")?;
        let color_uniform = uniform_location(&gl, &program, "u_color")?;

        gl.use_program(Some(&program));
        gl.enable(WebGlRenderingContext::BLEND);
        gl.blend_func(
            WebGlRenderingContext::SRC_ALPHA,
            WebGlRenderingContext::ONE_MINUS_SRC_ALPHA,
        );

        Ok(Self {
            gl,
            program,
            vertex_buffer,
            position_location,
            tex_coord_location,
            resolution_uniform,
            color_uniform,
            textures: HashMap::new(),
        })
    }

    pub(crate) fn render(&mut self, renderer: &Renderer) -> anyhow::Result<()> {
        self.clear(renderer.clear_color());
        let sprites = renderer.render_sprites();
        if sprites.is_empty() {
            return Ok(());
        }

        self.gl.use_program(Some(&self.program));
        self.gl.bind_buffer(
            WebGlRenderingContext::ARRAY_BUFFER,
            Some(&self.vertex_buffer),
        );
        self.gl.enable_vertex_attrib_array(self.position_location);
        self.gl.enable_vertex_attrib_array(self.tex_coord_location);
        let stride = 4 * std::mem::size_of::<f32>() as i32;
        self.gl.vertex_attrib_pointer_with_i32(
            self.position_location,
            2,
            WebGlRenderingContext::FLOAT,
            false,
            stride,
            0,
        );
        self.gl.vertex_attrib_pointer_with_i32(
            self.tex_coord_location,
            2,
            WebGlRenderingContext::FLOAT,
            false,
            stride,
            2 * std::mem::size_of::<f32>() as i32,
        );
        self.gl.uniform2f(
            Some(&self.resolution_uniform),
            self.gl.drawing_buffer_width() as f32,
            self.gl.drawing_buffer_height() as f32,
        );

        for sprite in &sprites {
            self.draw_sprite(sprite)?;
        }
        Ok(())
    }

    fn clear(&self, color: engine_core::Color) {
        self.gl.viewport(
            0,
            0,
            self.gl.drawing_buffer_width(),
            self.gl.drawing_buffer_height(),
        );
        self.gl.clear_color(color.r, color.g, color.b, color.a);
        self.gl.clear(WebGlRenderingContext::COLOR_BUFFER_BIT);
    }

    fn draw_sprite(&mut self, sprite: &RenderSprite) -> anyhow::Result<()> {
        let texture = self.ensure_texture(sprite)?;
        let (width, height) = sprite.image_data.dimensions();
        let x = sprite.position.0;
        let y = sprite.position.1;
        let w = sprite.size.0;
        let h = sprite.size.1;
        let u0 = sprite.source_rect.x as f32 / width as f32;
        let v0 = sprite.source_rect.y as f32 / height as f32;
        let u1 = (sprite.source_rect.x + sprite.source_rect.width) as f32 / width as f32;
        let v1 = (sprite.source_rect.y + sprite.source_rect.height) as f32 / height as f32;
        let vertices: [f32; 24] = [
            x,
            y,
            u0,
            v0,
            x + w,
            y,
            u1,
            v0,
            x,
            y + h,
            u0,
            v1,
            x,
            y + h,
            u0,
            v1,
            x + w,
            y,
            u1,
            v0,
            x + w,
            y + h,
            u1,
            v1,
        ];

        self.gl
            .bind_texture(WebGlRenderingContext::TEXTURE_2D, Some(&texture));
        self.gl.uniform4f(
            Some(&self.color_uniform),
            sprite.color_mod.r,
            sprite.color_mod.g,
            sprite.color_mod.b,
            sprite.color_mod.a,
        );

        let vertex_array = unsafe { Float32Array::view(&vertices) };
        self.gl.buffer_data_with_array_buffer_view(
            WebGlRenderingContext::ARRAY_BUFFER,
            &vertex_array,
            WebGlRenderingContext::STREAM_DRAW,
        );
        self.gl.draw_arrays(WebGlRenderingContext::TRIANGLES, 0, 6);
        Ok(())
    }

    fn ensure_texture(&mut self, sprite: &RenderSprite) -> anyhow::Result<WebGlTexture> {
        let id = sprite.image.id();
        if !self.textures.contains_key(&id) {
            let texture = self
                .gl
                .create_texture()
                .ok_or_else(|| anyhow::anyhow!("failed to create WebGL texture"))?;
            let (width, height) = sprite.image_data.dimensions();
            self.gl
                .bind_texture(WebGlRenderingContext::TEXTURE_2D, Some(&texture));
            self.gl
                .pixel_storei(WebGlRenderingContext::UNPACK_ALIGNMENT, 1);
            self.gl.tex_parameteri(
                WebGlRenderingContext::TEXTURE_2D,
                WebGlRenderingContext::TEXTURE_WRAP_S,
                WebGlRenderingContext::CLAMP_TO_EDGE as i32,
            );
            self.gl.tex_parameteri(
                WebGlRenderingContext::TEXTURE_2D,
                WebGlRenderingContext::TEXTURE_WRAP_T,
                WebGlRenderingContext::CLAMP_TO_EDGE as i32,
            );
            self.gl.tex_parameteri(
                WebGlRenderingContext::TEXTURE_2D,
                WebGlRenderingContext::TEXTURE_MIN_FILTER,
                WebGlRenderingContext::NEAREST as i32,
            );
            self.gl.tex_parameteri(
                WebGlRenderingContext::TEXTURE_2D,
                WebGlRenderingContext::TEXTURE_MAG_FILTER,
                WebGlRenderingContext::NEAREST as i32,
            );
            self.gl
                .tex_image_2d_with_i32_and_i32_and_i32_and_format_and_type_and_opt_u8_array(
                    WebGlRenderingContext::TEXTURE_2D,
                    0,
                    WebGlRenderingContext::RGBA as i32,
                    width as i32,
                    height as i32,
                    0,
                    WebGlRenderingContext::RGBA,
                    WebGlRenderingContext::UNSIGNED_BYTE,
                    Some(sprite.image_data.pixels()),
                )
                .map_err(|error| js_error("failed to upload sprite texture", error))?;
            self.textures.insert(id, texture);
        }

        self.textures
            .get(&id)
            .cloned()
            .ok_or_else(|| anyhow::anyhow!("texture cache insert failed"))
    }
}

fn compile_shader(
    gl: &WebGlRenderingContext,
    shader_type: u32,
    source: &str,
) -> anyhow::Result<WebGlShader> {
    let shader = gl
        .create_shader(shader_type)
        .ok_or_else(|| anyhow::anyhow!("failed to create shader"))?;
    gl.shader_source(&shader, source);
    gl.compile_shader(&shader);
    if gl
        .get_shader_parameter(&shader, WebGlRenderingContext::COMPILE_STATUS)
        .as_bool()
        .unwrap_or(false)
    {
        Ok(shader)
    } else {
        anyhow::bail!(
            "shader compile failed: {}",
            gl.get_shader_info_log(&shader)
                .unwrap_or_else(|| "unknown error".to_string())
        )
    }
}

fn link_program(
    gl: &WebGlRenderingContext,
    vertex_shader: &WebGlShader,
    fragment_shader: &WebGlShader,
) -> anyhow::Result<WebGlProgram> {
    let program = gl
        .create_program()
        .ok_or_else(|| anyhow::anyhow!("failed to create shader program"))?;
    gl.attach_shader(&program, vertex_shader);
    gl.attach_shader(&program, fragment_shader);
    gl.link_program(&program);
    if gl
        .get_program_parameter(&program, WebGlRenderingContext::LINK_STATUS)
        .as_bool()
        .unwrap_or(false)
    {
        Ok(program)
    } else {
        anyhow::bail!(
            "shader program link failed: {}",
            gl.get_program_info_log(&program)
                .unwrap_or_else(|| "unknown error".to_string())
        )
    }
}

fn attrib_location(
    gl: &WebGlRenderingContext,
    program: &WebGlProgram,
    name: &str,
) -> anyhow::Result<u32> {
    let location = gl.get_attrib_location(program, name);
    if location < 0 {
        anyhow::bail!("shader attribute {name} was not found")
    }
    Ok(location as u32)
}

fn uniform_location(
    gl: &WebGlRenderingContext,
    program: &WebGlProgram,
    name: &str,
) -> anyhow::Result<WebGlUniformLocation> {
    gl.get_uniform_location(program, name)
        .ok_or_else(|| anyhow::anyhow!("shader uniform {name} was not found"))
}
