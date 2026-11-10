use super::*;

const DIALECTS: [ShaderDialect; 3] = [
    ShaderDialect::GlslEs100,
    ShaderDialect::Glsl120Compat,
    ShaderDialect::Glsl150Core,
];

#[test]
fn shader_contract_names_match_baseline_layout() {
    let layout_names = crate::STANDARD_VERTEX_LAYOUT
        .attributes()
        .iter()
        .map(|attribute| attribute.name)
        .collect::<Vec<_>>();
    assert_eq!(layout_names, STANDARD_SHADER_CONTRACT.attributes);
    assert_eq!(
        STANDARD_SHADER_CONTRACT.uniforms,
        [
            "u_texture",
            "u_resolution",
            "u_source_scale",
            "u_palette",
            "u_layer_x",
            "u_layer_y",
            "u_layer_multiply",
            "u_layer_add",
            "u_layer_fx"
        ]
    );
    assert_eq!(
        STANDARD_SHADER_CONTRACT.attribute_location("a_color_fx"),
        Some(4)
    );
}

#[test]
fn the_layer_color_is_applied_in_the_vertex_shader() {
    for dialect in DIALECTS {
        for variant in ShaderVariant::ALL {
            let source = shader_source(dialect, variant);
            assert!(source.vertex.contains("a_color * u_layer_multiply"));
            assert!(!source.fragment.contains("u_layer_"), "{variant:?}");
            // Plain programs must not declare a uniform they have no use for:
            // hosts ask for its location only where it can exist.
            assert_eq!(
                source.vertex.contains("#define COLOR_EFFECTS"),
                variant.color_effects
            );
        }
    }
}

#[test]
fn variant_indices_are_dense_and_match_all() {
    for (index, variant) in ShaderVariant::ALL.iter().enumerate() {
        assert_eq!(variant.index(), index);
    }
    assert_eq!(ShaderVariant::default().index(), 0);
}

#[test]
fn every_source_declares_every_contract_name() {
    for dialect in DIALECTS {
        for variant in ShaderVariant::ALL {
            let source = shader_source(dialect, variant);
            for attribute in STANDARD_SHADER_CONTRACT.attributes {
                assert!(source.vertex.contains(attribute), "{dialect:?} {variant:?}");
            }
            assert!(source.vertex.contains("u_resolution"));
            assert!(source.fragment.contains("u_texture"));
            assert!(source.fragment.contains("u_source_scale"));
            assert_eq!(source.fragment.contains("#define PALETTE"), variant.palette);
        }
    }
}

#[test]
fn only_repeat_variants_compute_the_coordinate_in_the_fragment_shader() {
    for dialect in DIALECTS {
        for variant in ShaderVariant::ALL {
            let fragment = shader_source(dialect, variant).fragment;
            assert_eq!(
                fragment.contains("#define REPEAT"),
                variant.repeat,
                "{dialect:?} {variant:?}"
            );
            assert_eq!(
                fragment.contains("#define COLOR_EFFECTS"),
                variant.color_effects
            );
        }
    }
    // The direct path hands the varying straight to the sampler.
    assert!(FRAGMENT_BODY.contains("TEXTURE(u_texture, v_tex_coord)"));
    assert!(FRAGMENT_BODY.contains("UV_PRECISION vec2 uv = fract(v_tex_coord)"));
}

#[test]
fn es100_source_uses_precision_and_legacy_fragment_output() {
    let source = shader_source(ShaderDialect::GlslEs100, ShaderVariant::default());
    assert!(source.fragment.contains("precision mediump float"));
    assert!(source.fragment.contains("GL_FRAGMENT_PRECISION_HIGH"));
    assert!(source.fragment.contains("#define FRAG_COLOR gl_FragColor"));
    assert!(source.vertex.contains("#define ATTRIBUTE attribute"));
    assert!(!source.vertex.contains("#version"));
}

#[test]
fn desktop_sources_start_with_their_version_and_have_no_es_precision() {
    for (dialect, version) in [
        (ShaderDialect::Glsl120Compat, "#version 120"),
        (ShaderDialect::Glsl150Core, "#version 150"),
    ] {
        for variant in ShaderVariant::ALL {
            let source = shader_source(dialect, variant);
            assert!(source.vertex.starts_with(version));
            assert!(source.fragment.starts_with(version));
            assert!(!source.fragment.contains("precision"));
            assert!(!source.fragment.contains("highp"));
        }
    }
}

#[test]
fn glsl150_source_uses_core_profile_inputs_and_output() {
    let source = shader_source(ShaderDialect::Glsl150Core, ShaderVariant::new(true, true));
    assert!(source.vertex.contains("#define ATTRIBUTE in"));
    assert!(source.fragment.contains("out vec4 o_color"));
    assert!(source.fragment.contains("#define TEXTURE texture\n"));
    for removed in ["attribute", "varying", "texture2D", "gl_FragColor"] {
        assert!(!source.vertex.contains(removed), "vertex uses {removed}");
        assert!(
            !source.fragment.contains(removed),
            "fragment uses {removed}"
        );
    }
}

#[test]
fn premultiplied_variants_read_texels_without_multiplying_them_again() {
    let mut premultiplied = 0;
    for dialect in DIALECTS {
        for variant in ShaderVariant::ALL {
            assert!(!(variant.palette && variant.premultiplied), "{variant:?}");
            let fragment = shader_source(dialect, variant).fragment;
            assert_eq!(
                fragment.contains("#define PREMULTIPLIED"),
                variant.premultiplied,
                "{dialect:?} {variant:?}"
            );
            premultiplied += usize::from(variant.premultiplied);
        }
    }
    // Every straight, non-palette program has a premultiplied twin.
    assert_eq!(premultiplied, DIALECTS.len() * 4);
    // Straight colors are multiplied by the texel's alpha; premultiplied ones
    // keep it and take only the tint's, and clamp to their own alpha.
    assert!(FRAGMENT_BODY.contains("source.rgb * (source.a * u_source_scale.x)"));
    assert!(FRAGMENT_BODY.contains("source.rgb * (clamp(v_color.a, 0.0, 1.0) * u_source_scale.x)"));
    assert!(FRAGMENT_BODY.contains("clamp(sampled.rgb * v_color.rgb, 0.0, sampled.a)"));
    // Effects invert against alpha and add in proportion to it.
    assert!(FRAGMENT_BODY.contains("vec3(sampled.a) - rgb"));
    assert!(FRAGMENT_BODY.contains("v_color_add * sampled.a"));
}
