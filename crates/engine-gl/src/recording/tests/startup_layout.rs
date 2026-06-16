//! Startup contract checks for capabilities, shader dialects, and vertex layout.
//!
//! This module keeps recorder startup assertions separate from frame recording
//! so capability failures remain focused and free of host/backend handles.

use super::*;

#[test]
fn capability_and_layout_startup_records_baselines_and_rejects_missing_caps() {
    let webgl = record_startup_contract(GlCapabilities::webgl1(GlLimits::baseline_2d()))
        .expect("webgl baseline");
    let gles2 = record_startup_contract(GlCapabilities::gles2(GlLimits::baseline_2d()))
        .expect("gles2 baseline");
    let libretro = record_startup_contract(GlCapabilities::libretro(
        LibretroGlContext::OpenGlEs2,
        GlLimits::baseline_2d(),
    ))
    .expect("libretro gles2 baseline");

    for startup in [webgl, gles2, libretro] {
        assert_eq!(startup.shader_dialect, ShaderDialect::GlslEs100);
        assert_eq!(startup.index_element, RecordedIndexElement::U16);
        assert_eq!(startup.path, crate::SubmissionPath::DynamicVertex);
        assert_eq!(
            startup
                .layout
                .attribute(VertexSemantic::Position)
                .expect("position")
                .name,
            "a_position"
        );
        assert!(startup.shader_contract.uniforms.contains(&"u_texture"));
    }

    let missing = GlCapabilities::from_parts(
        GlLimits::baseline_2d(),
        SubmissionCaps::baseline_2d().without_dynamic_vertex_buffers(),
        TextureCaps::baseline_2d(),
        ShaderSupport::dialect(ShaderDialect::GlslEs100),
    );
    let error = record_startup_contract(missing).expect_err("missing baseline should fail");
    assert!(matches!(
        error.downcast_ref::<GlPlanError>(),
        Some(GlPlanError::MissingCapability("dynamic vertex buffers"))
    ));
}
