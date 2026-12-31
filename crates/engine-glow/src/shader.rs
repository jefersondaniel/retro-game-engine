//! Shared OpenGL/GLES shader programs (one per `ShaderVariant`) and the
//! vertex layout binding they share.
//!
//! Every general variant is compiled at startup, so a draw never waits for
//! one. An untinted variant (ADR 0086) compiles when a batch first asks for
//! it, so startup compiles no more programs than before they existed; if the
//! driver refuses one, its general twin draws instead, with the same pixels.
//! Attribute
//! locations are bound to the contract order before linking, so the vertex
//! pointers set once per vertex base serve every program. Uniform values are
//! program state: each program remembers what it was last given and receives
//! the frame's resolution, current source scale, current layer transform,
//! current layer color, and (repeat programs) current repeat rectangle when it
//! is selected.

use engine_core::{LayerColor, UVec2};
use engine_gl::{
    shader_source, LayerTransform, RepeatUniforms, ShaderDialect, ShaderVariant, SourceScale,
    VertexBase, VertexComponentType, STANDARD_SHADER_CONTRACT, STANDARD_VERTEX_LAYOUT,
};
use glow::HasContext;

pub(super) struct ShaderPrograms {
    /// One slot per variant, by `ShaderVariant::index`.
    programs: Vec<ProgramSlot>,
    dialect: ShaderDialect,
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
    /// An untinted variant the driver failed to compile or link; its general
    /// twin draws instead.
    Refused,
}

struct VariantProgram {
    program: glow::NativeProgram,
    resolution: glow::NativeUniformLocation,
    layer_x: glow::NativeUniformLocation,
    layer_y: glow::NativeUniformLocation,
    /// Every program but the untinted ones without weights declares it.
    source_scale: Option<glow::NativeUniformLocation>,
    /// Every program but the untinted ones declares it.
    layer_multiply: Option<glow::NativeUniformLocation>,
    /// Only color effects programs declare these.
    layer_add: Option<glow::NativeUniformLocation>,
    layer_fx: Option<glow::NativeUniformLocation>,
    /// Only repeat programs declare them; `repeat_axes` is set with
    /// `repeat_rect`.
    repeat_rect: Option<glow::NativeUniformLocation>,
    repeat_axes: Option<glow::NativeUniformLocation>,
    repeat_seams: Option<glow::NativeUniformLocation>,
    applied_resolution: Option<UVec2>,
    applied_source_scale: Option<SourceScale>,
    applied_layer_transform: Option<LayerTransform>,
    applied_layer_color: Option<LayerColor>,
    applied_repeat: Option<RepeatUniforms>,
}

impl ShaderPrograms {
    pub(super) fn new(gl: &glow::Context, dialect: ShaderDialect) -> anyhow::Result<Self> {
        let mut programs = Self {
            programs: Vec::with_capacity(ShaderVariant::COUNT),
            dialect,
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
            match VariantProgram::new(gl, dialect, variant) {
                Ok(program) => programs.programs.push(ProgramSlot::Compiled(program)),
                Err(error) => {
                    programs.delete_with_current_context(gl);
                    return Err(error);
                }
            }
        }
        // Setting sampler units bound each program; a shared (libretro)
        // context must get the frontend's state back when setup returns.
        unsafe { gl.use_program(None) };
        Ok(programs)
    }

    /// Start a frame: no program is selected until the plan's first
    /// `StateCommand::Program`, which precedes every first draw.
    pub(super) fn bind_for_frame(&mut self, gl: &glow::Context, logical_size: UVec2) {
        self.resolution = logical_size;
        self.current = None;
        unsafe {
            gl.active_texture(glow::TEXTURE0);
            for location in attribute_locations() {
                gl.enable_vertex_attrib_array(location);
            }
        }
    }

    pub(super) fn use_variant(&mut self, gl: &glow::Context, variant: ShaderVariant) -> bool {
        let variant = self.compiled(gl, variant);
        if self.current == Some(variant) {
            return false;
        }
        let program = compiled_program(&mut self.programs, variant);
        unsafe {
            gl.use_program(Some(program.program));
            if program.applied_resolution != Some(self.resolution) {
                gl.uniform_2_f32(
                    Some(&program.resolution),
                    self.resolution.x as f32,
                    self.resolution.y as f32,
                );
                program.applied_resolution = Some(self.resolution);
            }
        }
        program.apply_source_scale(gl, self.source_scale);
        program.apply_layer_transform(gl, self.layer_transform);
        program.apply_layer_color(gl, self.layer_color);
        program.apply_repeat(gl, self.repeat);
        self.current = Some(variant);
        true
    }

    /// `variant`, compiled now if it is an untinted one drawn for the first
    /// time, or its general twin if the driver refused it.
    fn compiled(&mut self, gl: &glow::Context, variant: ShaderVariant) -> ShaderVariant {
        let slot = &mut self.programs[variant.index()];
        match slot {
            ProgramSlot::Compiled(_) => variant,
            ProgramSlot::Refused => variant.general_twin(),
            ProgramSlot::NotCompiled => match VariantProgram::new(gl, self.dialect, variant) {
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
                    variant.general_twin()
                }
            },
        }
    }

    /// Returns whether the current program's uniform changed.
    pub(super) fn set_repeat(&mut self, gl: &glow::Context, repeat: RepeatUniforms) -> bool {
        self.repeat = repeat;
        match self.current {
            Some(variant) => compiled_program(&mut self.programs, variant).apply_repeat(gl, repeat),
            None => false,
        }
    }

    /// Returns whether the current program's uniform changed.
    pub(super) fn set_layer_transform(
        &mut self,
        gl: &glow::Context,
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
    pub(super) fn set_layer_color(&mut self, gl: &glow::Context, color: LayerColor) -> bool {
        self.layer_color = color;
        match self.current {
            Some(variant) => {
                compiled_program(&mut self.programs, variant).apply_layer_color(gl, color)
            }
            None => false,
        }
    }

    /// Returns whether the current program's uniform changed.
    pub(super) fn set_source_scale(&mut self, gl: &glow::Context, scale: SourceScale) -> bool {
        self.source_scale = scale;
        match self.current {
            Some(variant) => {
                compiled_program(&mut self.programs, variant).apply_source_scale(gl, scale)
            }
            None => false,
        }
    }

    // Call after selecting our default vertex array. Pointer updates do not
    // reset divisors, and even non-instanced draws consume divisor state.
    pub(super) fn reset_attribute_divisors(&self, gl: &glow::Context) {
        for location in attribute_locations() {
            unsafe { gl.vertex_attrib_divisor(location, 0) };
        }
    }

    pub(super) fn unbind_attributes(&self, gl: &glow::Context) {
        for location in attribute_locations() {
            unsafe { gl.disable_vertex_attrib_array(location) };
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
        for (location, descriptor) in STANDARD_VERTEX_LAYOUT.attributes().iter().enumerate() {
            unsafe {
                gl.vertex_attrib_pointer_f32(
                    location as u32,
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

    /// The vertex buffer changed, so the next draw must set attribute pointers.
    pub(super) fn forget_vertex_base(&mut self) {
        self.last_vertex_base = None;
    }

    /// Forget cached driver state after another renderer may have run.
    pub(super) fn invalidate_attribute_cache(&mut self) {
        self.last_vertex_base = None;
        self.current = None;
    }

    pub(super) fn delete_with_current_context(&mut self, gl: &glow::Context) {
        for slot in self.programs.drain(..) {
            if let ProgramSlot::Compiled(program) = slot {
                unsafe { gl.delete_program(program.program) };
            }
        }
        self.current = None;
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

/// How many queued GL errors a refusal reads off at most: a lost context
/// reports one on every call, and must not keep the loop going.
const MOST_ERRORS_DRAINED: usize = 16;

/// Read off the GL errors a refused program or scene image left (out of
/// memory, a driver quirk): the next upload checks `get_error` for its own,
/// and would fail the frame on an error the fallback already dealt with.
pub(super) fn drain_errors(gl: &glow::Context) {
    for _ in 0..MOST_ERRORS_DRAINED {
        if unsafe { gl.get_error() } == glow::NO_ERROR {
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
    fn new(
        gl: &glow::Context,
        dialect: ShaderDialect,
        variant: ShaderVariant,
    ) -> anyhow::Result<Self> {
        let source = shader_source(dialect, variant);
        let vertex_shader = compile_shader(gl, glow::VERTEX_SHADER, &source.vertex)?;
        let fragment_shader = match compile_shader(gl, glow::FRAGMENT_SHADER, &source.fragment) {
            Ok(shader) => shader,
            Err(error) => {
                unsafe { gl.delete_shader(vertex_shader) };
                return Err(error);
            }
        };
        let program = link_program(gl, vertex_shader, fragment_shader)?;
        let uniforms = (|| -> anyhow::Result<_> {
            let texture = uniform_location(gl, program, "u_texture")?;
            unsafe {
                gl.use_program(Some(program));
                gl.uniform_1_i32(Some(&texture), 0);
            }
            // Only palette programs declare the page sampler; the others
            // would have it optimized away.
            if variant.palette {
                let palette = uniform_location(gl, program, "u_palette")?;
                unsafe { gl.uniform_1_i32(Some(&palette), 1) };
            }
            let (layer_add, layer_fx) = if variant.color_effects {
                (
                    Some(uniform_location(gl, program, "u_layer_add")?),
                    Some(uniform_location(gl, program, "u_layer_fx")?),
                )
            } else {
                (None, None)
            };
            let (repeat_rect, repeat_axes) = if variant.repeat {
                (
                    Some(uniform_location(gl, program, "u_repeat_rect")?),
                    Some(uniform_location(gl, program, "u_repeat_axes")?),
                )
            } else {
                (None, None)
            };
            let repeat_seams = if variant.seams {
                Some(uniform_location(gl, program, "u_repeat_seams")?)
            } else {
                None
            };
            let source_scale = if variant.scales_source() {
                Some(uniform_location(gl, program, "u_source_scale")?)
            } else {
                None
            };
            let layer_multiply = if variant.untinted {
                None
            } else {
                Some(uniform_location(gl, program, "u_layer_multiply")?)
            };
            Ok((
                uniform_location(gl, program, "u_resolution")?,
                source_scale,
                uniform_location(gl, program, "u_layer_x")?,
                uniform_location(gl, program, "u_layer_y")?,
                layer_multiply,
                layer_add,
                layer_fx,
                repeat_rect,
                repeat_axes,
                repeat_seams,
            ))
        })();
        match uniforms {
            Ok((
                resolution,
                source_scale,
                layer_x,
                layer_y,
                layer_multiply,
                layer_add,
                layer_fx,
                repeat_rect,
                repeat_axes,
                repeat_seams,
            )) => Ok(Self {
                program,
                resolution,
                source_scale,
                layer_x,
                layer_y,
                layer_multiply,
                layer_add,
                layer_fx,
                repeat_rect,
                repeat_axes,
                repeat_seams,
                applied_resolution: None,
                applied_source_scale: None,
                applied_layer_transform: None,
                applied_layer_color: None,
                applied_repeat: None,
            }),
            Err(error) => {
                unsafe { gl.delete_program(program) };
                Err(error)
            }
        }
    }

    fn apply_layer_transform(&mut self, gl: &glow::Context, transform: LayerTransform) -> bool {
        if self.applied_layer_transform == Some(transform) {
            return false;
        }
        let [x0, x1, x2] = transform.x;
        let [y0, y1, y2] = transform.y;
        unsafe {
            gl.uniform_3_f32(Some(&self.layer_x), x0, x1, x2);
            gl.uniform_3_f32(Some(&self.layer_y), y0, y1, y2);
        }
        self.applied_layer_transform = Some(transform);
        true
    }

    fn apply_layer_color(&mut self, gl: &glow::Context, color: LayerColor) -> bool {
        // An untinted program has no layer color: it draws only under the
        // identity.
        if self.layer_multiply.is_none() || self.applied_layer_color == Some(color) {
            return false;
        }
        let multiply = color.multiply_color();
        let add = color.add_color();
        unsafe {
            if let Some(location) = &self.layer_multiply {
                gl.uniform_4_f32(
                    Some(location),
                    multiply.r,
                    multiply.g,
                    multiply.b,
                    multiply.a,
                );
            }
            if let Some(location) = &self.layer_add {
                gl.uniform_3_f32(Some(location), add.r, add.g, add.b);
            }
            if let Some(location) = &self.layer_fx {
                let [invert, desaturate, red, green] = engine_gl::layer_effects_uniform(color);
                gl.uniform_4_f32(Some(location), invert, desaturate, red, green);
            }
        }
        self.applied_layer_color = Some(color);
        true
    }

    fn apply_repeat(&mut self, gl: &glow::Context, repeat: RepeatUniforms) -> bool {
        let Some(location) = &self.repeat_rect else {
            return false;
        };
        if self.applied_repeat == Some(repeat) {
            return false;
        }
        let [horizontal, vertical] = repeat.axes();
        let rect = repeat.rect;
        unsafe {
            gl.uniform_4_f32(Some(location), rect.x, rect.y, rect.width, rect.height);
            gl.uniform_2_f32(self.repeat_axes.as_ref(), horizontal, vertical);
            let [across, down] = repeat.seams;
            gl.uniform_2_f32(self.repeat_seams.as_ref(), across, down);
        }
        self.applied_repeat = Some(repeat);
        true
    }

    fn apply_source_scale(&mut self, gl: &glow::Context, scale: SourceScale) -> bool {
        let Some(location) = &self.source_scale else {
            return false;
        };
        if self.applied_source_scale == Some(scale) {
            return false;
        }
        unsafe { gl.uniform_2_f32(Some(location), scale.rgb, scale.alpha) };
        self.applied_source_scale = Some(scale);
        true
    }
}

fn attribute_locations() -> impl Iterator<Item = u32> {
    0..STANDARD_SHADER_CONTRACT.attributes.len() as u32
}

fn component_type(component_type: VertexComponentType) -> u32 {
    match component_type {
        VertexComponentType::F32 => glow::FLOAT,
    }
}

pub(super) fn compile_shader(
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
        for (location, name) in STANDARD_SHADER_CONTRACT.attributes.iter().enumerate() {
            gl.bind_attrib_location(program, location as u32, name);
        }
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

#[cfg(test)]
mod tests;
