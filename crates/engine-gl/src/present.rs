//! Presenting a logical-resolution frame (ADR 0040).
//!
//! With `RenderResolution::Logical`, hosts render the scene into an RGBA8
//! texture of exactly the logical size, then draw that texture once onto the
//! drawable, over the projection fit's content rect, with nearest
//! filtering. This module holds the shared, driver-free half: the present
//! program's sources for each dialect and the quad's vertices. Hosts own the
//! framebuffer object, texture, and buffer. Framebuffer objects and RGBA8
//! color attachments are core in GLES2/WebGL1, so this stays on the
//! baseline.

use engine_core::ProjectionFit;

use crate::ShaderDialect;

/// Vertex attribute locations the present program binds before linking.
pub const PRESENT_POSITION_LOCATION: u32 = 0;
pub const PRESENT_TEX_COORD_LOCATION: u32 = 1;
pub const PRESENT_POSITION_ATTRIBUTE: &str = "a_position";
pub const PRESENT_TEX_COORD_ATTRIBUTE: &str = "a_tex_coord";
/// The sampler uniform, always texture unit 0.
pub const PRESENT_TEXTURE_UNIFORM: &str = "u_frame";
/// The `PresentColor` multiply (RGB) and add (RGB) uniforms. The shown
/// color is `clamp(texel * multiply + add)`; alpha is the texel's.
pub const PRESENT_MULTIPLY_UNIFORM: &str = "u_present_multiply";
pub const PRESENT_ADD_UNIFORM: &str = "u_present_add";

/// Floats per present vertex: clip-space x, y, then u, v.
pub const PRESENT_VERTEX_FLOATS: usize = 4;

/// Vertex and fragment source of the present program for `dialect`.
pub fn present_shader_source(dialect: ShaderDialect) -> (String, String) {
    let (vertex_prelude, fragment_prelude) = match dialect {
        ShaderDialect::GlslEs100 => (
            "#define ATTRIBUTE attribute\n#define VARYING varying\n",
            "precision mediump float;\n#define VARYING varying\n#define TEXTURE texture2D\n#define FRAG_COLOR gl_FragColor\n",
        ),
        ShaderDialect::Glsl120Compat => (
            "#version 120\n#define ATTRIBUTE attribute\n#define VARYING varying\n",
            "#version 120\n#define VARYING varying\n#define TEXTURE texture2D\n#define FRAG_COLOR gl_FragColor\n",
        ),
        ShaderDialect::Glsl150Core => (
            "#version 150\n#define ATTRIBUTE in\n#define VARYING out\n",
            "#version 150\n#define VARYING in\n#define TEXTURE texture\n#define FRAG_COLOR o_color\nout vec4 o_color;\n",
        ),
    };
    let vertex = format!(
        "{vertex_prelude}
ATTRIBUTE vec2 {PRESENT_POSITION_ATTRIBUTE};
ATTRIBUTE vec2 {PRESENT_TEX_COORD_ATTRIBUTE};
VARYING vec2 v_tex_coord;
void main() {{
    v_tex_coord = {PRESENT_TEX_COORD_ATTRIBUTE};
    gl_Position = vec4({PRESENT_POSITION_ATTRIBUTE}, 0.0, 1.0);
}}
"
    );
    let fragment = format!(
        "{fragment_prelude}
uniform sampler2D {PRESENT_TEXTURE_UNIFORM};
uniform vec3 {PRESENT_MULTIPLY_UNIFORM};
uniform vec3 {PRESENT_ADD_UNIFORM};
VARYING vec2 v_tex_coord;
void main() {{
    vec4 texel = TEXTURE({PRESENT_TEXTURE_UNIFORM}, v_tex_coord);
    vec3 shown = clamp(texel.rgb * {PRESENT_MULTIPLY_UNIFORM} + {PRESENT_ADD_UNIFORM}, 0.0, 1.0);
    FRAG_COLOR = vec4(shown, texel.a);
}}
"
    );
    (vertex, fragment)
}

/// The present quad as a 4-vertex triangle strip covering `fit`'s content
/// rect: bottom-left, bottom-right, top-left, top-right. The scene texture
/// was drawn with the same clip-space mapping as the drawable, so texture
/// row 0 is the bottom of the image and the quad maps it straight.
pub fn present_quad(fit: ProjectionFit) -> [f32; 4 * PRESENT_VERTEX_FLOATS] {
    let output = fit
        .physical_output_size
        .as_vec2()
        .max(engine_core::Vec2::ONE);
    let rect = fit.content_rect_physical();
    let left = rect.x as f32 / output.x * 2.0 - 1.0;
    let right = (rect.x as f32 + rect.width as f32) / output.x * 2.0 - 1.0;
    let top = 1.0 - rect.y as f32 / output.y * 2.0;
    let bottom = 1.0 - (rect.y as f32 + rect.height as f32) / output.y * 2.0;
    [
        left, bottom, 0.0, 0.0, //
        right, bottom, 1.0, 0.0, //
        left, top, 0.0, 1.0, //
        right, top, 1.0, 1.0,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine_core::{uvec2, Projection, ViewportConfig};

    fn fit(projection: Projection, output: engine_core::UVec2) -> ProjectionFit {
        ViewportConfig {
            size: uvec2(320, 240),
            projection,
        }
        .fit_to_physical_output(output)
    }

    #[test]
    fn integer_scale_quad_centers_the_scaled_frame() {
        // 3x of 320x240 is 960x720, centered in 1280x800: 160 px bars left
        // and right, 40 px top and bottom.
        let quad = present_quad(fit(Projection::IntegerScale, uvec2(1280, 800)));
        let (left, bottom) = (quad[0], quad[1]);
        let (right, top) = (quad[12], quad[13]);
        assert!((left - (160.0 / 1280.0 * 2.0 - 1.0)).abs() < 1e-6);
        assert!((right - (1120.0 / 1280.0 * 2.0 - 1.0)).abs() < 1e-6);
        assert!((top - (1.0 - 40.0 / 800.0 * 2.0)).abs() < 1e-6);
        assert!((bottom - (1.0 - 760.0 / 800.0 * 2.0)).abs() < 1e-6);
        assert_eq!(&quad[2..4], &[0.0, 0.0]);
        assert_eq!(&quad[14..16], &[1.0, 1.0]);
    }

    #[test]
    fn stretch_quad_fills_the_output() {
        let quad = present_quad(fit(Projection::Stretch, uvec2(1000, 500)));
        assert_eq!(
            [quad[0], quad[1], quad[12], quad[13]],
            [-1.0, -1.0, 1.0, 1.0]
        );
    }

    #[test]
    fn every_dialect_declares_the_shared_names() {
        for dialect in [
            ShaderDialect::GlslEs100,
            ShaderDialect::Glsl120Compat,
            ShaderDialect::Glsl150Core,
        ] {
            let (vertex, fragment) = present_shader_source(dialect);
            assert!(vertex.contains(PRESENT_POSITION_ATTRIBUTE));
            assert!(vertex.contains(PRESENT_TEX_COORD_ATTRIBUTE));
            assert!(fragment.contains(PRESENT_TEXTURE_UNIFORM));
            assert!(fragment.contains(PRESENT_MULTIPLY_UNIFORM));
            assert!(fragment.contains(PRESENT_ADD_UNIFORM));
        }
    }
}
