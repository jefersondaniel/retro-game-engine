use super::*;

const DIALECTS: [ShaderDialect; 3] = [
    ShaderDialect::GlslEs100,
    ShaderDialect::Glsl120Compat,
    ShaderDialect::Glsl150Core,
];

/// The lines of `source` a GLSL compiler compiles: `#ifdef`, `#ifndef`,
/// `#else` and `#endif` resolved against the source's own `#define`s, so a
/// test can say what a program holds rather than what its text mentions.
/// Macros the compiler defines itself (`GL_FRAGMENT_PRECISION_HIGH`) count as
/// undefined.
fn compiled_lines(source: &str) -> String {
    let mut defined = Vec::new();
    // Whether each open conditional's current branch is compiled.
    let mut branches: Vec<bool> = Vec::new();
    let mut compiled = String::new();
    for line in source.lines() {
        let trimmed = line.trim();
        let enclosing = branches.iter().all(|&active| active);
        let mut words = trimmed.split_whitespace();
        match words.next() {
            Some("#ifdef") => branches.push(defined.contains(&words.next().unwrap())),
            Some("#ifndef") => branches.push(!defined.contains(&words.next().unwrap())),
            Some("#else") => {
                let branch = branches.last_mut().expect("#else inside a conditional");
                *branch = !*branch;
            }
            Some("#endif") => {
                branches.pop().expect("#endif closes a conditional");
            }
            Some("#if" | "#elif") => panic!("unexpected conditional: {line}"),
            Some("#define") if enclosing => {
                defined.push(words.next().unwrap());
                compiled.push_str(line);
                compiled.push('\n');
            }
            _ if enclosing => {
                compiled.push_str(line);
                compiled.push('\n');
            }
            _ => {}
        }
    }
    assert!(branches.is_empty(), "unclosed conditional");
    compiled
}

fn without_comments(lines: Vec<&str>) -> Vec<&str> {
    lines
        .into_iter()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect()
}

/// The compiled lines of `main` from its start up to, not including, the
/// first line for which `ends` holds.
fn main_until(compiled: &str, ends: impl Fn(&str) -> bool) -> Vec<&str> {
    compiled
        .lines()
        .skip_while(|line| !line.starts_with("void main()"))
        .take_while(|line| !ends(line))
        .collect()
}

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
            "u_layer_fx",
            "u_repeat_rect",
            "u_repeat_axes",
            "u_repeat_seams"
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
            assert_eq!(
                compiled_lines(&source.vertex).contains("a_color * u_layer_multiply"),
                !variant.untinted,
                "{variant:?}"
            );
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
            assert_eq!(
                compiled_lines(&source.fragment).contains("u_source_scale"),
                variant.scales_source()
            );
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
    // The repeat path wraps within the part of the texture a repeat covers.
    assert!(FRAGMENT_BODY
        .contains("UV_PRECISION vec2 uv = u_repeat_rect.xy + repeated * u_repeat_rect.zw"));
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
    // Every straight, non-palette program has a premultiplied twin, seam
    // and untinted ones included. What they draw is checked on a GPU: the
    // host conformance fixture compares premultiplied images with straight
    // ones under tints and layer colors whose alpha is below, at and above
    // 1, with and without color effects (`scripts/tests/libretro_frontend.py`).
    assert_eq!(premultiplied, DIALECTS.len() * 12);
}

#[test]
fn only_seam_variants_hold_the_seam_code() {
    for dialect in DIALECTS {
        for variant in ShaderVariant::ALL {
            assert!(
                !variant.seams || (variant.repeat && !variant.palette),
                "{variant:?}"
            );
            let fragment = shader_source(dialect, variant).fragment;
            assert_eq!(
                fragment.contains("#define REPEAT_SEAMS"),
                variant.seams,
                "{dialect:?} {variant:?}"
            );
            // Its twin without seams: the code every other repeat runs.
            if variant.seams {
                let twin = shader_source(dialect, variant.with_seams(false)).fragment;
                assert_eq!(fragment.replace("#define REPEAT_SEAMS\n", ""), twin);
            }
        }
    }
    let seams = ShaderVariant::ALL
        .iter()
        .filter(|variant| variant.seams)
        .count();
    assert_eq!(
        seams, 8,
        "straight and premultiplied, with and without effects, untinted and weighted"
    );
}

#[test]
fn every_general_program_without_effects_has_an_untinted_and_a_weighted_twin() {
    let (general, untinted): (Vec<_>, Vec<_>) = ShaderVariant::ALL
        .into_iter()
        .partition(|variant| !variant.untinted);
    assert_eq!(general.len(), ShaderVariant::GENERAL_COUNT);
    assert!(ShaderVariant::ALL[..ShaderVariant::GENERAL_COUNT]
        .iter()
        .all(|variant| variant.compiles_at_startup()));
    assert!(ShaderVariant::ALL[ShaderVariant::GENERAL_COUNT..]
        .iter()
        .all(|variant| !variant.compiles_at_startup()));
    for variant in &untinted {
        assert!(!variant.color_effects, "{variant:?}");
        assert!(general.contains(&variant.general_twin()), "{variant:?}");
        assert!(!variant.solid || variant.palette, "{variant:?}");
    }
    let without_effects = general
        .iter()
        .filter(|variant| !variant.color_effects)
        .count();
    let (solid, multiplied): (Vec<_>, Vec<_>) =
        untinted.into_iter().partition(|variant| variant.solid);
    assert_eq!(multiplied.len(), 2 * without_effects);
    assert_eq!(solid.len(), 4, "with and without repeat and weights");
}

#[test]
fn untinted_programs_skip_the_tint_math_and_have_no_color_varying() {
    for dialect in DIALECTS {
        for variant in ShaderVariant::ALL.into_iter().filter(|v| v.untinted) {
            let source = shader_source(dialect, variant);
            let vertex = compiled_lines(&source.vertex);
            let fragment = compiled_lines(&source.fragment);
            assert!(!fragment.contains("v_color"), "{dialect:?} {variant:?}");
            for name in ["v_color", "u_layer_multiply"] {
                assert!(!vertex.contains(name), "{dialect:?} {variant:?} {name}");
            }
            // The vertex layout stays: the attribute is declared, unused.
            assert!(vertex.contains("ATTRIBUTE vec4 a_color;"));
            let output = match (variant.premultiplied, variant.solid, variant.weighted) {
                (true, _, false) => "FRAG_COLOR = vec4(rgb, sampled.a);",
                (true, _, true) => {
                    "FRAG_COLOR = vec4(rgb * u_source_scale.x, sampled.a * u_source_scale.y);"
                }
                (false, true, false) => "FRAG_COLOR = sampled;",
                (false, true, true) => "FRAG_COLOR = sampled * u_source_scale.xxxy;",
                (false, false, false) => "FRAG_COLOR = vec4(sampled.rgb * sampled.a, sampled.a);",
                // The order the tinted math multiplies in, so both round alike.
                (false, false, true) => {
                    "FRAG_COLOR = vec4(sampled.rgb * (sampled.a * u_source_scale.x), sampled.a * u_source_scale.y);"
                }
            };
            assert!(fragment.contains(output), "{dialect:?} {variant:?}");
            assert_eq!(fragment.matches("FRAG_COLOR =").count(), 1);
        }
    }
}

#[test]
fn untinted_programs_read_the_texture_as_their_general_twins_do() {
    for dialect in DIALECTS {
        for variant in ShaderVariant::ALL.into_iter().filter(|v| v.untinted) {
            let untinted = compiled_lines(&shader_source(dialect, variant).fragment);
            let general = compiled_lines(&shader_source(dialect, variant.general_twin()).fragment);
            // Everything up to the tint: the coordinate, every sample, and
            // the palette lookup.
            let reads = main_until(&untinted, |line| {
                line.contains("FRAG_COLOR =") || line.contains("vec3 rgb =")
            });
            let general_reads = main_until(&general, |line| line.contains("v_color"));
            assert_eq!(
                without_comments(reads),
                without_comments(general_reads),
                "{dialect:?} {variant:?}"
            );
        }
    }
}

#[test]
fn general_programs_keep_the_tint_math() {
    for dialect in DIALECTS {
        for variant in ShaderVariant::ALL.into_iter().filter(|v| !v.untinted) {
            let source = shader_source(dialect, variant);
            let fragment = compiled_lines(&source.fragment);
            assert!(fragment.contains("u_source_scale"), "{variant:?}");
            assert!(fragment.contains("v_color"), "{variant:?}");
            assert!(compiled_lines(&source.vertex).contains("v_color = a_color * u_layer_multiply"));
        }
    }
}
