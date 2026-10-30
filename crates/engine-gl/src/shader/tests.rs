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
fn glsl150_source_uses_core_profile_inputs_and_output() {
    let source = shader_source(ShaderDialect::Glsl150Core);
    assert!(source.vertex.starts_with("#version 150"));
    assert!(source.fragment.starts_with("#version 150"));
    assert!(source.vertex.contains("in vec2 a_position"));
    assert!(source.fragment.contains("out vec4 o_color"));
    assert!(source.fragment.contains("texture(u_texture, uv)"));
    for removed in ["attribute ", "varying ", "texture2D", "gl_FragColor"] {
        assert!(!source.vertex.contains(removed), "vertex uses {removed}");
        assert!(
            !source.fragment.contains(removed),
            "fragment uses {removed}"
        );
    }
}

#[test]
fn every_dialect_keeps_the_same_color_math() {
    // The three sources are hand-written copies; the color pipeline lines must
    // not drift between them.
    let es = shader_source(ShaderDialect::GlslEs100).fragment;
    for dialect in [ShaderDialect::Glsl120Compat, ShaderDialect::Glsl150Core] {
        let other = shader_source(dialect).fragment;
        for line in es.lines().filter(|line| {
            line.contains("desaturate")
                || line.contains("luma")
                || line.contains("rgb =")
                || line.contains("source =")
                || line.contains("uv =")
        }) {
            assert!(
                other.contains(line.trim()),
                "{dialect:?} lacks `{}`",
                line.trim()
            );
        }
    }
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
