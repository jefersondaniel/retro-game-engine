//! Cost of blending a linear repeat's seam in the fragment shader, on a GLES 2
//! context: full-screen layers of an image as wide as the largest texture,
//! repeated across, drawn by each way of writing the repeat program.
//!
//!   indexed-sprite-bench seam [FRAMES] [LAYERS]
//!
//! Variants (all GLSL ES 1.00, as the engine's repeat programs):
//! - `plain`: the repeat program without seam code (the common path before);
//! - `branching, no seams`: the branching program with `u_repeat_seams` 0;
//! - `four samples`: four samples at every pixel of a draw with a seam;
//! - `branching`: one sample away from a join, two beside one, four at a corner;
//! - `branchless`: the seam coordinates from `step`/`mix`, two samples.

use glow::HasContext;

use crate::gl::{self, Target, RGBA8};

const WIDTH: u32 = 1920;
const HEIGHT: u32 = 1080;
/// Rows of the repeated image.
const IMAGE_ROWS: u32 = 16;
/// How many times the image repeats across the screen.
const REPEATS: f32 = 3.0;

const VERTEX: &str = "
attribute vec2 a_pos;
attribute vec2 a_uv;
#ifdef GL_FRAGMENT_PRECISION_HIGH
varying highp vec2 v_uv;
#else
varying mediump vec2 v_uv;
#endif
void main() {
    v_uv = a_uv;
    gl_Position = vec4(a_pos, 0.0, 1.0);
}";

const HEADER: &str = "
precision mediump float;
#ifdef GL_FRAGMENT_PRECISION_HIGH
#define UV_PRECISION highp
#else
#define UV_PRECISION mediump
#endif
uniform sampler2D u_tex;
varying UV_PRECISION vec2 v_uv;
uniform UV_PRECISION vec4 u_repeat_rect;
uniform vec2 u_repeat_axes;
uniform UV_PRECISION vec2 u_repeat_seams;

UV_PRECISION vec2 repeat_uv() {
    UV_PRECISION vec2 repeated = vec2(
        u_repeat_axes.x > 0.5 ? fract(v_uv.x) : clamp(v_uv.x, 0.0, 1.0),
        u_repeat_axes.y > 0.5 ? fract(v_uv.y) : clamp(v_uv.y, 0.0, 1.0));
    return u_repeat_rect.xy + repeated * u_repeat_rect.zw;
}

UV_PRECISION vec3 repeat_seam(UV_PRECISION float coordinate, UV_PRECISION float texels) {
    UV_PRECISION float texel = coordinate * texels;
    if (texels > 0.0 && (texel < 0.5 || texel > texels - 0.5)) {
        UV_PRECISION float weight = texel < 0.5 ? texel + 0.5 : texel - (texels - 0.5);
        return vec3((texels - 0.5) / texels, 0.5 / texels, weight);
    }
    return vec3(coordinate, coordinate, 0.0);
}

UV_PRECISION vec3 repeat_seam_flat(UV_PRECISION float coordinate, UV_PRECISION float texels) {
    UV_PRECISION float size = max(texels, 1.0);
    UV_PRECISION float texel = coordinate * size;
    UV_PRECISION float low = 1.0 - step(0.5, texel);
    UV_PRECISION float high = step(size - 0.5, texel);
    UV_PRECISION float at = max(low, high) * step(0.5, texels);
    UV_PRECISION float weight = at * (low * (texel + 0.5) + (1.0 - low) * (texel - (size - 0.5)));
    return vec3(mix(coordinate, (size - 0.5) / size, at), mix(coordinate, 0.5 / size, at), weight);
}
";

const PLAIN: &str = "
void main() {
    gl_FragColor = texture2D(u_tex, repeat_uv());
}";

const FOUR_SAMPLES: &str = "
void main() {
    UV_PRECISION vec2 uv = repeat_uv();
    vec4 sampled;
    if (u_repeat_seams.x > 0.0 || u_repeat_seams.y > 0.0) {
        UV_PRECISION vec3 across = repeat_seam(uv.x, u_repeat_seams.x);
        UV_PRECISION vec3 down = repeat_seam(uv.y, u_repeat_seams.y);
        vec4 top = mix(texture2D(u_tex, vec2(across.x, down.x)),
                       texture2D(u_tex, vec2(across.y, down.x)), across.z);
        vec4 bottom = mix(texture2D(u_tex, vec2(across.x, down.y)),
                          texture2D(u_tex, vec2(across.y, down.y)), across.z);
        sampled = mix(top, bottom, down.z);
    } else {
        sampled = texture2D(u_tex, uv);
    }
    gl_FragColor = sampled;
}";

const BRANCHING: &str = "
void main() {
    UV_PRECISION vec2 uv = repeat_uv();
    vec4 sampled;
    if (u_repeat_seams.x > 0.0 || u_repeat_seams.y > 0.0) {
        UV_PRECISION vec3 across = repeat_seam(uv.x, u_repeat_seams.x);
        UV_PRECISION vec3 down = repeat_seam(uv.y, u_repeat_seams.y);
        sampled = texture2D(u_tex, vec2(across.x, down.x));
        if (across.z > 0.0) {
            sampled = mix(sampled, texture2D(u_tex, vec2(across.y, down.x)), across.z);
        }
        if (down.z > 0.0) {
            vec4 below = texture2D(u_tex, vec2(across.x, down.y));
            if (across.z > 0.0) {
                below = mix(below, texture2D(u_tex, vec2(across.y, down.y)), across.z);
            }
            sampled = mix(sampled, below, down.z);
        }
    } else {
        sampled = texture2D(u_tex, uv);
    }
    gl_FragColor = sampled;
}";

const BRANCHLESS: &str = "
void main() {
    UV_PRECISION vec2 uv = repeat_uv();
    vec4 sampled;
    if (u_repeat_seams.x > 0.0 || u_repeat_seams.y > 0.0) {
        UV_PRECISION vec3 across = repeat_seam_flat(uv.x, u_repeat_seams.x);
        UV_PRECISION vec3 down = repeat_seam_flat(uv.y, u_repeat_seams.y);
        sampled = mix(texture2D(u_tex, vec2(across.x, down.x)),
                      texture2D(u_tex, vec2(across.y, down.x)), across.z);
        if (u_repeat_seams.y > 0.0) {
            vec4 below = mix(texture2D(u_tex, vec2(across.x, down.y)),
                             texture2D(u_tex, vec2(across.y, down.y)), across.z);
            sampled = mix(sampled, below, down.z);
        }
    } else {
        sampled = texture2D(u_tex, uv);
    }
    gl_FragColor = sampled;
}";

unsafe fn program(gl: &glow::Context, main: &str) -> glow::NativeProgram {
    let program = gl.create_program().unwrap();
    let fragment = format!("{HEADER}{main}");
    for (kind, source) in [
        (glow::VERTEX_SHADER, VERTEX),
        (glow::FRAGMENT_SHADER, fragment.as_str()),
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
    program
}

unsafe fn set_uniforms(gl: &glow::Context, program: glow::NativeProgram, seams: f32) {
    gl.use_program(Some(program));
    let location = |name| gl.get_uniform_location(program, name);
    gl.uniform_1_i32(location("u_tex").as_ref(), 0);
    gl.uniform_4_f32(location("u_repeat_rect").as_ref(), 0.0, 0.0, 1.0, 1.0);
    gl.uniform_2_f32(location("u_repeat_axes").as_ref(), 1.0, 0.0);
    gl.uniform_2_f32(location("u_repeat_seams").as_ref(), seams, 0.0);
}

/// FNV-1a over a frame's pixels, to tell whether two variants drew alike.
fn hash(pixels: &[u8]) -> u64 {
    pixels.iter().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// Compiles and links every engine program as GLSL ES 1.00, as a host does
/// at start-up, and prints how long that took.
fn compile_engine_programs(gl: &glow::Context) {
    use engine_gl::{shader_source, ShaderDialect, ShaderVariant, STANDARD_SHADER_CONTRACT};
    let start = std::time::Instant::now();
    for variant in ShaderVariant::ALL {
        let source = shader_source(ShaderDialect::GlslEs100, variant);
        unsafe {
            let program = gl.create_program().unwrap();
            for (kind, text) in [
                (glow::VERTEX_SHADER, source.vertex.as_str()),
                (glow::FRAGMENT_SHADER, source.fragment.as_str()),
            ] {
                let shader = gl.create_shader(kind).unwrap();
                gl.shader_source(shader, text);
                gl.compile_shader(shader);
                assert!(
                    gl.get_shader_compile_status(shader),
                    "{variant:?}: {}",
                    gl.get_shader_info_log(shader)
                );
                gl.attach_shader(program, shader);
            }
            for (location, name) in STANDARD_SHADER_CONTRACT.attributes.iter().enumerate() {
                gl.bind_attrib_location(program, location as u32, name);
            }
            gl.link_program(program);
            assert!(gl.get_program_link_status(program), "{variant:?}");
        }
    }
    unsafe { gl.finish() };
    let seams = ShaderVariant::ALL
        .iter()
        .filter(|variant| variant.seams)
        .count();
    println!(
        "engine programs: {} compiled and linked in {:.1} ms ({seams} with seams)",
        ShaderVariant::COUNT,
        start.elapsed().as_secs_f64() * 1000.0
    );
}

pub fn run(frames: u32, layers: usize) {
    let context = gl::create().expect("GLES 2 context");
    let gl = &context.gl;
    for (key, value) in gl::info(gl) {
        println!("{key}: {value}");
    }
    compile_engine_programs(gl);
    let texels = unsafe { gl.get_parameter_i32(glow::MAX_TEXTURE_SIZE) } as u32;
    let target = Target::new(gl, WIDTH, HEIGHT);
    // Every texel differs from its neighbours, and the first and last columns
    // from each other.
    let pixels: Vec<u8> = (0..IMAGE_ROWS)
        .flat_map(|row| {
            (0..texels).flat_map(move |column| {
                [
                    (column * 37 + row * 11) as u8,
                    (column * 13 + 90) as u8,
                    if column == 0 { 255 } else { (row * 23) as u8 },
                    255,
                ]
            })
        })
        .collect();
    let texture = gl::texture(gl, RGBA8, texels, IMAGE_ROWS, Some(&pixels));
    unsafe {
        for parameter in [glow::TEXTURE_MIN_FILTER, glow::TEXTURE_MAG_FILTER] {
            gl.tex_parameter_i32(glow::TEXTURE_2D, parameter, glow::LINEAR as i32);
        }
        gl.disable(glow::BLEND);
    }
    let screen = [0.0, 0.0, WIDTH as f32, HEIGHT as f32];
    let quads = vec![target.quad(screen, [0.0, 0.0, REPEATS, 1.0]); layers];
    target.set_quads(gl, &quads);
    let draws = [gl::Draw {
        texture,
        palette: None,
        first_quad: 0,
        quads: layers,
    }];
    println!(
        "image {texels}x{IMAGE_ROWS} repeated {REPEATS} times across {WIDTH}x{HEIGHT}, \
         {layers} layers, {frames} frames each"
    );
    let clear = gl::time_frames(gl, &target, frames, || {});
    println!("{:<22} {clear:7.2} ms/frame", "clear only");
    let timed = |main: &str| {
        let start = std::time::Instant::now();
        let compiled = unsafe { program(gl, main) };
        unsafe { gl.finish() };
        println!(
            "compile and link: {:6.2} ms",
            start.elapsed().as_secs_f64() * 1000.0
        );
        compiled
    };
    let variants = [
        ("plain", timed(PLAIN), 0.0),
        ("branching, no seams", timed(BRANCHING), 0.0),
        ("four samples", timed(FOUR_SAMPLES), texels as f32),
        ("branching", timed(BRANCHING), texels as f32),
        ("branchless", timed(BRANCHLESS), texels as f32),
    ];
    let mut reference = None;
    for (name, program, seams) in variants {
        unsafe { set_uniforms(gl, program, seams) };
        let milliseconds = gl::time_frames(gl, &target, frames, || gl::draw(gl, &draws));
        let drawn = hash(&target.read(gl));
        let same = match reference {
            None if seams > 0.0 => {
                reference = Some(drawn);
                "reference"
            }
            Some(first) if seams > 0.0 && first == drawn => "same as four samples",
            Some(_) if seams > 0.0 => "DIFFERS from four samples",
            _ => "",
        };
        println!(
            "{name:<22} {milliseconds:7.2} ms/frame, {:6.2} ms per layer  {same}",
            (milliseconds - clear) / layers as f64
        );
    }
}
