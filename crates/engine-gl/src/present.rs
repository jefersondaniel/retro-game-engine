//! Presenting a logical-resolution frame (ADR 0040).
//!
//! With `RenderResolution::Logical`, hosts render the scene into an RGBA8
//! texture of exactly the logical size, then draw that texture once onto the
//! drawable, over the projection fit's content rect, with nearest
//! filtering. This module holds the shared, driver-free half: the present
//! program's sources for each dialect, the quad's vertices, when the quad
//! must be sent again ([`PresentQuadUpload`]), and what one present pass
//! submitted ([`PresentPass`]). Hosts own the framebuffer object, texture,
//! and buffer. Framebuffer objects and RGBA8 color attachments are core in
//! GLES2/WebGL1, so this stays on the baseline.

use engine_core::{PhysicalScissorRect, ProjectionFit, UVec2};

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
///
/// Its texture coordinate is interpolated at `UV_PRECISION`, as the sprite
/// programs' is: `highp` where the fragment stage has it on GLES. At
/// `mediump`, fp16 on most GLES GPUs, a coordinate past 0.5 is a multiple
/// of 1/2048, nearly half a texel of a 960-pixel image: the samples of a
/// linear present (a scene drawn larger than the output, then scaled down)
/// would blend unevenly across the right and top halves of the picture. GPUs without
/// `highp` there (Mali Utgard) read a varying passed straight to the
/// sampler at a higher precision anyway (`spec/references/gpu-mali.md`).
pub fn present_shader_source(dialect: ShaderDialect) -> (String, String) {
    let (vertex_prelude, fragment_prelude) = crate::shader::dialect_preludes(dialect);
    let vertex = format!(
        "{vertex_prelude}
ATTRIBUTE vec2 {PRESENT_POSITION_ATTRIBUTE};
ATTRIBUTE vec2 {PRESENT_TEX_COORD_ATTRIBUTE};
VARYING UV_PRECISION vec2 v_tex_coord;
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
VARYING UV_PRECISION vec2 v_tex_coord;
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

/// Bytes of the present quad: four vertices of [`PRESENT_VERTEX_FLOATS`]
/// 32-bit floats.
pub const PRESENT_QUAD_BYTES: usize = 4 * PRESENT_VERTEX_FLOATS * std::mem::size_of::<f32>();

/// What decides the present quad's vertices: the physical output and the
/// fitted content rect in it. The present filter and color don't move it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct PresentQuadKey {
    physical_output_size: UVec2,
    content_rect: PhysicalScissorRect,
}

impl PresentQuadKey {
    fn of(fit: ProjectionFit) -> Self {
        Self {
            physical_output_size: fit.physical_output_size,
            content_rect: fit.content_rect_physical(),
        }
    }
}

/// Whether a host's present quad buffer already holds the quad for a fit.
///
/// The quad only changes when the output is resized or the fit moves the
/// content, so a buffer that keeps it is sent again only then, rather than
/// on every presented frame. A host keeps one of these with the buffer and
/// calls [`PresentQuadUpload::forget`] whenever the buffer is created again
/// or its contents are lost.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PresentQuadUpload {
    uploaded: Option<PresentQuadKey>,
}

impl PresentQuadUpload {
    /// The quad's bytes when the buffer doesn't hold the quad for `fit`
    /// yet; `None` when it does. Giving the bytes counts them as sent, so
    /// call this only when the upload follows.
    pub fn bytes_to_upload(&mut self, fit: ProjectionFit) -> Option<[u8; PRESENT_QUAD_BYTES]> {
        let key = PresentQuadKey::of(fit);
        if self.uploaded == Some(key) {
            return None;
        }
        self.uploaded = Some(key);
        let mut bytes = [0u8; PRESENT_QUAD_BYTES];
        for (chunk, value) in bytes.chunks_exact_mut(4).zip(present_quad(fit)) {
            chunk.copy_from_slice(&value.to_ne_bytes());
        }
        Some(bytes)
    }

    /// The buffer was created again, or lost what it held: the next present
    /// sends the quad.
    pub fn forget(&mut self) {
        self.uploaded = None;
    }
}

/// What one present pass submitted to the driver, apart from the scene's
/// own draws and uploads (`RenderStats` counts only those).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PresentPass {
    /// Draw calls: 1 when the kept image was drawn onto the drawable. The
    /// two that repeat its edges for a frontend (`EdgeRepeat`) aren't counted.
    pub draw_calls: u32,
    /// Buffer uploads: 1 when the quad was sent, 0 when the buffer kept it.
    pub buffer_uploads: u32,
    /// Bytes those uploads sent.
    pub buffer_upload_bytes: u32,
}

impl PresentPass {
    /// A pass that drew the image, having sent `uploaded` quad bytes first
    /// (0 when the buffer kept the quad).
    pub fn drawn(uploaded: usize) -> Self {
        Self {
            draw_calls: 1,
            buffer_uploads: u32::from(uploaded > 0),
            buffer_upload_bytes: uploaded as u32,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine_core::{uvec2, Projection, ViewportConfig};

    #[test]
    fn the_quad_is_sent_once_while_the_fit_stays_and_again_when_it_moves_or_is_forgotten() {
        let mut upload = PresentQuadUpload::default();
        let letterboxed = fit(Projection::IntegerScale, uvec2(1280, 800));
        let first = upload
            .bytes_to_upload(letterboxed)
            .expect("a new buffer gets the quad");
        assert_eq!(first.len(), 64, "four vertices of four floats");
        for _ in 0..3 {
            assert_eq!(
                upload.bytes_to_upload(letterboxed),
                None,
                "the buffer holds it"
            );
        }
        // A resize moves the quad, and so does a fit that moves the content
        // within the same output.
        let resized = fit(Projection::IntegerScale, uvec2(1920, 1080));
        assert!(upload.bytes_to_upload(resized).is_some());
        assert_eq!(upload.bytes_to_upload(resized), None);
        let stretched = fit(Projection::Stretch, uvec2(1920, 1080));
        assert!(
            upload.bytes_to_upload(stretched).is_some(),
            "the content rect moved"
        );
        // A buffer created again, as after a context reset, holds nothing.
        upload.forget();
        assert!(upload.bytes_to_upload(stretched).is_some());
        assert_eq!(upload.bytes_to_upload(stretched), None);
    }

    #[test]
    fn the_bytes_sent_are_the_quads_floats() {
        let fit = fit(Projection::IntegerScale, uvec2(1280, 800));
        let bytes = PresentQuadUpload::default().bytes_to_upload(fit).unwrap();
        let floats: Vec<f32> = bytes
            .chunks_exact(4)
            .map(|chunk| f32::from_ne_bytes(chunk.try_into().unwrap()))
            .collect();
        assert_eq!(floats, present_quad(fit));
    }

    #[test]
    fn a_pass_counts_its_draw_and_only_the_upload_it_made() {
        assert_eq!(
            PresentPass::drawn(PRESENT_QUAD_BYTES),
            PresentPass {
                draw_calls: 1,
                buffer_uploads: 1,
                buffer_upload_bytes: 64,
            }
        );
        assert_eq!(
            PresentPass::drawn(0),
            PresentPass {
                draw_calls: 1,
                buffer_uploads: 0,
                buffer_upload_bytes: 0,
            }
        );
        assert_eq!(PresentPass::default().draw_calls, 0, "no pass, no draw");
    }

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
    fn the_texture_coordinate_is_interpolated_at_high_precision_where_gles_has_it() {
        let (vertex, fragment) = present_shader_source(ShaderDialect::GlslEs100);
        assert!(vertex.contains("#define UV_PRECISION highp"));
        assert!(fragment.contains("#ifdef GL_FRAGMENT_PRECISION_HIGH\n#define UV_PRECISION highp"));
        for dialect in [
            ShaderDialect::GlslEs100,
            ShaderDialect::Glsl120Compat,
            ShaderDialect::Glsl150Core,
        ] {
            let (vertex, fragment) = present_shader_source(dialect);
            for source in [vertex, fragment] {
                assert!(source.contains("VARYING UV_PRECISION vec2 v_tex_coord;"));
                assert!(source.contains("#define UV_PRECISION"));
            }
        }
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
