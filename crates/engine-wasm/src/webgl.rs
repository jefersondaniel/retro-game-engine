//! WebGL sprite renderer for the wasm host runner.
//!
//! This module translates retained framework render data into immediate WebGL
//! draws. It owns shader setup, texture caching, and sprite source-rect UV math;
//! framework renderer state remains in `engine-core`.

use engine_core::{
    host::{render_primitives_for_host, RendererOutputContext},
    project_logical_clip_to_physical_scissor, PhysicalScissorRect, ProjectionFit, RenderStats,
    Renderer, RendererBackendCaps, ScissorProjectionInput, UVec2,
};
use engine_gl::{GlCapabilities, RenderPathStats, FLOATS_PER_VERTEX};
use js_sys::{Array, Float32Array, Int32Array, Uint16Array};
use wasm_bindgen::JsCast;
use web_sys::{
    HtmlCanvasElement, WebGlBuffer, WebGlProgram, WebGlRenderingContext, WebGlShader,
    WebGlUniformLocation,
};

use crate::browser::{js_error, CanvasOutputLimits};

mod render_state;
mod texture_cache;

use render_state::{apply_batch_render_state, BlendStateCache, ScissorStateCache, SourceScale};
use texture_cache::{LiveTextures, TextureCache};

const MAX_LOGICAL_VIEWPORT_SIDE: u32 = 16_384;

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
    color_add_location: u32,
    color_fx_location: u32,
    resolution_uniform: WebGlUniformLocation,
    repeat_uniform: WebGlUniformLocation,
    source_scale_uniform: WebGlUniformLocation,
    blend_cache: BlendStateCache,
    scissor_cache: ScissorStateCache,
    texture_cache: TextureCache,
    max_texture_size: u32,
    output_limits: CanvasOutputLimits,
    diagnostics: BrowserGlDiagnostics,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[allow(dead_code)]
pub(crate) struct BrowserGlDiagnostics {
    pub webgl_limit_queries: u32,
    pub effective_scissor_changes: u32,
    pub render_batches: u32,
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
            attribute vec3 a_color_add;
            attribute vec2 a_color_fx;
            uniform vec2 u_resolution;
            varying vec2 v_tex_coord;
            varying vec4 v_color;
            varying vec3 v_color_add;
            varying vec2 v_color_fx;

            void main() {
                vec2 zero_to_one = a_position / u_resolution;
                vec2 clip = zero_to_one * 2.0 - 1.0;
                gl_Position = vec4(clip * vec2(1.0, -1.0), 0.0, 1.0);
                v_tex_coord = a_tex_coord;
                v_color = a_color;
                v_color_add = a_color_add;
                v_color_fx = a_color_fx;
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
            varying vec3 v_color_add;
            varying vec2 v_color_fx;

            void main() {
                vec2 uv = u_repeat ? fract(v_tex_coord) : v_tex_coord;
                vec4 sampled = texture2D(u_texture, uv);
                float desaturate = clamp(v_color_fx.y, 0.0, 1.0);
                float luma = dot(sampled.rgb, vec3(0.299, 0.587, 0.114));
                vec3 rgb = mix(sampled.rgb, vec3(luma), desaturate);
                rgb = rgb * v_color.rgb + v_color_add;
                rgb = mix(rgb, vec3(1.0) - rgb, clamp(v_color_fx.x, 0.0, 1.0));
                vec4 source = clamp(vec4(rgb, sampled.a * v_color.a), 0.0, 1.0);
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
        let color_add_location = attrib_location(&gl, &program, "a_color_add")?;
        let color_fx_location = attrib_location(&gl, &program, "a_color_fx")?;
        let resolution_uniform = uniform_location(&gl, &program, "u_resolution")?;
        let repeat_uniform = uniform_location(&gl, &program, "u_repeat")?;
        let source_scale_uniform = uniform_location(&gl, &program, "u_source_scale")?;

        gl.use_program(Some(&program));
        gl.disable(WebGlRenderingContext::SCISSOR_TEST);

        let queried_limits = query_webgl_limits(&gl);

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
            color_add_location,
            color_fx_location,
            resolution_uniform,
            repeat_uniform,
            source_scale_uniform,
            blend_cache: BlendStateCache::default(),
            scissor_cache: ScissorStateCache::default(),
            texture_cache: TextureCache::default(),
            max_texture_size: queried_limits.max_texture_size,
            output_limits: queried_limits.output_limits,
            diagnostics: BrowserGlDiagnostics {
                webgl_limit_queries: 1,
                ..BrowserGlDiagnostics::default()
            },
        })
    }

    pub(crate) fn backend_caps(&self) -> RendererBackendCaps {
        RendererBackendCaps {
            max_texture_size: engine_core::uvec2(self.max_texture_size, self.max_texture_size),
            max_logical_viewport_size: engine_core::uvec2(
                MAX_LOGICAL_VIEWPORT_SIDE,
                MAX_LOGICAL_VIEWPORT_SIDE,
            ),
        }
    }

    pub(crate) fn output_limits(&self) -> CanvasOutputLimits {
        self.output_limits
    }

    #[allow(dead_code)]
    pub(crate) fn diagnostics(&self) -> BrowserGlDiagnostics {
        self.diagnostics
    }

    pub(crate) fn render(
        &mut self,
        renderer: &mut Renderer,
        physical_output_size: UVec2,
    ) -> anyhow::Result<RenderStats> {
        let viewport = renderer.viewport();
        let frame_viewport = FrameViewport::new(viewport, physical_output_size);
        self.begin_frame();
        self.clear(renderer.clear_color());
        let primitives = render_primitives_for_host(
            renderer,
            RendererOutputContext::from_projection_fit(frame_viewport.fit),
        );
        if primitives.is_empty() || frame_viewport.fit.is_empty() {
            self.texture_cache.prune(&self.gl, &LiveTextures::default());
            return Ok(RenderStats::default());
        }
        let frame = engine_gl::build_render_batches(&primitives, GlCapabilities::fallback());
        self.diagnostics.render_batches = frame.stats.batches;

        self.gl.use_program(Some(&self.program));
        frame_viewport.apply_viewport(&self.gl);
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
        self.gl.enable_vertex_attrib_array(self.color_add_location);
        self.gl.enable_vertex_attrib_array(self.color_fx_location);
        let stride = (FLOATS_PER_VERTEX * std::mem::size_of::<f32>()) as i32;
        self.gl.uniform2f(
            Some(&self.resolution_uniform),
            frame_viewport.logical_size().x as f32,
            frame_viewport.logical_size().y as f32,
        );

        self.upload_vertices(&frame.vertices);
        self.upload_indices(&frame.indices);
        let mut texture_uploads = 0;
        let mut glyph_uploads_remaining = 2;
        let mut live_textures = LiveTextures::default();
        for batch in &frame.batches {
            live_textures.mark(&batch.texture, batch.key.filter);
            let (texture, uploaded) = self.texture_cache.ensure_batch_texture(
                &self.gl,
                &batch.texture,
                batch.key.filter,
                &mut glyph_uploads_remaining,
            )?;
            if uploaded {
                texture_uploads += 1;
            }
            let Some(texture) = texture else {
                continue;
            };
            self.gl
                .bind_texture(WebGlRenderingContext::TEXTURE_2D, Some(&texture));
            self.gl.uniform1i(
                Some(&self.repeat_uniform),
                i32::from(batch.key.wrap == engine_core::TextureWrap::Repeat),
            );
            let Some(scissor) = frame_viewport.batch_scissor(batch.key.state.clip) else {
                continue;
            };
            let source_scale = apply_batch_render_state(
                &self.gl,
                &mut self.blend_cache,
                &mut self.scissor_cache,
                batch.key.state,
                scissor,
            );
            self.diagnostics.effective_scissor_changes = self.scissor_cache.change_count();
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
            self.gl.vertex_attrib_pointer_with_i32(
                self.color_add_location,
                3,
                WebGlRenderingContext::FLOAT,
                false,
                stride,
                vertex_offset + 8 * std::mem::size_of::<f32>() as i32,
            );
            self.gl.vertex_attrib_pointer_with_i32(
                self.color_fx_location,
                2,
                WebGlRenderingContext::FLOAT,
                false,
                stride,
                vertex_offset + 11 * std::mem::size_of::<f32>() as i32,
            );
            self.gl.draw_elements_with_i32(
                WebGlRenderingContext::TRIANGLES,
                batch.index_count as i32,
                WebGlRenderingContext::UNSIGNED_SHORT,
                (batch.start_index * std::mem::size_of::<u16>()) as i32,
            );
        }
        self.texture_cache.prune(&self.gl, &live_textures);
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

    pub(crate) fn reset_cached_gpu_state(&mut self) {
        self.texture_cache.clear(&self.gl);
        self.vertex_buffer_capacity_bytes = 0;
        self.index_buffer_capacity_bytes = 0;
        let queried_limits = query_webgl_limits(&self.gl);
        self.max_texture_size = queried_limits.max_texture_size;
        self.output_limits = queried_limits.output_limits;
        self.diagnostics.webgl_limit_queries += 1;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct QueriedWebGlLimits {
    max_texture_size: u32,
    output_limits: CanvasOutputLimits,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct RawWebGlOutputLimits {
    max_texture_size: Option<u32>,
    max_renderbuffer_size: Option<u32>,
    max_viewport_dims: Option<UVec2>,
}

fn query_webgl_limits(gl: &WebGlRenderingContext) -> QueriedWebGlLimits {
    normalize_webgl_output_limits(RawWebGlOutputLimits {
        max_texture_size: scalar_limit_parameter(gl, WebGlRenderingContext::MAX_TEXTURE_SIZE),
        max_renderbuffer_size: scalar_limit_parameter(
            gl,
            WebGlRenderingContext::MAX_RENDERBUFFER_SIZE,
        ),
        max_viewport_dims: viewport_dims_parameter(gl),
    })
}

fn normalize_webgl_output_limits(raw: RawWebGlOutputLimits) -> QueriedWebGlLimits {
    let max_texture_size = raw.max_texture_size.unwrap_or(4096).max(1);
    let max_renderbuffer_size = raw
        .max_renderbuffer_size
        .filter(|size| *size > 0)
        .unwrap_or(max_texture_size)
        .max(1);
    let max_viewport_dims = raw
        .max_viewport_dims
        .filter(|size| size.x > 0 && size.y > 0)
        .unwrap_or(UVec2::splat(max_texture_size));
    let output_max_size = UVec2::new(
        max_texture_size
            .min(max_renderbuffer_size)
            .min(max_viewport_dims.x),
        max_texture_size
            .min(max_renderbuffer_size)
            .min(max_viewport_dims.y),
    )
    .max(UVec2::ONE);

    QueriedWebGlLimits {
        max_texture_size,
        output_limits: CanvasOutputLimits::with_max_size(output_max_size),
    }
}

fn scalar_limit_parameter(gl: &WebGlRenderingContext, parameter: u32) -> Option<u32> {
    gl.get_parameter(parameter)
        .ok()
        .and_then(|value| value.as_f64())
        .filter(|value| value.is_finite() && *value > 0.0)
        .map(|value| value.min(u32::MAX as f64) as u32)
}

fn viewport_dims_parameter(gl: &WebGlRenderingContext) -> Option<UVec2> {
    gl.get_parameter(WebGlRenderingContext::MAX_VIEWPORT_DIMS)
        .ok()
        .and_then(viewport_dims_from_js)
}

fn viewport_dims_from_js(value: wasm_bindgen::JsValue) -> Option<UVec2> {
    if value.is_instance_of::<Int32Array>() {
        let array = Int32Array::from(value);
        return viewport_dims_from_array(array.length(), |index| array.get_index(index) as f64);
    }
    if Array::is_array(&value) {
        let array = Array::from(&value);
        return viewport_dims_from_array(array.length(), |index| {
            array.get(index).as_f64().unwrap_or(0.0)
        });
    }
    None
}

fn viewport_dims_from_array(length: u32, value_at: impl Fn(u32) -> f64) -> Option<UVec2> {
    if length < 2 {
        return None;
    }
    let width = value_at(0);
    let height = value_at(1);
    if width.is_finite() && width > 0.0 && height.is_finite() && height > 0.0 {
        Some(UVec2::new(
            width.min(u32::MAX as f64) as u32,
            height.min(u32::MAX as f64) as u32,
        ))
    } else {
        None
    }
}

#[derive(Debug, Clone, Copy)]
struct FrameViewport {
    viewport: engine_core::ViewportConfig,
    fit: ProjectionFit,
}

impl FrameViewport {
    fn new(viewport: engine_core::ViewportConfig, physical_output_size: UVec2) -> Self {
        Self {
            viewport,
            fit: viewport.fit_to_physical_output(physical_output_size),
        }
    }

    fn logical_size(self) -> UVec2 {
        self.viewport.size
    }

    fn apply_viewport(self, gl: &WebGlRenderingContext) {
        let rect = self.fit.content_rect_physical();
        gl.viewport(
            rect.x,
            gl.drawing_buffer_height() - rect.y - rect.height as i32,
            rect.width as i32,
            rect.height as i32,
        );
    }

    fn batch_scissor(
        self,
        logical_clip: Option<engine_core::RenderClipRect>,
    ) -> Option<Option<PhysicalScissorRect>> {
        match logical_clip {
            Some(logical_clip) => {
                project_logical_clip_to_physical_scissor(ScissorProjectionInput {
                    logical_clip,
                    fit: self.fit,
                    physical_output_size: self.fit.physical_output_size,
                })
                .map(Some)
            }
            None => Some(Some(self.fit.content_rect_physical())),
        }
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

#[cfg(test)]
mod tests {
    use super::*;
    use engine_core::uvec2;

    #[test]
    fn output_limits_use_renderbuffer_and_viewport_without_shrinking_texture_caps() {
        let limits = normalize_webgl_output_limits(RawWebGlOutputLimits {
            max_texture_size: Some(8192),
            max_renderbuffer_size: Some(4096),
            max_viewport_dims: Some(uvec2(2048, 3072)),
        });

        assert_eq!(limits.max_texture_size, 8192);
        assert_eq!(limits.output_limits.max_size, uvec2(2048, 3072));
    }

    #[test]
    fn malformed_output_limits_fall_back_to_safe_values() {
        let limits = normalize_webgl_output_limits(RawWebGlOutputLimits {
            max_texture_size: None,
            max_renderbuffer_size: Some(0),
            max_viewport_dims: Some(UVec2::ZERO),
        });

        assert_eq!(limits.max_texture_size, 4096);
        assert_eq!(limits.output_limits.max_size, uvec2(4096, 4096));
    }

    #[test]
    fn viewport_dim_parser_rejects_short_or_invalid_values() {
        assert_eq!(viewport_dims_from_array(1, |_| 4096.0), None);
        assert_eq!(
            viewport_dims_from_array(2, |index| if index == 0 { -1.0 } else { 4096.0 }),
            None
        );
        assert_eq!(
            viewport_dims_from_array(2, |index| if index == 0 { 800.0 } else { 600.0 }),
            Some(uvec2(800, 600))
        );
    }
}
