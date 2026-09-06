use super::*;

#[test]
fn webgl1_and_gles2_select_es100_baseline() {
    assert_eq!(
        GlCapabilities::webgl1(GlLimits::baseline_2d())
            .validate()
            .expect("webgl1")
            .dialect,
        crate::ShaderDialect::GlslEs100
    );
    assert_eq!(
        GlCapabilities::gles2(GlLimits::baseline_2d())
            .validate()
            .expect("gles2")
            .dialect,
        crate::ShaderDialect::GlslEs100
    );
}

#[test]
fn compatibility_profiles_select_glsl120() {
    assert_eq!(
        GlCapabilities::desktop_gl(DesktopGlProfile::Compatibility, GlLimits::baseline_2d())
            .validate()
            .expect("desktop compat")
            .dialect,
        crate::ShaderDialect::Glsl120Compat
    );
    assert_eq!(
        GlCapabilities::libretro(LibretroGlContext::OpenGL, GlLimits::baseline_2d())
            .validate()
            .expect("libretro compat")
            .dialect,
        crate::ShaderDialect::Glsl120Compat
    );
}

#[test]
fn libretro_gles_contexts_use_es100_baseline() {
    for context in [LibretroGlContext::OpenGlEs2, LibretroGlContext::OpenGlEs3] {
        assert_eq!(
            GlCapabilities::libretro(context, GlLimits::baseline_2d())
                .validate()
                .expect("libretro gles")
                .dialect,
            crate::ShaderDialect::GlslEs100
        );
    }
}

#[test]
fn core_profiles_are_rejected_until_core_dialect_exists() {
    for caps in [
        GlCapabilities::desktop_gl(DesktopGlProfile::Core, GlLimits::baseline_2d()),
        GlCapabilities::libretro(LibretroGlContext::OpenGlCore, GlLimits::baseline_2d()),
    ] {
        assert!(matches!(
            caps.validate(),
            Err(GlPlanError::UnsupportedShaderDialect(
                "core GL profiles require deferred Glsl150Core"
            ))
        ));
    }
}

#[test]
fn missing_baseline_caps_are_rejected() {
    let caps = GlCapabilities::from_parts(
        GlLimits::baseline_2d(),
        SubmissionCaps::baseline_2d().without_dynamic_index_buffers(),
        TextureCaps::baseline_2d(),
        ShaderSupport::dialect(crate::ShaderDialect::GlslEs100),
    );
    assert!(matches!(
        caps.validate(),
        Err(GlPlanError::MissingCapability("dynamic index buffers"))
    ));
}

#[test]
fn production_parts_constructor_rejects_missing_facets() {
    let cases = [
        (
            SubmissionCaps::baseline_2d().without_dynamic_vertex_buffers(),
            TextureCaps::baseline_2d(),
            "dynamic vertex buffers",
        ),
        (
            SubmissionCaps::baseline_2d().without_u16_draw_elements(),
            TextureCaps::baseline_2d(),
            "u16 draw elements",
        ),
        (
            SubmissionCaps::baseline_2d().without_buffer_sub_data(),
            TextureCaps::baseline_2d(),
            "buffer sub data updates",
        ),
        (
            SubmissionCaps::baseline_2d().without_blend(),
            TextureCaps::baseline_2d(),
            "blend",
        ),
        (
            SubmissionCaps::baseline_2d().without_scissor(),
            TextureCaps::baseline_2d(),
            "scissor",
        ),
        (
            SubmissionCaps::baseline_2d().without_viewport(),
            TextureCaps::baseline_2d(),
            "viewport",
        ),
        (
            SubmissionCaps::baseline_2d(),
            TextureCaps::baseline_2d().without_rgba_upload(),
            "RGBA texture upload",
        ),
    ];

    for (submission, texture, expected) in cases {
        let caps = GlCapabilities::from_parts(
            GlLimits::baseline_2d(),
            submission,
            texture,
            ShaderSupport::dialect(crate::ShaderDialect::GlslEs100),
        );
        assert!(matches!(
            caps.validate(),
            Err(GlPlanError::MissingCapability(found)) if found == expected
        ));
    }
}

#[test]
fn fallback_matches_webgl1_baseline() {
    #[allow(deprecated)]
    let fallback = GlCapabilities::fallback();
    assert_eq!(
        fallback.validate().expect("fallback"),
        GlCapabilities::webgl1(GlLimits::baseline_2d())
            .validate()
            .expect("webgl1")
    );
}

#[test]
fn zero_limits_are_rejected() {
    let caps = GlCapabilities::webgl1(GlLimits::baseline_2d().with_max_quads_per_batch(0));
    assert!(matches!(
        caps.validate(),
        Err(GlPlanError::InvalidLimit {
            name: "max_quads_per_batch",
            value: 0
        })
    ));
}
