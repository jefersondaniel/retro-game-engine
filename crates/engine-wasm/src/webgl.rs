//! WebGL sprite renderer for the wasm host runner.
//!
//! This module translates retained framework render data into immediate WebGL
//! draws. It owns shader setup, texture caching, and sprite source-rect UV math;
//! framework renderer state remains in `engine-core`.

use std::collections::{HashMap, HashSet};

use engine_core::{RenderStats, Renderer, RendererBackendCaps, TextureFilter};
use engine_gl::{
    BatchTexture, BatchTextureKey, GlCapabilities, RenderPathStats, FLOATS_PER_VERTEX,
};
use js_sys::{Float32Array, Uint16Array};
use wasm_bindgen::JsCast;
use web_sys::{
    HtmlCanvasElement, WebGlBuffer, WebGlProgram, WebGlRenderingContext, WebGlShader, WebGlTexture,
    WebGlUniformLocation,
};

use crate::browser::js_error;

mod render_state;

use render_state::{apply_batch_render_state, BlendStateCache, ScissorStateCache, SourceScale};

pub(crate) struct BrowserGl {
    gl: WebGlRenderingContext,
    program: WebGlProgram,
    vertex_buffer: WebGlBuffer,
    index_buffer: WebGlBuffer,
    vertex_buffer_capacity_bytes: usize,
    index_buffer_capacity_bytes: usize,
    position_location: u32,
    tex_coord_location: u32,
    color_location: u32,
    resolution_uniform: WebGlUniformLocation,
    repeat_uniform: WebGlUniformLocation,
    source_scale_uniform: WebGlUniformLocation,
    blend_cache: BlendStateCache,
    scissor_cache: ScissorStateCache,
    image_textures: HashMap<(BatchTextureKey, TextureFilter), VersionedTexture>,
    glyph_textures: HashMap<(u64, TextureFilter), GlyphTexture>,
}

struct GlyphTexture {
    version: u64,
    texture: WebGlTexture,
}

struct VersionedTexture {
    version: Option<u64>,
    texture: WebGlTexture,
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
            attribute vec4 a_color;
            uniform vec2 u_resolution;
            varying vec2 v_tex_coord;
            varying vec4 v_color;

            void main() {
                vec2 zero_to_one = a_position / u_resolution;
                vec2 clip = zero_to_one * 2.0 - 1.0;
                gl_Position = vec4(clip * vec2(1.0, -1.0), 0.0, 1.0);
                v_tex_coord = a_tex_coord;
                v_color = a_color;
            }
            "#,
        )?;
        let fragment_shader = compile_shader(
            &gl,
            WebGlRenderingContext::FRAGMENT_SHADER,
            r#"
            precision mediump float;

            uniform sampler2D u_texture;
            uniform bool u_repeat;
            uniform vec2 u_source_scale;
            varying vec2 v_tex_coord;
            varying vec4 v_color;

            void main() {
                vec2 uv = u_repeat ? fract(v_tex_coord) : v_tex_coord;
                vec4 source = texture2D(u_texture, uv) * v_color;
                gl_FragColor = vec4(source.rgb * u_source_scale.x, source.a * u_source_scale.y);
            }
            "#,
        )?;
        let program = link_program(&gl, &vertex_shader, &fragment_shader)?;
        let vertex_buffer = gl
            .create_buffer()
            .ok_or_else(|| anyhow::anyhow!("failed to create sprite vertex buffer"))?;
        let index_buffer = gl
            .create_buffer()
            .ok_or_else(|| anyhow::anyhow!("failed to create sprite index buffer"))?;
        let position_location = attrib_location(&gl, &program, "a_position")?;
        let tex_coord_location = attrib_location(&gl, &program, "a_tex_coord")?;
        let color_location = attrib_location(&gl, &program, "a_color")?;
        let resolution_uniform = uniform_location(&gl, &program, "u_resolution")?;
        let repeat_uniform = uniform_location(&gl, &program, "u_repeat")?;
        let source_scale_uniform = uniform_location(&gl, &program, "u_source_scale")?;

        gl.use_program(Some(&program));
        gl.disable(WebGlRenderingContext::SCISSOR_TEST);

        Ok(Self {
            gl,
            program,
            vertex_buffer,
            index_buffer,
            vertex_buffer_capacity_bytes: 0,
            index_buffer_capacity_bytes: 0,
            position_location,
            tex_coord_location,
            color_location,
            resolution_uniform,
            repeat_uniform,
            source_scale_uniform,
            blend_cache: BlendStateCache::default(),
            scissor_cache: ScissorStateCache::default(),
            image_textures: HashMap::new(),
            glyph_textures: HashMap::new(),
        })
    }

    pub(crate) fn backend_caps(&self) -> RendererBackendCaps {
        let size = self
            .gl
            .get_parameter(WebGlRenderingContext::MAX_TEXTURE_SIZE)
            .ok()
            .and_then(|value| value.as_f64())
            .map(|value| value.max(1.0) as u32)
            .unwrap_or(4096);
        RendererBackendCaps {
            max_texture_size: engine_core::uvec2(size, size),
        }
    }

    pub(crate) fn render(&mut self, renderer: &mut Renderer) -> anyhow::Result<RenderStats> {
        self.begin_frame();
        self.clear(renderer.clear_color());
        let primitives = renderer.render_primitives();
        if primitives.is_empty() {
            self.prune_textures(&HashSet::new(), &HashSet::new());
            return Ok(RenderStats::default());
        }
        let frame = engine_gl::build_render_batches(&primitives, GlCapabilities::fallback());

        self.gl.use_program(Some(&self.program));
        self.gl.bind_buffer(
            WebGlRenderingContext::ARRAY_BUFFER,
            Some(&self.vertex_buffer),
        );
        self.gl.bind_buffer(
            WebGlRenderingContext::ELEMENT_ARRAY_BUFFER,
            Some(&self.index_buffer),
        );
        self.gl.enable_vertex_attrib_array(self.position_location);
        self.gl.enable_vertex_attrib_array(self.tex_coord_location);
        self.gl.enable_vertex_attrib_array(self.color_location);
        let stride = (FLOATS_PER_VERTEX * std::mem::size_of::<f32>()) as i32;
        self.gl.uniform2f(
            Some(&self.resolution_uniform),
            self.gl.drawing_buffer_width() as f32,
            self.gl.drawing_buffer_height() as f32,
        );

        self.upload_vertices(&frame.vertices);
        self.upload_indices(&frame.indices);
        let mut texture_uploads = 0;
        let mut live_images = HashSet::new();
        let mut live_glyphs = HashSet::new();
        for batch in &frame.batches {
            match &batch.texture {
                BatchTexture::Image(_) => {
                    live_images.insert((batch.texture.key(), batch.key.filter));
                }
                BatchTexture::PaletteVariant { .. } => {
                    live_images.insert((batch.texture.key(), batch.key.filter));
                }
                BatchTexture::GlyphAtlas(page) => {
                    live_glyphs.insert((page.id, batch.key.filter));
                }
            }
            let (texture, uploaded) =
                self.ensure_batch_texture(&batch.texture, batch.key.filter)?;
            if uploaded {
                texture_uploads += 1;
            }
            self.gl
                .bind_texture(WebGlRenderingContext::TEXTURE_2D, Some(&texture));
            self.gl.uniform1i(
                Some(&self.repeat_uniform),
                i32::from(batch.key.wrap == engine_core::TextureWrap::Repeat),
            );
            let source_scale = apply_batch_render_state(
                &self.gl,
                &mut self.blend_cache,
                &mut self.scissor_cache,
                batch.key.state,
            );
            self.apply_source_scale(source_scale);
            let vertex_offset =
                (batch.start_vertex * FLOATS_PER_VERTEX * std::mem::size_of::<f32>()) as i32;
            self.gl.vertex_attrib_pointer_with_i32(
                self.position_location,
                2,
                WebGlRenderingContext::FLOAT,
                false,
                stride,
                vertex_offset,
            );
            self.gl.vertex_attrib_pointer_with_i32(
                self.tex_coord_location,
                2,
                WebGlRenderingContext::FLOAT,
                false,
                stride,
                vertex_offset + 2 * std::mem::size_of::<f32>() as i32,
            );
            self.gl.vertex_attrib_pointer_with_i32(
                self.color_location,
                4,
                WebGlRenderingContext::FLOAT,
                false,
                stride,
                vertex_offset + 4 * std::mem::size_of::<f32>() as i32,
            );
            self.gl.draw_elements_with_i32(
                WebGlRenderingContext::TRIANGLES,
                batch.index_count as i32,
                WebGlRenderingContext::UNSIGNED_SHORT,
                (batch.start_index * std::mem::size_of::<u16>()) as i32,
            );
        }
        self.prune_textures(&live_images, &live_glyphs);
        Ok(RenderStats {
            extracted_quads: frame.stats.extracted_quads,
            batches: frame.stats.batches,
            draw_calls: frame.stats.draw_calls,
            texture_uploads,
            buffer_uploads: frame.stats.buffer_uploads,
            uploaded_vertex_bytes: frame.stats.uploaded_vertex_bytes,
            path: match frame.stats.path {
                RenderPathStats::DynamicVertex => engine_core::RenderPath::DynamicVertex,
                RenderPathStats::Advanced => engine_core::RenderPath::Advanced,
            },
        })
    }

    fn clear(&self, color: engine_core::Color) {
        self.gl.clear_color(color.r, color.g, color.b, color.a);
        self.gl.clear(WebGlRenderingContext::COLOR_BUFFER_BIT);
    }

    fn begin_frame(&mut self) {
        self.gl.viewport(
            0,
            0,
            self.gl.drawing_buffer_width(),
            self.gl.drawing_buffer_height(),
        );
        self.scissor_cache.disable(&self.gl);
        self.scissor_cache.invalidate();
        self.blend_cache.invalidate();
    }

    fn apply_source_scale(&self, scale: SourceScale) {
        self.gl
            .uniform2f(Some(&self.source_scale_uniform), scale.rgb, scale.alpha);
    }

    fn upload_vertices(&mut self, vertices: &[f32]) {
        let used_bytes = std::mem::size_of_val(vertices);
        if used_bytes > self.vertex_buffer_capacity_bytes {
            self.gl.buffer_data_with_i32(
                WebGlRenderingContext::ARRAY_BUFFER,
                used_bytes as i32,
                WebGlRenderingContext::STREAM_DRAW,
            );
            self.vertex_buffer_capacity_bytes = used_bytes;
        }
        let vertex_array = unsafe { Float32Array::view(vertices) };
        self.gl.buffer_sub_data_with_i32_and_array_buffer_view(
            WebGlRenderingContext::ARRAY_BUFFER,
            0,
            &vertex_array,
        );
    }

    fn upload_indices(&mut self, indices: &[u16]) {
        let used_bytes = std::mem::size_of_val(indices);
        if used_bytes > self.index_buffer_capacity_bytes {
            self.gl.buffer_data_with_i32(
                WebGlRenderingContext::ELEMENT_ARRAY_BUFFER,
                used_bytes as i32,
                WebGlRenderingContext::STREAM_DRAW,
            );
            self.index_buffer_capacity_bytes = used_bytes;
        }
        let index_array = unsafe { Uint16Array::view(indices) };
        self.gl.buffer_sub_data_with_i32_and_array_buffer_view(
            WebGlRenderingContext::ELEMENT_ARRAY_BUFFER,
            0,
            &index_array,
        );
    }

    fn ensure_batch_texture(
        &mut self,
        texture: &BatchTexture,
        filter: TextureFilter,
    ) -> anyhow::Result<(WebGlTexture, bool)> {
        match texture {
            BatchTexture::Image(snapshot) => {
                let key = (texture.key(), filter);
                let mut uploaded = false;
                if !self.image_textures.contains_key(&key) {
                    let texture = self.create_texture(filter)?;
                    self.upload_texture(
                        &texture,
                        snapshot.width,
                        snapshot.height,
                        snapshot.pixels.as_ref(),
                        "sprite texture",
                    )?;
                    self.image_textures.insert(
                        key.clone(),
                        VersionedTexture {
                            version: None,
                            texture,
                        },
                    );
                    uploaded = true;
                }
                self.image_textures
                    .get(&key)
                    .map(|entry| entry.texture.clone())
                    .map(|texture| (texture, uploaded))
                    .ok_or_else(|| anyhow::anyhow!("image texture cache insert failed"))
            }
            BatchTexture::PaletteVariant { snapshot, version } => {
                let key = (texture.key(), filter);
                let needs_upload = self
                    .image_textures
                    .get(&key)
                    .map(|entry| entry.version != Some(*version))
                    .unwrap_or(true);
                if needs_upload {
                    let web_texture = self
                        .image_textures
                        .get(&key)
                        .map(|entry| entry.texture.clone())
                        .unwrap_or(self.create_texture(filter)?);
                    self.upload_texture(
                        &web_texture,
                        snapshot.width,
                        snapshot.height,
                        snapshot.pixels.as_ref(),
                        "palette variant texture",
                    )?;
                    self.image_textures.insert(
                        key.clone(),
                        VersionedTexture {
                            version: Some(*version),
                            texture: web_texture,
                        },
                    );
                }
                self.image_textures
                    .get(&key)
                    .map(|entry| entry.texture.clone())
                    .map(|texture| (texture, needs_upload))
                    .ok_or_else(|| anyhow::anyhow!("palette texture cache insert failed"))
            }
            BatchTexture::GlyphAtlas(page) => {
                let key = (page.id, filter);
                let needs_upload = self
                    .glyph_textures
                    .get(&key)
                    .map(|cached| cached.version != page.version)
                    .unwrap_or(true);
                if needs_upload {
                    let texture = self
                        .glyph_textures
                        .get(&key)
                        .map(|cached| cached.texture.clone())
                        .unwrap_or(self.create_texture(filter)?);
                    self.upload_texture(
                        &texture,
                        page.width,
                        page.height,
                        page.pixels.as_ref(),
                        "glyph atlas texture",
                    )?;
                    self.glyph_textures.insert(
                        key,
                        GlyphTexture {
                            version: page.version,
                            texture,
                        },
                    );
                }
                self.glyph_textures
                    .get(&key)
                    .map(|cached| cached.texture.clone())
                    .map(|texture| (texture, needs_upload))
                    .ok_or_else(|| anyhow::anyhow!("glyph texture cache insert failed"))
            }
        }
    }

    fn prune_textures(
        &mut self,
        live_images: &HashSet<(BatchTextureKey, TextureFilter)>,
        live_glyphs: &HashSet<(u64, TextureFilter)>,
    ) {
        let gl = &self.gl;
        self.image_textures.retain(|key, cached| {
            if live_images.contains(key) {
                true
            } else {
                gl.delete_texture(Some(&cached.texture));
                false
            }
        });
        self.glyph_textures.retain(|key, cached| {
            if live_glyphs.contains(key) {
                true
            } else {
                gl.delete_texture(Some(&cached.texture));
                false
            }
        });
    }

    fn create_texture(&self, filter: TextureFilter) -> anyhow::Result<WebGlTexture> {
        let texture = self
            .gl
            .create_texture()
            .ok_or_else(|| anyhow::anyhow!("failed to create WebGL texture"))?;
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
        let filter = match filter {
            TextureFilter::Nearest => WebGlRenderingContext::NEAREST,
            TextureFilter::Linear => WebGlRenderingContext::LINEAR,
        } as i32;
        self.gl.tex_parameteri(
            WebGlRenderingContext::TEXTURE_2D,
            WebGlRenderingContext::TEXTURE_MIN_FILTER,
            filter,
        );
        self.gl.tex_parameteri(
            WebGlRenderingContext::TEXTURE_2D,
            WebGlRenderingContext::TEXTURE_MAG_FILTER,
            filter,
        );
        Ok(texture)
    }

    fn upload_texture(
        &self,
        texture: &WebGlTexture,
        width: u32,
        height: u32,
        pixels: &[u8],
        label: &str,
    ) -> anyhow::Result<()> {
        self.gl
            .bind_texture(WebGlRenderingContext::TEXTURE_2D, Some(texture));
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
                Some(pixels),
            )
            .map_err(|error| js_error(&format!("failed to upload {label}"), error))?;
        Ok(())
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
