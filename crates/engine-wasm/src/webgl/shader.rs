//! WebGL shader programs (one per `ShaderVariant`) and the descriptor-driven
//! vertex layout they share.
//!
//! This module compiles the shared GLSL ES 1.00 sources from `engine-gl` for
//! every general variant at startup, and for an untinted one (ADR 0086) when
//! a batch first asks for it, so startup compiles no more programs than
//! before they existed; if the browser refuses one, its general twin draws
//! instead, with the same pixels. It binds attribute locations to the shared contract
//! order before linking, and applies the standard vertex layout for each draw.
//! Attribute byte offsets come from `STANDARD_VERTEX_LAYOUT`; draw-time
//! `vertex_base` is folded into those offsets because WebGL1 has no
//! `drawElementsBaseVertex`. Uniform values are program state, so each program
//! receives the frame resolution, current source scale, current layer transform,
//! current layer color, and (repeat programs) current repeat rectangle when
//! selected.

use engine_core::{LayerColor, UVec2};
use engine_gl::{
    shader_source, LayerTransform, RepeatUniforms, ShaderDialect, ShaderVariant, SourceScale,
    VertexAttribute, VertexBase, VertexComponentType, STANDARD_SHADER_CONTRACT,
    STANDARD_VERTEX_LAYOUT,
};
use web_sys::{WebGlProgram, WebGlRenderingContext, WebGlShader, WebGlUniformLocation};

pub(super) struct ShaderPrograms {
    /// One slot per variant, by `ShaderVariant::index`.
    programs: Vec<ProgramSlot>,
    current: Option<ShaderVariant>,
    resolution: UVec2,
    source_scale: SourceScale,
    layer_transform: LayerTransform,
    layer_color: LayerColor,
    repeat: RepeatUniforms,
    last_vertex_base: Option<VertexBase>,
    frame_attribute_applications: u32,
}

/// A variant's program, if it has one yet.
enum ProgramSlot {
    Compiled(VariantProgram),
    /// An untinted variant no batch has drawn with yet.
    NotCompiled,
    /// An untinted variant the browser failed to compile or link; its
    /// general twin draws instead.
    Refused,
}

struct VariantProgram {
    program: WebGlProgram,
    resolution: WebGlUniformLocation,
    layer_x: WebGlUniformLocation,
    layer_y: WebGlUniformLocation,
    /// Every program but the untinted ones declares these.
    source_scale: Option<WebGlUniformLocation>,
    layer_multiply: Option<WebGlUniformLocation>,
    /// Only color effects programs declare it.
    layer_add: Option<WebGlUniformLocation>,
    layer_fx: Option<WebGlUniformLocation>,
    /// Only repeat programs declare them; `repeat_axes` is set with
    /// `repeat_rect`.
    repeat_rect: Option<WebGlUniformLocation>,
    repeat_axes: Option<WebGlUniformLocation>,
    repeat_seams: Option<WebGlUniformLocation>,
    applied_resolution: Option<UVec2>,
    applied_source_scale: Option<SourceScale>,
    applied_layer_transform: Option<LayerTransform>,
    applied_layer_color: Option<LayerColor>,
    applied_repeat: Option<RepeatUniforms>,
}

impl ShaderPrograms {
    pub(super) fn new(gl: &WebGlRenderingContext) -> anyhow::Result<Self> {
        let mut programs = Self {
            programs: Vec::with_capacity(ShaderVariant::COUNT),
            current: None,
            resolution: UVec2::ONE,
            source_scale: SourceScale::ONE,
            layer_transform: LayerTransform::IDENTITY,
            layer_color: LayerColor::identity(),
            repeat: RepeatUniforms::WHOLE,
            last_vertex_base: None,
            frame_attribute_applications: 0,
        };
        for variant in ShaderVariant::ALL {
            if !variant.compiles_at_startup() {
                programs.programs.push(ProgramSlot::NotCompiled);
                continue;
            }
            match VariantProgram::new(gl, variant) {
                Ok(program) => programs.programs.push(ProgramSlot::Compiled(program)),
                Err(error) => {
                    programs.delete_with_current_context(gl);
                    return Err(error);
                }
            }
        }
        Ok(programs)
    }

    pub(super) fn delete_with_current_context(&mut self, gl: &WebGlRenderingContext) {
        gl.use_program(None);
        for slot in self.programs.drain(..) {
            if let ProgramSlot::Compiled(program) = slot {
                gl.delete_program(Some(&program.program));
            }
        }
        self.current = None;
        self.last_vertex_base = None;
    }

    /// Disable every standard attribute, before a pass that draws with
    /// other buffers; `bind_for_frame` enables them again.
    pub(super) fn unbind_attributes(&self, gl: &WebGlRenderingContext) {
        for location in 0..STANDARD_SHADER_CONTRACT.attributes.len() as u32 {
            gl.disable_vertex_attrib_array(location);
        }
    }

    /// Start a frame: no program is selected until the plan's first
    /// `StateCommand::Program`, which precedes every first draw.
    pub(super) fn bind_for_frame(&mut self, gl: &WebGlRenderingContext, logical_size: UVec2) {
        self.resolution = logical_size;
        self.current = None;
        gl.active_texture(WebGlRenderingContext::TEXTURE0);
        for location in 0..STANDARD_SHADER_CONTRACT.attributes.len() as u32 {
            gl.enable_vertex_attrib_array(location);
        }
    }

    pub(super) fn use_variant(
        &mut self,
        gl: &WebGlRenderingContext,
        variant: ShaderVariant,
    ) -> bool {
        let variant = self.compiled(gl, variant);
        if self.current == Some(variant) {
            return false;
        }
        let program = compiled_program(&mut self.programs, variant);
        gl.use_program(Some(&program.program));
        if program.applied_resolution != Some(self.resolution) {
            gl.uniform2f(
                Some(&program.resolution),
                self.resolution.x as f32,
                self.resolution.y as f32,
            );
            program.applied_resolution = Some(self.resolution);
        }
        program.apply_source_scale(gl, self.source_scale);
        program.apply_layer_transform(gl, self.layer_transform);
        program.apply_layer_color(gl, self.layer_color);
        program.apply_repeat(gl, self.repeat);
        self.current = Some(variant);
        true
    }

    /// `variant`, compiled now if it is an untinted one drawn for the first
    /// time, or its general twin if the browser refused it.
    fn compiled(&mut self, gl: &WebGlRenderingContext, variant: ShaderVariant) -> ShaderVariant {
        let slot = &mut self.programs[variant.index()];
        match slot {
            ProgramSlot::Compiled(_) => variant,
            ProgramSlot::Refused => variant.with_untinted(false),
            ProgramSlot::NotCompiled => match VariantProgram::new(gl, variant) {
                Ok(program) => {
                    *slot = ProgramSlot::Compiled(program);
                    // Compiling made the new program current.
                    self.current = None;
                    variant
                }
                Err(error) => {
                    engine_core::log::warn!(
                        "the untinted program {variant:?} failed; its general twin draws instead: {error:#}"
                    );
                    *slot = ProgramSlot::Refused;
                    self.current = None;
                    drain_errors(gl);
                    variant.with_untinted(false)
                }
            },
        }
    }

    /// Returns whether the current program's uniform changed.
    pub(super) fn set_repeat(
        &mut self,
        gl: &WebGlRenderingContext,
        repeat: RepeatUniforms,
    ) -> bool {
        self.repeat = repeat;
        match self.current {
            Some(variant) => compiled_program(&mut self.programs, variant).apply_repeat(gl, repeat),
            None => false,
        }
    }

    /// Returns whether the current program's uniform changed.
    pub(super) fn set_layer_transform(
        &mut self,
        gl: &WebGlRenderingContext,
        transform: LayerTransform,
    ) -> bool {
        self.layer_transform = transform;
        match self.current {
            Some(variant) => {
                compiled_program(&mut self.programs, variant).apply_layer_transform(gl, transform)
            }
            None => false,
        }
    }

    /// Returns whether the current program's uniforms changed.
    pub(super) fn set_layer_color(
        &mut self,
        gl: &WebGlRenderingContext,
        color: LayerColor,
    ) -> bool {
        self.layer_color = color;
        match self.current {
            Some(variant) => {
                compiled_program(&mut self.programs, variant).apply_layer_color(gl, color)
            }
            None => false,
        }
    }

    /// Returns whether the current program's uniform changed.
    pub(super) fn set_source_scale(
        &mut self,
        gl: &WebGlRenderingContext,
        scale: SourceScale,
    ) -> bool {
        self.source_scale = scale;
        match self.current {
            Some(variant) => {
                compiled_program(&mut self.programs, variant).apply_source_scale(gl, scale)
            }
            None => false,
        }
    }

    pub(super) fn apply_vertex_layout(
        &mut self,
        gl: &WebGlRenderingContext,
        vertex_base: VertexBase,
    ) -> anyhow::Result<()> {
        if self.last_vertex_base == Some(vertex_base) {
            return Ok(());
        }
        for (location, descriptor) in STANDARD_VERTEX_LAYOUT.attributes().iter().enumerate() {
            let pointer = attribute_pointer_for(*descriptor, vertex_base.get() as usize);
            gl.vertex_attrib_pointer_with_i32(
                location as u32,
                pointer.components as i32,
                pointer.webgl_component_type,
                pointer.normalized,
                pointer.stride_bytes as i32,
                pointer.offset_bytes as i32,
            );
            self.frame_attribute_applications += 1;
        }
        self.last_vertex_base = Some(vertex_base);
        Ok(())
    }

    /// The vertex buffer changed, so the next draw must set attribute pointers.
    pub(super) fn forget_vertex_base(&mut self) {
        self.last_vertex_base = None;
    }

    pub(super) fn invalidate_attribute_cache(&mut self) {
        self.last_vertex_base = None;
        self.current = None;
    }

    pub(super) fn reset_frame_diagnostics(&mut self) {
        self.frame_attribute_applications = 0;
    }

    pub(super) fn attribute_applications(&self) -> u32 {
        self.frame_attribute_applications
    }
}

/// How many queued GL errors a refusal reads off at most: a lost context
/// reports one on every call, and must not keep the loop going.
const MOST_ERRORS_DRAINED: usize = 16;

/// Read off the GL errors a refused program left (out of memory, a browser
/// quirk): the next upload checks `get_error` for its own, and would fail the
/// frame on an error the fallback already dealt with.
///
/// `getError` waits for the GPU process, which is why the frame reads it
/// only where storage is allocated. A refusal happens at most once per
/// variant and context, so reading it here costs no frame anything.
fn drain_errors(gl: &WebGlRenderingContext) {
    for _ in 0..MOST_ERRORS_DRAINED {
        if gl.get_error() == WebGlRenderingContext::NO_ERROR {
            break;
        }
    }
}

/// The program of `variant`, which `ShaderPrograms::compiled` returned.
fn compiled_program(programs: &mut [ProgramSlot], variant: ShaderVariant) -> &mut VariantProgram {
    match &mut programs[variant.index()] {
        ProgramSlot::Compiled(program) => program,
        ProgramSlot::NotCompiled | ProgramSlot::Refused => {
            unreachable!("{variant:?} has no program")
        }
    }
}

impl VariantProgram {
    fn new(gl: &WebGlRenderingContext, variant: ShaderVariant) -> anyhow::Result<Self> {
        let source = shader_source(ShaderDialect::GlslEs100, variant);
        let vertex_shader =
            compile_shader(gl, WebGlRenderingContext::VERTEX_SHADER, &source.vertex)?;
        let fragment_shader =
            match compile_shader(gl, WebGlRenderingContext::FRAGMENT_SHADER, &source.fragment) {
                Ok(shader) => shader,
                Err(error) => {
                    gl.delete_shader(Some(&vertex_shader));
                    return Err(error);
                }
            };
        let program = link_program(gl, &vertex_shader, &fragment_shader)?;
        let result = (|| -> anyhow::Result<Self> {
            let texture = uniform_location(gl, &program, "u_texture")?;
            gl.use_program(Some(&program));
            gl.uniform1i(Some(&texture), 0);
            // Only palette programs declare the page sampler; the others
            // would have it optimized away.
            if variant.palette {
                let palette = uniform_location(gl, &program, "u_palette")?;
                gl.uniform1i(Some(&palette), 1);
            }
            Ok(Self {
                program: program.clone(),
                resolution: uniform_location(gl, &program, "u_resolution")?,
                source_scale: if variant.untinted {
                    None
                } else {
                    Some(uniform_location(gl, &program, "u_source_scale")?)
                },
                layer_x: uniform_location(gl, &program, "u_layer_x")?,
                layer_y: uniform_location(gl, &program, "u_layer_y")?,
                layer_multiply: if variant.untinted {
                    None
                } else {
                    Some(uniform_location(gl, &program, "u_layer_multiply")?)
                },
                layer_fx: if variant.color_effects {
                    Some(uniform_location(gl, &program, "u_layer_fx")?)
                } else {
                    None
                },
                layer_add: if variant.color_effects {
                    Some(uniform_location(gl, &program, "u_layer_add")?)
                } else {
                    None
                },
                repeat_rect: if variant.repeat {
                    Some(uniform_location(gl, &program, "u_repeat_rect")?)
                } else {
                    None
                },
                repeat_axes: if variant.repeat {
                    Some(uniform_location(gl, &program, "u_repeat_axes")?)
                } else {
                    None
                },
                repeat_seams: if variant.seams {
                    Some(uniform_location(gl, &program, "u_repeat_seams")?)
                } else {
                    None
                },
                applied_resolution: None,
                applied_source_scale: None,
                applied_layer_transform: None,
                applied_layer_color: None,
                applied_repeat: None,
            })
        })();
        if result.is_err() {
            gl.delete_program(Some(&program));
        }
        result
    }

    fn apply_layer_transform(
        &mut self,
        gl: &WebGlRenderingContext,
        transform: LayerTransform,
    ) -> bool {
        if self.applied_layer_transform == Some(transform) {
            return false;
        }
        let [x0, x1, x2] = transform.x;
        let [y0, y1, y2] = transform.y;
        gl.uniform3f(Some(&self.layer_x), x0, x1, x2);
        gl.uniform3f(Some(&self.layer_y), y0, y1, y2);
        self.applied_layer_transform = Some(transform);
        true
    }

    fn apply_layer_color(&mut self, gl: &WebGlRenderingContext, color: LayerColor) -> bool {
        // An untinted program has no layer color: it draws only under the
        // identity.
        let Some(multiply_location) = &self.layer_multiply else {
            return false;
        };
        if self.applied_layer_color == Some(color) {
            return false;
        }
        let multiply = color.multiply_color();
        let add = color.add_color();
        gl.uniform4f(
            Some(multiply_location),
            multiply.r,
            multiply.g,
            multiply.b,
            multiply.a,
        );
        if let Some(location) = &self.layer_add {
            gl.uniform3f(Some(location), add.r, add.g, add.b);
        }
        if let Some(location) = &self.layer_fx {
            let [invert, desaturate, red, green] = engine_gl::layer_effects_uniform(color);
            gl.uniform4f(Some(location), invert, desaturate, red, green);
        }
        self.applied_layer_color = Some(color);
        true
    }

    fn apply_repeat(&mut self, gl: &WebGlRenderingContext, repeat: RepeatUniforms) -> bool {
        let Some(location) = &self.repeat_rect else {
            return false;
        };
        if self.applied_repeat == Some(repeat) {
            return false;
        }
        let [horizontal, vertical] = repeat.axes();
        let rect = repeat.rect;
        gl.uniform4f(Some(location), rect.x, rect.y, rect.width, rect.height);
        gl.uniform2f(self.repeat_axes.as_ref(), horizontal, vertical);
        let [across, down] = repeat.seams;
        gl.uniform2f(self.repeat_seams.as_ref(), across, down);
        self.applied_repeat = Some(repeat);
        true
    }

    fn apply_source_scale(&mut self, gl: &WebGlRenderingContext, scale: SourceScale) -> bool {
        let Some(location) = &self.source_scale else {
            return false;
        };
        if self.applied_source_scale == Some(scale) {
            return false;
        }
        gl.uniform2f(Some(location), scale.rgb, scale.alpha);
        self.applied_source_scale = Some(scale);
        true
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct AttributePointerDescriptor {
    pub(super) name: &'static str,
    pub(super) components: u8,
    pub(super) webgl_component_type: u32,
    pub(super) normalized: bool,
    pub(super) stride_bytes: usize,
    pub(super) offset_bytes: usize,
}

#[cfg(test)]
fn attribute_pointers_for_base(base_vertex: usize) -> Vec<AttributePointerDescriptor> {
    STANDARD_VERTEX_LAYOUT
        .attributes()
        .iter()
        .map(|attribute| attribute_pointer_for(*attribute, base_vertex))
        .collect()
}

fn attribute_pointer_for(
    attribute: VertexAttribute,
    base_vertex: usize,
) -> AttributePointerDescriptor {
    AttributePointerDescriptor {
        name: attribute.name,
        components: attribute.components,
        webgl_component_type: webgl_component_type(attribute.component_type),
        normalized: attribute.normalized,
        stride_bytes: STANDARD_VERTEX_LAYOUT.stride_bytes(),
        offset_bytes: attribute
            .byte_offset_for_base_vertex(base_vertex, STANDARD_VERTEX_LAYOUT.stride_bytes()),
    }
}

fn webgl_component_type(component_type: VertexComponentType) -> u32 {
    match component_type {
        VertexComponentType::F32 => WebGlRenderingContext::FLOAT,
    }
}

pub(super) fn compile_shader(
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
        let log = gl
            .get_shader_info_log(&shader)
            .unwrap_or_else(|| "unknown error".to_string());
        gl.delete_shader(Some(&shader));
        anyhow::bail!("shader compile failed: {log}")
    }
}

fn link_program(
    gl: &WebGlRenderingContext,
    vertex_shader: &WebGlShader,
    fragment_shader: &WebGlShader,
) -> anyhow::Result<WebGlProgram> {
    let Some(program) = gl.create_program() else {
        gl.delete_shader(Some(vertex_shader));
        gl.delete_shader(Some(fragment_shader));
        anyhow::bail!("failed to create shader program");
    };
    gl.attach_shader(&program, vertex_shader);
    gl.attach_shader(&program, fragment_shader);
    for (location, name) in STANDARD_SHADER_CONTRACT.attributes.iter().enumerate() {
        gl.bind_attrib_location(&program, location as u32, name);
    }
    gl.link_program(&program);
    gl.detach_shader(&program, vertex_shader);
    gl.detach_shader(&program, fragment_shader);
    gl.delete_shader(Some(vertex_shader));
    gl.delete_shader(Some(fragment_shader));
    if gl
        .get_program_parameter(&program, WebGlRenderingContext::LINK_STATUS)
        .as_bool()
        .unwrap_or(false)
    {
        Ok(program)
    } else {
        let log = gl
            .get_program_info_log(&program)
            .unwrap_or_else(|| "unknown error".to_string());
        gl.delete_program(Some(&program));
        anyhow::bail!("shader program link failed: {log}")
    }
}

fn uniform_location(
    gl: &WebGlRenderingContext,
    program: &WebGlProgram,
    name: &str,
) -> anyhow::Result<WebGlUniformLocation> {
    if !STANDARD_SHADER_CONTRACT.uniforms.contains(&name) {
        anyhow::bail!("uniform {name} is not in the shared shader contract");
    }
    gl.get_uniform_location(program, name)
        .ok_or_else(|| anyhow::anyhow!("shader uniform {name} was not found"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn every_variant_has_glsl_es_100_source() {
        for variant in ShaderVariant::ALL {
            let source = shader_source(ShaderDialect::GlslEs100, variant);
            assert!(source.vertex.contains("#define ATTRIBUTE attribute"));
            assert!(source.fragment.contains("precision mediump float"));
        }
    }

    #[test]
    fn attribute_locations_follow_the_layout_order() {
        let attributes = STANDARD_VERTEX_LAYOUT
            .attributes()
            .iter()
            .map(|attribute| attribute.name)
            .collect::<Vec<_>>();
        assert_eq!(attributes, STANDARD_SHADER_CONTRACT.attributes);
    }

    #[test]
    fn attribute_offsets_are_descriptor_derived_for_nonzero_vertex_base() {
        let first = attribute_pointers_for_base(0)
            .into_iter()
            .map(|pointer| (pointer.name, pointer.offset_bytes))
            .collect::<HashMap<_, _>>();
        let second = attribute_pointers_for_base(7)
            .into_iter()
            .map(|pointer| (pointer.name, pointer.offset_bytes))
            .collect::<HashMap<_, _>>();
        let stride = STANDARD_VERTEX_LAYOUT.stride_bytes();

        assert_eq!(first["a_position"], 0);
        assert_eq!(first["a_tex_coord"], 3 * std::mem::size_of::<f32>());
        assert_eq!(second["a_position"], 7 * stride);
        assert_eq!(
            second["a_color_fx"],
            7 * stride + 12 * std::mem::size_of::<f32>()
        );
    }
}
