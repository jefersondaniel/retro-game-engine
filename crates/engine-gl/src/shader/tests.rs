use super::*;

#[test]
fn shader_contract_names_match_baseline_layout() {
    let layout_names = crate::STANDARD_VERTEX_LAYOUT
        .attributes()
        .iter()
        .map(|attribute| attribute.name)
        .collect::<Vec<_>>();
    assert_eq!(layout_names, STANDARD_SHADER_CONTRACT.attributes);
    assert!(STANDARD_SHADER_CONTRACT.uniforms.contains(&"u_resolution"));
    assert!(STANDARD_SHADER_CONTRACT.uniforms.contains(&"u_repeat"));
    assert!(STANDARD_SHADER_CONTRACT
        .uniforms
        .contains(&"u_source_scale"));
}

#[test]
fn es100_source_uses_precision_and_legacy_fragment_output() {
    let source = shader_source(ShaderDialect::GlslEs100);
    assert!(source.fragment.contains("precision mediump float"));
    assert!(source.fragment.contains("gl_FragColor"));
    assert!(source.fragment.contains("fract(v_tex_coord)"));
    assert!(source.vertex.contains("attribute vec2 a_position"));
}

#[test]
fn glsl120_source_uses_compatibility_semantics_without_es_precision() {
    let source = shader_source(ShaderDialect::Glsl120Compat);
    assert!(source.vertex.starts_with("#version 120"));
    assert!(source.fragment.starts_with("#version 120"));
    assert!(!source.fragment.contains("precision mediump float"));
    assert!(source.fragment.contains("gl_FragColor"));
    assert!(source.fragment.contains("texture2D"));
    assert!(source.vertex.contains("attribute vec2 a_position"));
}
