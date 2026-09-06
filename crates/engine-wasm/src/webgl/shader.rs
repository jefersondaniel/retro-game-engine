//! WebGL shader program and descriptor-driven vertex layout binding.
//!
//! This module compiles the shared GLSL ES 1.00 shader source from `engine-gl`,
//! looks up attributes/uniforms by the shared shader contract, and applies the
//! standard vertex layout descriptors for each WebGL draw. Attribute byte offsets
//! are derived from `STANDARD_VERTEX_LAYOUT`; draw-time `vertex_base` is folded
//! into those offsets because WebGL1 has no `drawElementsBaseVertex`.

use engine_core::UVec2;
use engine_gl::{
    shader_source, ShaderDialect, VertexAttribute, VertexBase, VertexComponentType,
    STANDARD_SHADER_CONTRACT, STANDARD_VERTEX_LAYOUT,
};
use web_sys::{WebGlProgram, WebGlRenderingContext, WebGlShader, WebGlUniformLocation};

pub(super) struct StandardProgram {
    program: WebGlProgram,
    attributes: Vec<BoundAttribute>,
    uniforms: StandardUniforms,
    last_vertex_base: Option<VertexBase>,
    frame_attribute_applications: u32,
}

#[derive(Clone)]
struct BoundAttribute {
    descriptor: VertexAttribute,
    location: u32,
}

pub(super) struct StandardUniforms {
    pub(super) texture: WebGlUniformLocation,
    pub(super) resolution: WebGlUniformLocation,
    pub(super) repeat: WebGlUniformLocation,
    pub(super) source_scale: WebGlUniformLocation,
}

impl StandardProgram {
    pub(super) fn new(gl: &WebGlRenderingContext) -> anyhow::Result<Self> {
        let source = shader_source(ShaderDialect::GlslEs100);
        let vertex_shader =
            compile_shader(gl, WebGlRenderingContext::VERTEX_SHADER, source.vertex)?;
        let fragment_shader =
            match compile_shader(gl, WebGlRenderingContext::FRAGMENT_SHADER, source.fragment) {
                Ok(shader) => shader,
                Err(error) => {
                    gl.delete_shader(Some(&vertex_shader));
                    return Err(error);
                }
            };
        let program = link_program(gl, &vertex_shader, &fragment_shader)?;
        let result = (|| -> anyhow::Result<Self> {
            let attributes = STANDARD_VERTEX_LAYOUT
                .attributes()
                .iter()
                .copied()
                .map(|descriptor| {
                    let location = attrib_location(gl, &program, descriptor.name)?;
                    Ok(BoundAttribute {
                        descriptor,
                        location,
                    })
                })
                .collect::<anyhow::Result<Vec<_>>>()?;
            let uniforms = StandardUniforms {
                texture: uniform_location(gl, &program, uniform_name("u_texture")?)?,
                resolution: uniform_location(gl, &program, uniform_name("u_resolution")?)?,
                repeat: uniform_location(gl, &program, uniform_name("u_repeat")?)?,
                source_scale: uniform_location(gl, &program, uniform_name("u_source_scale")?)?,
            };

            Ok(Self {
                program: program.clone(),
                attributes,
                uniforms,
                last_vertex_base: None,
                frame_attribute_applications: 0,
            })
        })();
        if result.is_err() {
            gl.delete_program(Some(&program));
        }
        result
    }

    pub(super) fn delete_with_current_context(&mut self, gl: &WebGlRenderingContext) {
        gl.use_program(None);
        gl.delete_program(Some(&self.program));
        self.attributes.clear();
        self.last_vertex_base = None;
    }

    pub(super) fn program(&self) -> &WebGlProgram {
        &self.program
    }

    pub(super) fn uniforms(&self) -> &StandardUniforms {
        &self.uniforms
    }

    pub(super) fn bind_for_frame(&mut self, gl: &WebGlRenderingContext, logical_size: UVec2) {
        gl.use_program(Some(&self.program));
        gl.active_texture(WebGlRenderingContext::TEXTURE0);
        gl.uniform1i(Some(&self.uniforms.texture), 0);
        for attribute in &self.attributes {
            gl.enable_vertex_attrib_array(attribute.location);
        }
        gl.uniform2f(
            Some(&self.uniforms.resolution),
            logical_size.x as f32,
            logical_size.y as f32,
        );
    }

    pub(super) fn apply_vertex_layout(
        &mut self,
        gl: &WebGlRenderingContext,
        vertex_base: VertexBase,
    ) -> anyhow::Result<()> {
        if self.last_vertex_base == Some(vertex_base) {
            return Ok(());
        }
        for descriptor in STANDARD_VERTEX_LAYOUT.attributes() {
            let pointer = attribute_pointer_for(*descriptor, vertex_base.get() as usize);
            let bound = self
                .attributes
                .iter()
                .find(|attribute| attribute.descriptor.name == pointer.name)
                .ok_or_else(|| anyhow::anyhow!("attribute {} was not bound", pointer.name))?;
            gl.vertex_attrib_pointer_with_i32(
                bound.location,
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

    pub(super) fn invalidate_attribute_cache(&mut self) {
        self.last_vertex_base = None;
    }

    pub(super) fn reset_frame_diagnostics(&mut self) {
        self.frame_attribute_applications = 0;
    }

    pub(super) fn attribute_applications(&self) -> u32 {
        self.frame_attribute_applications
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

fn uniform_name(name: &'static str) -> anyhow::Result<&'static str> {
    STANDARD_SHADER_CONTRACT
        .uniforms
        .iter()
        .copied()
        .find(|uniform| *uniform == name)
        .ok_or_else(|| anyhow::anyhow!("shared shader contract is missing {name}"))
}

#[cfg(test)]
fn wasm_adapter_uniform_names() -> [&'static str; 4] {
    ["u_texture", "u_resolution", "u_repeat", "u_source_scale"]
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

fn attrib_location(
    gl: &WebGlRenderingContext,
    program: &WebGlProgram,
    name: &str,
) -> anyhow::Result<u32> {
    if !STANDARD_SHADER_CONTRACT.attributes.contains(&name) {
        anyhow::bail!("attribute {name} is not in the shared shader contract");
    }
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
    use engine_gl::{shader_source, ShaderDialect};
    use std::collections::HashMap;

    #[test]
    fn standard_shader_source_is_shared_glsl_es_100() {
        let source = shader_source(ShaderDialect::GlslEs100);
        assert!(source.vertex.contains("attribute vec2 a_position"));
        assert!(source.fragment.contains("uniform bool u_repeat"));
    }

    #[test]
    fn required_uniform_and_attribute_names_come_from_shared_contracts() {
        let attributes = STANDARD_VERTEX_LAYOUT
            .attributes()
            .iter()
            .map(|attribute| attribute.name)
            .collect::<Vec<_>>();
        assert_eq!(attributes, STANDARD_SHADER_CONTRACT.attributes);
        for uniform in wasm_adapter_uniform_names() {
            assert!(STANDARD_SHADER_CONTRACT.uniforms.contains(&uniform));
        }
        assert_eq!(
            wasm_adapter_uniform_names(),
            STANDARD_SHADER_CONTRACT.uniforms
        );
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
        assert_eq!(first["a_tex_coord"], 2 * std::mem::size_of::<f32>());
        assert_eq!(second["a_position"], 7 * stride);
        assert_eq!(
            second["a_color_fx"],
            7 * stride + 11 * std::mem::size_of::<f32>()
        );
    }
}
