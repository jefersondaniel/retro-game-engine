//! Offscreen OpenGL ES context (EGL pbuffer) and the GL measurements.
//!
//! Runs from `adb shell` without an app: the frame is an FBO the size of the
//! phone's screen. Shaders use GLSL ES 1.00 so both paths stay inside the
//! engine's WebGL1/GLES2 baseline.

use std::num::NonZeroU32;
use std::time::Instant;

use glow::HasContext;
use glutin::config::{Api, ConfigSurfaceTypes, ConfigTemplateBuilder};
use glutin::context::{ContextApi, ContextAttributesBuilder, PossiblyCurrentContext, Version};
use glutin::display::{Display, DisplayApiPreference};
use glutin::prelude::*;
use glutin::surface::{PbufferSurface, Surface, SurfaceAttributesBuilder};
use raw_window_handle::{AndroidDisplayHandle, RawDisplayHandle};

pub struct Gl {
    pub gl: glow::Context,
    display: Display,
    _surface: Surface<PbufferSurface>,
    _context: PossiblyCurrentContext,
}

impl Gl {
    /// Another dispatch table for the same current context, for code that
    /// takes ownership of one (the engine's `GlowRenderer`).
    pub fn new_glow(&self) -> glow::Context {
        unsafe {
            glow::Context::from_loader_function_cstr(|name| self.display.get_proc_address(name))
        }
    }
}

pub fn create() -> Result<Gl, String> {
    create_sized(16, 16)
}

/// A context whose default framebuffer (the pbuffer) is `width` x `height`.
pub fn create_sized(width: u32, height: u32) -> Result<Gl, String> {
    unsafe {
        let display = Display::new(
            RawDisplayHandle::Android(AndroidDisplayHandle::new()),
            DisplayApiPreference::Egl,
        )
        .map_err(|e| format!("EGL display: {e}"))?;
        let template = ConfigTemplateBuilder::new()
            .with_surface_type(ConfigSurfaceTypes::PBUFFER)
            .with_api(Api::GLES2)
            .with_alpha_size(8)
            .build();
        let config = display
            .find_configs(template)
            .map_err(|e| format!("EGL configs: {e}"))?
            .next()
            .ok_or("no EGL pbuffer config")?;
        let attributes = ContextAttributesBuilder::new()
            // GLES 2.0: the engine baseline, and all that Utgard (Mali-400/450)
            // drivers offer.
            .with_context_api(ContextApi::Gles(Some(Version::new(2, 0))))
            .build(None);
        let context = display
            .create_context(&config, &attributes)
            .map_err(|e| format!("EGL context: {e}"))?;
        let size = |value: u32| NonZeroU32::new(value).ok_or("pbuffer size must be non-zero");
        let surface = display
            .create_pbuffer_surface(
                &config,
                &SurfaceAttributesBuilder::<PbufferSurface>::new()
                    .build(size(width)?, size(height)?),
            )
            .map_err(|e| format!("EGL pbuffer: {e}"))?;
        let context = context
            .make_current(&surface)
            .map_err(|e| format!("make current: {e}"))?;
        let gl = glow::Context::from_loader_function_cstr(|name| display.get_proc_address(name));
        Ok(Gl {
            gl,
            display,
            _surface: surface,
            _context: context,
        })
    }
}

pub fn info(gl: &glow::Context) -> Vec<(String, String)> {
    unsafe {
        let extensions = gl.supported_extensions();
        let interesting: Vec<&str> = [
            "GL_OES_texture_npot",
            "GL_EXT_texture_rg",
            "GL_OES_rgb8_rgba8",
            "GL_EXT_texture_format_BGRA8888",
            "GL_OES_compressed_ETC1_RGB8_texture",
            "GL_ARM_mali_shader_binary",
        ]
        .into_iter()
        .filter(|name| extensions.contains(*name))
        .collect();
        vec![
            ("renderer".into(), gl.get_parameter_string(glow::RENDERER)),
            ("version".into(), gl.get_parameter_string(glow::VERSION)),
            (
                "max texture size".into(),
                gl.get_parameter_i32(glow::MAX_TEXTURE_SIZE).to_string(),
            ),
            ("extensions".into(), interesting.join(" ")),
            ("fragment float precision".into(), {
                // Utgard reports no highp in fragment shaders (fp16 only).
                let format = |precision| {
                    let f = gl.get_shader_precision_format(glow::FRAGMENT_SHADER, precision);
                    f.map_or("?".to_string(), |f| {
                        format!(
                            "range {}..{} precision {} bits",
                            f.range_min, f.range_max, f.precision
                        )
                    })
                };
                format!(
                    "highp {} | mediump {}",
                    format(glow::HIGH_FLOAT),
                    format(glow::MEDIUM_FLOAT)
                )
            }),
        ]
    }
}

const VERTEX: &str = "
attribute vec2 a_pos;
attribute vec2 a_uv;
varying vec2 v_uv;
void main() {
    v_uv = a_uv;
    gl_Position = vec4(a_pos, 0.0, 1.0);
}";

const FRAG_RGBA: &str = "
precision mediump float;
uniform sampler2D u_tex;
varying vec2 v_uv;
void main() {
    gl_FragColor = texture2D(u_tex, v_uv);
}";

// The index texture is LUMINANCE, so .r is index / 255. Map it to the center
// of texel `index` in the 256x1 palette: (index + 0.5) / 256.
const FRAG_PALETTE: &str = "
precision mediump float;
uniform sampler2D u_tex;
uniform sampler2D u_palette;
varying vec2 v_uv;
void main() {
    float index = texture2D(u_tex, v_uv).r;
    gl_FragColor = texture2D(u_palette, vec2(index * (255.0 / 256.0) + (0.5 / 256.0), 0.5));
}";

// Palette atlas: one 256-wide row per palette, so quads with different
// palettes share a draw. The row rides in the U coordinate (u + 2 * row) to
// keep the vertex format of the other programs; see `palette_row_uv`.
const VERTEX_PALETTE_ATLAS: &str = "
attribute vec2 a_pos;
attribute vec2 a_uv;
uniform float u_rows;
varying vec2 v_uv;
varying float v_row;
void main() {
    float row = floor(a_uv.x * 0.5);
    v_uv = vec2(a_uv.x - row * 2.0, a_uv.y);
    v_row = (row + 0.5) / u_rows;
    gl_Position = vec4(a_pos, 0.0, 1.0);
}";

const FRAG_PALETTE_ATLAS: &str = "
precision mediump float;
uniform sampler2D u_tex;
uniform sampler2D u_palette;
varying vec2 v_uv;
varying float v_row;
void main() {
    float index = texture2D(u_tex, v_uv).r;
    gl_FragColor = texture2D(u_palette, vec2(index * (255.0 / 256.0) + (0.5 / 256.0), v_row));
}";

// `BENCH_SHADER=engine` (or `engine-direct`) swaps in the engine's sprite
// fragment shader (`crates/engine-gl/src/shader.rs`): a texture coordinate
// computed in the fragment shader (`u_repeat ? fract(uv) : uv`) and the
// ColorTransform math. The per-vertex color inputs come from uniforms so the
// compiler cannot fold them away. `engine-direct` samples the varying as is,
// which is the fast path on Utgard. `PALETTE` and `PALETTE_ATLAS` add the
// palette lookup to the same body.
const VERTEX_ENGINE: &str = "
attribute vec2 a_pos;
attribute vec2 a_uv;
uniform vec4 u_color;
uniform vec3 u_color_add;
uniform vec2 u_color_fx;
uniform float u_rows;
varying vec2 v_uv;
varying float v_row;
varying vec4 v_color;
varying vec3 v_color_add;
varying vec2 v_color_fx;
void main() {
#ifdef PALETTE_ATLAS
    float row = floor(a_uv.x * 0.5);
    v_uv = vec2(a_uv.x - row * 2.0, a_uv.y);
    v_row = (row + 0.5) / u_rows;
#else
    v_uv = a_uv;
    v_row = 0.5;
#endif
    v_color = u_color;
    v_color_add = u_color_add;
    v_color_fx = u_color_fx;
    gl_Position = vec4(a_pos, 0.0, 1.0);
}";

const FRAG_ENGINE: &str = "
precision mediump float;
uniform sampler2D u_tex;
uniform sampler2D u_palette;
uniform bool u_repeat;
uniform vec2 u_source_scale;
varying vec2 v_uv;
varying float v_row;
varying vec4 v_color;
varying vec3 v_color_add;
varying vec2 v_color_fx;
void main() {
#ifdef DIRECT_UV
    vec2 uv = v_uv;
#else
    vec2 uv = u_repeat ? fract(v_uv) : v_uv;
#endif
#ifdef PALETTE
    float index = texture2D(u_tex, uv).r;
    vec4 sampled = texture2D(u_palette, vec2(index * (255.0 / 256.0) + (0.5 / 256.0), v_row));
#else
    vec4 sampled = texture2D(u_tex, uv);
#endif
    float desaturate = clamp(v_color_fx.y, 0.0, 1.0);
    float luma = dot(sampled.rgb, vec3(0.299, 0.587, 0.114));
    vec3 rgb = mix(sampled.rgb, vec3(luma), desaturate);
    rgb = rgb * v_color.rgb + v_color_add;
    rgb = mix(rgb, vec3(1.0) - rgb, clamp(v_color_fx.x, 0.0, 1.0));
    vec4 source = clamp(vec4(rgb, sampled.a * v_color.a), 0.0, 1.0);
    gl_FragColor = vec4(source.rgb * u_source_scale.x, source.a * u_source_scale.y);
}";

/// Which fragment shader family the programs use (`BENCH_SHADER`).
pub fn shader_family() -> String {
    std::env::var("BENCH_SHADER").unwrap_or_else(|_| "minimal".to_string())
}

/// Source UV rectangle for the palette atlas program: palette `row` encoded
/// into U.
pub fn palette_row_uv(uv: [f32; 4], row: usize) -> [f32; 4] {
    let shift = 2.0 * row as f32;
    [uv[0] + shift, uv[1], uv[2] + shift, uv[3]]
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shading {
    Rgba,
    Palette,
    PaletteAtlas,
}

pub struct Programs {
    rgba: glow::NativeProgram,
    palette: glow::NativeProgram,
    palette_atlas: glow::NativeProgram,
}

unsafe fn compile(gl: &glow::Context, vertex: &str, fragment: &str) -> glow::NativeProgram {
    let program = gl.create_program().unwrap();
    for (kind, source) in [
        (glow::VERTEX_SHADER, vertex),
        (glow::FRAGMENT_SHADER, fragment),
    ] {
        let shader = gl.create_shader(kind).unwrap();
        gl.shader_source(shader, source);
        gl.compile_shader(shader);
        assert!(
            gl.get_shader_compile_status(shader),
            "{}",
            gl.get_shader_info_log(shader)
        );
        gl.attach_shader(program, shader);
    }
    gl.bind_attrib_location(program, 0, "a_pos");
    gl.bind_attrib_location(program, 1, "a_uv");
    gl.link_program(program);
    assert!(
        gl.get_program_link_status(program),
        "{}",
        gl.get_program_info_log(program)
    );
    gl.use_program(Some(program));
    if let Some(location) = gl.get_uniform_location(program, "u_tex") {
        gl.uniform_1_i32(Some(&location), 0);
    }
    if let Some(location) = gl.get_uniform_location(program, "u_palette") {
        gl.uniform_1_i32(Some(&location), 1);
    }
    // Neutral ColorTransform for the engine shader family.
    if let Some(location) = gl.get_uniform_location(program, "u_color") {
        gl.uniform_4_f32(Some(&location), 1.0, 1.0, 1.0, 1.0);
    }
    if let Some(location) = gl.get_uniform_location(program, "u_source_scale") {
        gl.uniform_2_f32(Some(&location), 1.0, 1.0);
    }
    program
}

impl Programs {
    pub fn new(gl: &glow::Context) -> Self {
        unsafe {
            let family = shader_family();
            if family.starts_with("engine") {
                let direct = if family == "engine-direct" {
                    "#define DIRECT_UV\n"
                } else {
                    ""
                };
                let source = |defines: &str, body: &str| format!("{direct}{defines}{body}");
                let engine = |defines: &str| {
                    compile(
                        gl,
                        &source(defines, VERTEX_ENGINE),
                        &source(defines, FRAG_ENGINE),
                    )
                };
                return Self {
                    rgba: engine(""),
                    palette: engine("#define PALETTE\n"),
                    palette_atlas: engine("#define PALETTE\n#define PALETTE_ATLAS\n"),
                };
            }
            Self {
                rgba: compile(gl, VERTEX, FRAG_RGBA),
                palette: compile(gl, VERTEX, FRAG_PALETTE),
                palette_atlas: compile(gl, VERTEX_PALETTE_ATLAS, FRAG_PALETTE_ATLAS),
            }
        }
    }

    /// Height of the palette atlas bound for `Shading::PaletteAtlas`.
    pub fn set_palette_rows(&self, gl: &glow::Context, rows: usize) {
        unsafe {
            gl.use_program(Some(self.palette_atlas));
            let location = gl.get_uniform_location(self.palette_atlas, "u_rows");
            gl.uniform_1_f32(location.as_ref(), rows as f32);
        }
    }

    pub fn use_for(&self, gl: &glow::Context, shading: Shading) {
        unsafe {
            gl.use_program(Some(match shading {
                Shading::Rgba => self.rgba,
                Shading::Palette => self.palette,
                Shading::PaletteAtlas => self.palette_atlas,
            }));
        }
    }
}

#[derive(Clone, Copy)]
pub struct PixelFormat {
    pub name: &'static str,
    pub internal: u32,
    pub format: u32,
    pub ty: u32,
    pub bytes_per_pixel: u32,
}

pub const RGBA8: PixelFormat = PixelFormat {
    name: "RGBA8",
    internal: glow::RGBA,
    format: glow::RGBA,
    ty: glow::UNSIGNED_BYTE,
    bytes_per_pixel: 4,
};
pub const RGBA5551: PixelFormat = PixelFormat {
    name: "RGBA5551",
    internal: glow::RGBA,
    format: glow::RGBA,
    ty: glow::UNSIGNED_SHORT_5_5_5_1,
    bytes_per_pixel: 2,
};
pub const INDEX8: PixelFormat = PixelFormat {
    name: "LUMINANCE8 (index)",
    internal: glow::LUMINANCE,
    format: glow::LUMINANCE,
    ty: glow::UNSIGNED_BYTE,
    bytes_per_pixel: 1,
};

pub fn texture(
    gl: &glow::Context,
    format: PixelFormat,
    width: u32,
    height: u32,
    pixels: Option<&[u8]>,
) -> glow::NativeTexture {
    unsafe {
        let texture = gl.create_texture().unwrap();
        gl.bind_texture(glow::TEXTURE_2D, Some(texture));
        for (param, value) in [
            (glow::TEXTURE_MIN_FILTER, glow::NEAREST),
            (glow::TEXTURE_MAG_FILTER, glow::NEAREST),
            (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
            (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
        ] {
            gl.tex_parameter_i32(glow::TEXTURE_2D, param, value as i32);
        }
        gl.tex_image_2d(
            glow::TEXTURE_2D,
            0,
            format.internal as i32,
            width as i32,
            height as i32,
            0,
            format.format,
            format.ty,
            glow::PixelUnpackData::Slice(pixels),
        );
        // The engine checks for an error after every upload, too.
        let error = gl.get_error();
        assert_eq!(error, glow::NO_ERROR, "texture upload failed: {error:#x}");
        texture
    }
}

pub fn sub_image(
    gl: &glow::Context,
    texture: glow::NativeTexture,
    format: PixelFormat,
    (x, y, width, height): (u32, u32, u32, u32),
    pixels: &[u8],
) {
    unsafe {
        gl.bind_texture(glow::TEXTURE_2D, Some(texture));
        gl.tex_sub_image_2d(
            glow::TEXTURE_2D,
            0,
            x as i32,
            y as i32,
            width as i32,
            height as i32,
            format.format,
            format.ty,
            glow::PixelUnpackData::Slice(Some(pixels)),
        );
    }
}

pub struct Target {
    pub width: u32,
    pub height: u32,
    framebuffer: glow::NativeFramebuffer,
    buffer: glow::NativeBuffer,
}

impl Target {
    pub fn new(gl: &glow::Context, width: u32, height: u32) -> Self {
        unsafe {
            gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 1);
            let color = texture(gl, RGBA8, width, height, None);
            let framebuffer = gl.create_framebuffer().unwrap();
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(framebuffer));
            gl.framebuffer_texture_2d(
                glow::FRAMEBUFFER,
                glow::COLOR_ATTACHMENT0,
                glow::TEXTURE_2D,
                Some(color),
                0,
            );
            assert_eq!(
                gl.check_framebuffer_status(glow::FRAMEBUFFER),
                glow::FRAMEBUFFER_COMPLETE
            );
            gl.viewport(0, 0, width as i32, height as i32);
            gl.enable(glow::BLEND);
            gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
            let buffer = gl.create_buffer().unwrap();
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(buffer));
            gl.enable_vertex_attrib_array(0);
            gl.enable_vertex_attrib_array(1);
            Self {
                width,
                height,
                framebuffer,
                buffer,
            }
        }
    }

    /// One quad: destination rectangle in pixels and source UV rectangle.
    pub fn quad(&self, dest: [f32; 4], uv: [f32; 4]) -> [f32; 24] {
        let [x, y, w, h] = dest;
        let to_clip = |px: f32, py: f32| {
            [
                px / self.width as f32 * 2.0 - 1.0,
                py / self.height as f32 * 2.0 - 1.0,
            ]
        };
        let [u0, v0, u1, v1] = uv;
        let [a, b] = to_clip(x, y);
        let [c, d] = to_clip(x + w, y + h);
        [
            a, b, u0, v0, c, b, u1, v0, c, d, u1, v1, a, b, u0, v0, c, d, u1, v1, a, d, u0, v1,
        ]
    }

    /// Uploads all quads once; draws then refer to them by quad index.
    pub fn set_quads(&self, gl: &glow::Context, quads: &[[f32; 24]]) {
        unsafe {
            let floats: Vec<f32> = quads.iter().flatten().copied().collect();
            let bytes = std::slice::from_raw_parts(floats.as_ptr().cast::<u8>(), floats.len() * 4);
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.buffer));
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes, glow::STATIC_DRAW);
            gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, 16, 0);
            gl.vertex_attrib_pointer_f32(1, 2, glow::FLOAT, false, 16, 8);
        }
    }

    pub fn begin(&self, gl: &glow::Context) {
        unsafe {
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.framebuffer));
            gl.clear_color(0.1, 0.12, 0.2, 1.0);
            gl.clear(glow::COLOR_BUFFER_BIT);
        }
    }

    pub fn read(&self, gl: &glow::Context) -> Vec<u8> {
        let mut pixels = vec![0u8; (self.width * self.height * 4) as usize];
        unsafe {
            gl.read_pixels(
                0,
                0,
                self.width as i32,
                self.height as i32,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelPackData::Slice(Some(&mut pixels)),
            );
        }
        pixels
    }
}

/// One draw call: textures to bind (unit 0, optional palette on unit 1) and a
/// run of consecutive quads.
pub struct Draw {
    pub texture: glow::NativeTexture,
    pub palette: Option<glow::NativeTexture>,
    pub first_quad: usize,
    pub quads: usize,
}

pub fn draw(gl: &glow::Context, draws: &[Draw]) {
    unsafe {
        for d in draws {
            if let Some(palette) = d.palette {
                gl.active_texture(glow::TEXTURE1);
                gl.bind_texture(glow::TEXTURE_2D, Some(palette));
                gl.active_texture(glow::TEXTURE0);
            }
            gl.bind_texture(glow::TEXTURE_2D, Some(d.texture));
            gl.draw_arrays(
                glow::TRIANGLES,
                (d.first_quad * 6) as i32,
                (d.quads * 6) as i32,
            );
        }
    }
}

/// Average milliseconds per frame, each frame finished before the next.
pub fn time_frames(
    gl: &glow::Context,
    target: &Target,
    frames: u32,
    mut frame: impl FnMut(),
) -> f64 {
    for _ in 0..5 {
        target.begin(gl);
        frame();
        unsafe { gl.finish() };
    }
    let start = Instant::now();
    for _ in 0..frames {
        target.begin(gl);
        frame();
        unsafe { gl.finish() };
    }
    start.elapsed().as_secs_f64() * 1000.0 / f64::from(frames)
}

pub fn delete_textures(
    gl: &glow::Context,
    textures: impl IntoIterator<Item = glow::NativeTexture>,
) {
    unsafe {
        for texture in textures {
            gl.delete_texture(texture);
        }
        gl.finish();
    }
}
