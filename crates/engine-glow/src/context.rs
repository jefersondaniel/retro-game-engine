//! Validate driver capabilities and reestablish state at host handoff boundaries.
//!
//! No window, frontend callback, or framebuffer ownership lives here. GLES2 is
//! the minimum embedded path; newer state requires core or advertised extension support.
//! Desktop core profiles (3.2+, required on macOS) run the GLSL 1.50 dialect and
//! need an engine-owned vertex array object, because core profile has no
//! default VAO (see `GlBuffers`).
use engine_core::{RendererBackendCaps, UVec2};
use engine_gl::{LibretroGlContext, ShaderDialect};
use glow::HasContext;
use std::num::NonZeroU32;

/// Whether another renderer may change GL state between submitted frames.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContextOwnership {
    Exclusive,
    Shared,
}

pub(super) struct DriverContext {
    ownership: ContextOwnership,
    dialect: ShaderDialect,
    caps: RendererBackendCaps,
    embedded: bool,
    modern_buffers: bool,
    unpack_subimage: bool,
    vertex_arrays: bool,
    rasterizer_discard: bool,
    sampler_objects: bool,
    framebuffer_srgb: bool,
    core_profile: bool,
    vertex_input: VertexInputFeatures,
}

impl DriverContext {
    pub(super) fn new(
        gl: &glow::Context,
        requested: LibretroGlContext,
        ownership: ContextOwnership,
        max_output_size: UVec2,
    ) -> anyhow::Result<Self> {
        let version = gl.version();
        let dialect =
            validate_version(requested, version.major, version.minor, version.is_embedded)?;
        let core_profile = requested == LibretroGlContext::OpenGlCore;
        // Query the profile mask only where it exists; GL2 and GLES2 must never
        // receive a query for a newer enum. A core context handed over where a
        // compatibility one was requested would reject the GLSL 1.20 program.
        if !core_profile && !version.is_embedded && (version.major, version.minor) >= (3, 2) {
            let mask = unsafe { gl.get_parameter_i32(glow::CONTEXT_PROFILE_MASK) };
            if mask & glow::CONTEXT_CORE_PROFILE_BIT as i32 != 0 {
                anyhow::bail!(
                    "got a desktop core-profile context where compatibility GL was requested; \
                     request OpenGlCore for core profiles"
                );
            }
        }
        let mut viewport = [0i32; 2];
        let texture;
        unsafe {
            gl.get_parameter_i32_slice(glow::MAX_VIEWPORT_DIMS, &mut viewport);
            texture = gl.get_parameter_i32(glow::MAX_TEXTURE_SIZE);
        }
        let caps = limit_caps(texture, viewport, max_output_size, core_profile)?;
        Ok(Self {
            ownership,
            dialect,
            caps,
            vertex_input: VertexInputFeatures::new(
                (version.major, version.minor),
                version.is_embedded,
                |name| gl.supported_extensions().contains(name),
            ),
            embedded: version.is_embedded,
            core_profile,
            modern_buffers: !version.is_embedded || version.major >= 3,
            unpack_subimage: supports_unpack_subimage(
                version.major,
                version.is_embedded,
                gl.supported_extensions().contains("GL_EXT_unpack_subimage"),
            ),
            vertex_arrays: version.major >= 3
                || gl
                    .supported_extensions()
                    .contains("GL_OES_vertex_array_object")
                || gl
                    .supported_extensions()
                    .contains("GL_ARB_vertex_array_object"),
            rasterizer_discard: version.major >= 3,
            sampler_objects: if version.is_embedded {
                version.major >= 3
            } else {
                (version.major, version.minor) >= (3, 3)
            },
            framebuffer_srgb: !version.is_embedded
                && (version.major >= 3
                    || gl
                        .supported_extensions()
                        .contains("GL_EXT_framebuffer_sRGB")),
        })
    }

    pub(super) fn dialect(&self) -> ShaderDialect {
        self.dialect
    }
    pub(super) fn backend_caps(&self) -> RendererBackendCaps {
        self.caps
    }
    /// Core profiles have no default vertex array object; buffers must bind
    /// their own before any attribute or element-buffer state is touched.
    pub(super) fn needs_owned_vertex_array(&self) -> bool {
        self.core_profile
    }

    /// Core profiles removed `LUMINANCE`; index textures use `R8` there.
    pub(super) fn is_core_profile(&self) -> bool {
        self.core_profile
    }

    pub(super) fn is_shared(&self) -> bool {
        self.ownership == ContextOwnership::Shared
    }

    pub(super) fn has_attribute_divisors(&self) -> bool {
        self.vertex_input.divisors
    }

    pub(super) fn validate_frame(
        &self,
        size: UVec2,
        framebuffer: Option<u32>,
    ) -> anyhow::Result<()> {
        validate_frame(
            self.ownership,
            self.caps.max_logical_viewport_size,
            size,
            framebuffer,
        )
    }

    pub(super) fn finish_frame(&self, gl: &glow::Context) {
        if !self.is_shared() {
            return;
        }
        unsafe {
            gl.use_program(None);
            gl.bind_buffer(glow::ARRAY_BUFFER, None);
            gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, None);
            gl.active_texture(glow::TEXTURE1);
            gl.bind_texture(glow::TEXTURE_2D, None);
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, None);
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            gl.disable(glow::SCISSOR_TEST);
            gl.disable(glow::BLEND);
        }
    }

    pub(super) fn begin_frame(&self, gl: &glow::Context, framebuffer: Option<u32>) {
        unsafe {
            if let Some(framebuffer) = framebuffer {
                gl.bind_framebuffer(
                    glow::FRAMEBUFFER,
                    NonZeroU32::new(framebuffer).map(glow::NativeFramebuffer),
                );
            }
            if !self.is_shared() {
                return;
            }
            gl.active_texture(glow::TEXTURE0);
            gl.disable(glow::DEPTH_TEST);
            gl.disable(glow::CULL_FACE);
            gl.disable(glow::STENCIL_TEST);
            gl.disable(glow::POLYGON_OFFSET_FILL);
            gl.disable(glow::SAMPLE_ALPHA_TO_COVERAGE);
            gl.disable(glow::SAMPLE_COVERAGE);
            gl.color_mask(true, true, true, true);
            gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 1);
            if self.modern_buffers {
                gl.bind_buffer(glow::PIXEL_UNPACK_BUFFER, None);
            }
            // ES2 can expose row/skip unpack state without pixel buffer objects.
            // Restore packed CPU-slice layout before any texture upload: stale
            // frontend strides or offsets can read beyond that slice.
            if self.unpack_subimage {
                gl.pixel_store_i32(glow::UNPACK_ROW_LENGTH, 0);
                gl.pixel_store_i32(glow::UNPACK_SKIP_PIXELS, 0);
                gl.pixel_store_i32(glow::UNPACK_SKIP_ROWS, 0);
            }
            if self.vertex_arrays {
                // The default VAO is legal on these profiles. Use optional
                // ES2 VAO support only when advertised: a frontend may bind
                // an extension VAO, but the baseline does not require one.
                gl.bind_vertex_array(None);
            }
            if self.vertex_input.programmable_restart {
                gl.disable(glow::PRIMITIVE_RESTART);
            }
            if self.vertex_input.fixed_restart {
                gl.disable(glow::PRIMITIVE_RESTART_FIXED_INDEX);
            }
            if self.rasterizer_discard {
                gl.disable(glow::RASTERIZER_DISCARD);
            }
            if self.sampler_objects {
                // A frontend sampler (a mipmap filter, say) on either unit
                // would override the draw texture's or the palette page's
                // sampling; an incomplete palette page samples black.
                gl.bind_sampler(0, None);
                gl.bind_sampler(1, None);
            }
            if self.framebuffer_srgb {
                gl.disable(glow::FRAMEBUFFER_SRGB);
            }
            if !self.embedded {
                // Fixed-function state can still affect shader draws on a
                // desktop compatibility context.
                gl.disable(0x0BC0); // GL_ALPHA_TEST
                gl.disable(glow::COLOR_LOGIC_OP);
                gl.polygon_mode(glow::FRONT_AND_BACK, glow::FILL);
            }
        }
    }
}

fn supports_unpack_subimage(major: u32, embedded: bool, extension: bool) -> bool {
    !embedded || major >= 3 || extension
}

// Vertex divisors are VAO state; restart is context state. Neither may retain
// frontend values when submitting the engine's ordinary indexed triangles.
struct VertexInputFeatures {
    divisors: bool,
    programmable_restart: bool,
    fixed_restart: bool,
}

impl VertexInputFeatures {
    fn new(version: (u32, u32), embedded: bool, extension: impl Fn(&str) -> bool) -> Self {
        Self {
            divisors: (if embedded {
                version >= (3, 0)
            } else {
                version >= (3, 3)
            }) || extension("GL_ARB_instanced_arrays")
                || extension("GL_EXT_instanced_arrays")
                || extension("GL_ANGLE_instanced_arrays"),
            programmable_restart: !embedded && version >= (3, 1),
            fixed_restart: if embedded {
                version >= (3, 0)
            } else {
                version >= (4, 3) || extension("GL_ARB_ES3_compatibility")
            },
        }
    }
}

fn validate_version(
    context: LibretroGlContext,
    major: u32,
    minor: u32,
    embedded: bool,
) -> anyhow::Result<ShaderDialect> {
    let valid = match context {
        LibretroGlContext::OpenGL => !embedded && (major, minor) >= (2, 1),
        LibretroGlContext::OpenGlEs2 => embedded && major >= 2,
        LibretroGlContext::OpenGlEs3 => embedded && major >= 3,
        LibretroGlContext::OpenGlCore => !embedded && (major, minor) >= (3, 2),
    };
    if !valid {
        anyhow::bail!(
            "unsupported GL context: requested {context:?}, actual {} {major}.{minor}",
            if embedded { "GLES" } else { "desktop GL" }
        );
    }
    Ok(match context {
        _ if embedded => ShaderDialect::GlslEs100,
        LibretroGlContext::OpenGlCore => ShaderDialect::Glsl150Core,
        _ => ShaderDialect::Glsl120Compat,
    })
}

fn limit_caps(
    texture: i32,
    viewport: [i32; 2],
    host: UVec2,
    core_profile: bool,
) -> anyhow::Result<RendererBackendCaps> {
    if texture <= 0 || viewport[0] <= 0 || viewport[1] <= 0 || host.x == 0 || host.y == 0 {
        anyhow::bail!("invalid GL or host drawable limits: texture={texture}, viewport={viewport:?}, host={host:?}");
    }
    let texture_size = UVec2::splat(texture as u32);
    Ok(RendererBackendCaps {
        max_texture_size: texture_size,
        max_logical_viewport_size: UVec2::new(viewport[0] as u32, viewport[1] as u32)
            .min(texture_size)
            .min(host),
        uploads_textures: true,
        // One-byte textures are `R8` on core profiles, which reads as red.
        grey_textures: !core_profile,
    })
}

fn validate_frame(
    ownership: ContextOwnership,
    maximum: UVec2,
    size: UVec2,
    framebuffer: Option<u32>,
) -> anyhow::Result<()> {
    if ownership == ContextOwnership::Shared && framebuffer.is_none() {
        anyhow::bail!("shared GL render requires the frontend's current framebuffer");
    }
    if size.x > maximum.x || size.y > maximum.y {
        anyhow::bail!(
            "drawable {}x{} exceeds GL/host limit {}x{}",
            size.x,
            size.y,
            maximum.x,
            maximum.y
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn es2_unpack_subimage_does_not_require_pixel_buffers() {
        assert!(!supports_unpack_subimage(2, true, false));
        assert!(supports_unpack_subimage(2, true, true));
        assert!(supports_unpack_subimage(3, true, false));
        assert!(supports_unpack_subimage(2, false, false));
    }

    #[test]
    fn vertex_input_cleanup_only_uses_supported_features() {
        for (version, embedded) in [((2, 0), true), ((2, 1), false)] {
            let baseline = VertexInputFeatures::new(version, embedded, |_| false);
            assert!(!baseline.divisors);
            assert!(!baseline.programmable_restart);
            assert!(!baseline.fixed_restart);
            for name in [
                "GL_ARB_instanced_arrays",
                "GL_EXT_instanced_arrays",
                "GL_ANGLE_instanced_arrays",
            ] {
                let extended = VertexInputFeatures::new(version, embedded, |query| query == name);
                assert!(extended.divisors);
                assert!(!extended.programmable_restart);
                assert!(!extended.fixed_restart);
            }
        }
        let es3 = VertexInputFeatures::new((3, 0), true, |_| false);
        assert!(es3.divisors && es3.fixed_restart && !es3.programmable_restart);
        let gl31 = VertexInputFeatures::new((3, 1), false, |_| false);
        assert!(gl31.programmable_restart && !gl31.divisors && !gl31.fixed_restart);
        let gl33 = VertexInputFeatures::new((3, 3), false, |_| false);
        assert!(gl33.divisors && gl33.programmable_restart && !gl33.fixed_restart);
        let gl43 = VertexInputFeatures::new((4, 3), false, |_| false);
        assert!(gl43.divisors && gl43.programmable_restart && gl43.fixed_restart);
        let gl_compat =
            VertexInputFeatures::new((3, 3), false, |name| name == "GL_ARB_ES3_compatibility");
        assert!(gl_compat.fixed_restart);
    }

    #[test]
    fn profiles_require_real_baseline_and_core_needs_3_2() {
        assert_eq!(
            validate_version(LibretroGlContext::OpenGlEs2, 2, 0, true).unwrap(),
            ShaderDialect::GlslEs100
        );
        assert_eq!(
            validate_version(LibretroGlContext::OpenGlEs3, 3, 0, true).unwrap(),
            ShaderDialect::GlslEs100
        );
        assert!(validate_version(LibretroGlContext::OpenGlEs3, 2, 0, true).is_err());
        assert!(validate_version(LibretroGlContext::OpenGL, 2, 0, false).is_err());
        assert_eq!(
            validate_version(LibretroGlContext::OpenGlCore, 4, 1, false).unwrap(),
            ShaderDialect::Glsl150Core
        );
        assert!(validate_version(LibretroGlContext::OpenGlCore, 3, 1, false).is_err());
        assert!(validate_version(LibretroGlContext::OpenGlCore, 3, 2, true).is_err());
        assert!(validate_version(LibretroGlContext::OpenGL, 3, 0, true).is_err());
    }
    #[test]
    fn old_driver_and_host_limits_constrain_geometry() {
        let caps = limit_caps(2048, [4096, 1024], UVec2::new(320, 240), false).unwrap();
        assert_eq!(caps.max_logical_viewport_size, UVec2::new(320, 240));
        let caps = limit_caps(2048, [4096, 1024], UVec2::splat(u32::MAX), false).unwrap();
        assert_eq!(caps.max_logical_viewport_size, UVec2::new(2048, 1024));
        assert!(limit_caps(0, [4096, 1024], UVec2::ONE, false).is_err());
    }
    #[test]
    fn a_core_profile_draws_no_grey_picture_from_one_byte_per_texel() {
        for core_profile in [false, true] {
            let caps = limit_caps(2048, [2048; 2], UVec2::splat(2048), core_profile).unwrap();
            assert!(caps.uploads_textures);
            assert_eq!(caps.grey_textures, !core_profile);
        }
    }
    #[test]
    fn framebuffer_zero_is_valid_but_absent_shared_framebuffer_is_not() {
        assert!(validate_frame(
            ContextOwnership::Shared,
            UVec2::splat(1024),
            UVec2::new(320, 240),
            Some(0)
        )
        .is_ok());
        assert!(validate_frame(
            ContextOwnership::Shared,
            UVec2::splat(1024),
            UVec2::new(320, 240),
            None
        )
        .is_err());
        assert!(validate_frame(
            ContextOwnership::Exclusive,
            UVec2::splat(1024),
            UVec2::new(320, 240),
            None
        )
        .is_ok());
        assert!(validate_frame(
            ContextOwnership::Shared,
            UVec2::splat(128),
            UVec2::new(320, 240),
            Some(1)
        )
        .is_err());
    }
}
