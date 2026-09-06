//! Shared OpenGL/GLES shader program and vertex layout binding.

use engine_core::UVec2;
use engine_gl::{
    shader_source, ShaderDialect, VertexAttribute, VertexBase, VertexComponentType,
    STANDARD_SHADER_CONTRACT, STANDARD_VERTEX_LAYOUT,
};
use glow::HasContext;

pub(super) struct StandardProgram {
    program: glow::NativeProgram,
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
    pub(super) texture: glow::NativeUniformLocation,
    pub(super) resolution: glow::NativeUniformLocation,
    pub(super) repeat: glow::NativeUniformLocation,
    pub(super) source_scale: glow::NativeUniformLocation,
}

impl StandardProgram {
    pub(super) fn new(gl: &glow::Context, dialect: ShaderDialect) -> anyhow::Result<Self> {
        let source = shader_source(dialect);
        let vertex_shader = compile_shader(gl, glow::VERTEX_SHADER, source.vertex)?;
        let fragment_shader = match compile_shader(gl, glow::FRAGMENT_SHADER, source.fragment) {
            Ok(shader) => shader,
            Err(error) => {
                unsafe { gl.delete_shader(vertex_shader) };
                return Err(error);
            }
        };
        let program = link_program(gl, vertex_shader, fragment_shader)?;
        let (attributes, uniforms) = match bind_program_interfaces(gl, program) {
            Ok(bindings) => bindings,
            Err(error) => {
                unsafe { gl.delete_program(program) };
                return Err(error);
            }
        };

        Ok(Self {
            program,
            attributes,
            uniforms,
            last_vertex_base: None,
            frame_attribute_applications: 0,
        })
    }

    pub(super) fn uniforms(&self) -> &StandardUniforms {
        &self.uniforms
    }

    pub(super) fn bind_for_frame(&mut self, gl: &glow::Context, logical_size: UVec2) {
        unsafe {
            gl.use_program(Some(self.program));
            gl.active_texture(glow::TEXTURE0);
            gl.uniform_1_i32(Some(&self.uniforms.texture), 0);
            for attribute in &self.attributes {
                gl.enable_vertex_attrib_array(attribute.location);
            }
            gl.uniform_2_f32(
                Some(&self.uniforms.resolution),
                logical_size.x as f32,
                logical_size.y as f32,
            );
        }
    }

    // Call after selecting our default vertex array. Pointer updates do not
    // reset divisors, and even non-instanced draws consume divisor state.
    pub(super) fn reset_attribute_divisors(&self, gl: &glow::Context) {
        for attribute in &self.attributes {
            unsafe { gl.vertex_attrib_divisor(attribute.location, 0) };
        }
    }

    pub(super) fn unbind_attributes(&self, gl: &glow::Context) {
        for attribute in &self.attributes {
            unsafe {
                gl.disable_vertex_attrib_array(attribute.location);
            }
        }
    }

    pub(super) fn apply_vertex_layout(
        &mut self,
        gl: &glow::Context,
        vertex_base: VertexBase,
    ) -> anyhow::Result<()> {
        if self.last_vertex_base == Some(vertex_base) {
            return Ok(());
        }
        for descriptor in STANDARD_VERTEX_LAYOUT.attributes() {
            let bound = self
                .attributes
                .iter()
                .find(|attribute| attribute.descriptor.name == descriptor.name)
                .ok_or_else(|| anyhow::anyhow!("attribute {} was not bound", descriptor.name))?;
            unsafe {
                gl.vertex_attrib_pointer_f32(
                    bound.location,
                    descriptor.components as i32,
                    component_type(descriptor.component_type),
                    descriptor.normalized,
                    STANDARD_VERTEX_LAYOUT.stride_bytes() as i32,
                    descriptor.byte_offset_for_base_vertex(
                        vertex_base.get() as usize,
                        STANDARD_VERTEX_LAYOUT.stride_bytes(),
                    ) as i32,
                );
            }
            self.frame_attribute_applications += 1;
        }
        self.last_vertex_base = Some(vertex_base);
        Ok(())
    }

    pub(super) fn invalidate_attribute_cache(&mut self) {
        self.last_vertex_base = None;
    }

    pub(super) fn delete_with_current_context(&mut self, gl: &glow::Context) {
        unsafe { gl.delete_program(self.program) };
        self.attributes.clear();
        self.last_vertex_base = None;
        self.frame_attribute_applications = 0;
    }

    pub(super) fn reset_frame_diagnostics(&mut self) {
        self.frame_attribute_applications = 0;
    }

    pub(super) fn attribute_applications(&self) -> u32 {
        self.frame_attribute_applications
    }
}

fn bind_program_interfaces(
    gl: &glow::Context,
    program: glow::NativeProgram,
) -> anyhow::Result<(Vec<BoundAttribute>, StandardUniforms)> {
    let attributes = STANDARD_VERTEX_LAYOUT
        .attributes()
        .iter()
        .copied()
        .map(|descriptor| {
            let location = attrib_location(gl, program, descriptor.name)?;
            Ok(BoundAttribute {
                descriptor,
                location,
            })
        })
        .collect::<anyhow::Result<Vec<_>>>()?;
    let uniforms = StandardUniforms {
        texture: uniform_location(gl, program, "u_texture")?,
        resolution: uniform_location(gl, program, "u_resolution")?,
        repeat: uniform_location(gl, program, "u_repeat")?,
        source_scale: uniform_location(gl, program, "u_source_scale")?,
    };
    Ok((attributes, uniforms))
}

fn component_type(component_type: VertexComponentType) -> u32 {
    match component_type {
        VertexComponentType::F32 => glow::FLOAT,
    }
}

fn compile_shader(
    gl: &glow::Context,
    shader_type: u32,
    source: &str,
) -> anyhow::Result<glow::NativeShader> {
    unsafe {
        let shader = gl.create_shader(shader_type).map_err(anyhow::Error::msg)?;
        gl.shader_source(shader, source);
        gl.compile_shader(shader);
        if gl.get_shader_compile_status(shader) {
            Ok(shader)
        } else {
            let log = gl.get_shader_info_log(shader);
            gl.delete_shader(shader);
            anyhow::bail!("shader compile failed: {log}")
        }
    }
}

fn link_program(
    gl: &glow::Context,
    vertex_shader: glow::NativeShader,
    fragment_shader: glow::NativeShader,
) -> anyhow::Result<glow::NativeProgram> {
    unsafe {
        let program = match gl.create_program() {
            Ok(program) => program,
            Err(error) => {
                gl.delete_shader(vertex_shader);
                gl.delete_shader(fragment_shader);
                return Err(anyhow::Error::msg(error));
            }
        };
        gl.attach_shader(program, vertex_shader);
        gl.attach_shader(program, fragment_shader);
        gl.link_program(program);
        gl.delete_shader(vertex_shader);
        gl.delete_shader(fragment_shader);
        if gl.get_program_link_status(program) {
            Ok(program)
        } else {
            let log = gl.get_program_info_log(program);
            gl.delete_program(program);
            anyhow::bail!("shader program link failed: {log}")
        }
    }
}

fn attrib_location(
    gl: &glow::Context,
    program: glow::NativeProgram,
    name: &str,
) -> anyhow::Result<u32> {
    if !STANDARD_SHADER_CONTRACT.attributes.contains(&name) {
        anyhow::bail!("attribute {name} is not in the shared shader contract");
    }
    unsafe {
        gl.get_attrib_location(program, name)
            .ok_or_else(|| anyhow::anyhow!("shader attribute {name} was not found"))
    }
}

fn uniform_location(
    gl: &glow::Context,
    program: glow::NativeProgram,
    name: &str,
) -> anyhow::Result<glow::NativeUniformLocation> {
    if !STANDARD_SHADER_CONTRACT.uniforms.contains(&name) {
        anyhow::bail!("uniform {name} is not in the shared shader contract");
    }
    unsafe {
        gl.get_uniform_location(program, name)
            .ok_or_else(|| anyhow::anyhow!("shader uniform {name} was not found"))
    }
}
