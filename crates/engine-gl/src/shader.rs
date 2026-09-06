//! Shared baseline shader contract for OpenGL-family hosts.
//!
//! `engine-gl` owns shader semantics and source strings, but hosts still own
//! compile/link calls and backend-native program handles. The baseline dialects
//! intentionally cover WebGL1/GLES2 and compatibility-profile GL; core-profile
//! GLSL is deferred until a future plan gates that runtime need.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShaderDialect {
    GlslEs100,
    Glsl120Compat,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShaderSource {
    pub dialect: ShaderDialect,
    pub vertex: &'static str,
    pub fragment: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShaderContract {
    pub attributes: &'static [&'static str],
    pub uniforms: &'static [&'static str],
    pub varyings: &'static [&'static str],
}

pub const STANDARD_SHADER_CONTRACT: ShaderContract = ShaderContract {
    attributes: &[
        "a_position",
        "a_tex_coord",
        "a_color",
        "a_color_add",
        "a_color_fx",
    ],
    uniforms: &["u_texture", "u_resolution", "u_repeat", "u_source_scale"],
    varyings: &["v_tex_coord", "v_color", "v_color_add", "v_color_fx"],
};

pub const GLSL_ES_100_SOURCE: ShaderSource = ShaderSource {
    dialect: ShaderDialect::GlslEs100,
    vertex: r#"
attribute vec2 a_position;
attribute vec2 a_tex_coord;
attribute vec4 a_color;
attribute vec3 a_color_add;
attribute vec2 a_color_fx;
uniform vec2 u_resolution;
varying vec2 v_tex_coord;
varying vec4 v_color;
varying vec3 v_color_add;
varying vec2 v_color_fx;

void main() {
    vec2 zero_to_one = a_position / u_resolution;
    vec2 clip = zero_to_one * 2.0 - 1.0;
    gl_Position = vec4(clip * vec2(1.0, -1.0), 0.0, 1.0);
    v_tex_coord = a_tex_coord;
    v_color = a_color;
    v_color_add = a_color_add;
    v_color_fx = a_color_fx;
}
"#,
    fragment: r#"
precision mediump float;

uniform sampler2D u_texture;
uniform bool u_repeat;
uniform vec2 u_source_scale;
varying vec2 v_tex_coord;
varying vec4 v_color;
varying vec3 v_color_add;
varying vec2 v_color_fx;

void main() {
    vec2 uv = u_repeat ? fract(v_tex_coord) : v_tex_coord;
    vec4 sampled = texture2D(u_texture, uv);
    float desaturate = clamp(v_color_fx.y, 0.0, 1.0);
    float luma = dot(sampled.rgb, vec3(0.299, 0.587, 0.114));
    vec3 rgb = mix(sampled.rgb, vec3(luma), desaturate);
    rgb = rgb * v_color.rgb + v_color_add;
    rgb = mix(rgb, vec3(1.0) - rgb, clamp(v_color_fx.x, 0.0, 1.0));
    vec4 source = clamp(vec4(rgb, sampled.a * v_color.a), 0.0, 1.0);
    gl_FragColor = vec4(source.rgb * u_source_scale.x, source.a * u_source_scale.y);
}
"#,
};

pub const GLSL_120_COMPAT_SOURCE: ShaderSource = ShaderSource {
    dialect: ShaderDialect::Glsl120Compat,
    vertex: r#"#version 120
attribute vec2 a_position;
attribute vec2 a_tex_coord;
attribute vec4 a_color;
attribute vec3 a_color_add;
attribute vec2 a_color_fx;
uniform vec2 u_resolution;
varying vec2 v_tex_coord;
varying vec4 v_color;
varying vec3 v_color_add;
varying vec2 v_color_fx;

void main() {
    vec2 zero_to_one = a_position / u_resolution;
    vec2 clip = zero_to_one * 2.0 - 1.0;
    gl_Position = vec4(clip * vec2(1.0, -1.0), 0.0, 1.0);
    v_tex_coord = a_tex_coord;
    v_color = a_color;
    v_color_add = a_color_add;
    v_color_fx = a_color_fx;
}
"#,
    fragment: r#"#version 120
uniform sampler2D u_texture;
uniform bool u_repeat;
uniform vec2 u_source_scale;
varying vec2 v_tex_coord;
varying vec4 v_color;
varying vec3 v_color_add;
varying vec2 v_color_fx;

void main() {
    vec2 uv = u_repeat ? fract(v_tex_coord) : v_tex_coord;
    vec4 sampled = texture2D(u_texture, uv);
    float desaturate = clamp(v_color_fx.y, 0.0, 1.0);
    float luma = dot(sampled.rgb, vec3(0.299, 0.587, 0.114));
    vec3 rgb = mix(sampled.rgb, vec3(luma), desaturate);
    rgb = rgb * v_color.rgb + v_color_add;
    rgb = mix(rgb, vec3(1.0) - rgb, clamp(v_color_fx.x, 0.0, 1.0));
    vec4 source = clamp(vec4(rgb, sampled.a * v_color.a), 0.0, 1.0);
    gl_FragColor = vec4(source.rgb * u_source_scale.x, source.a * u_source_scale.y);
}
"#,
};

pub const fn shader_source(dialect: ShaderDialect) -> ShaderSource {
    match dialect {
        ShaderDialect::GlslEs100 => GLSL_ES_100_SOURCE,
        ShaderDialect::Glsl120Compat => GLSL_120_COMPAT_SOURCE,
    }
}

#[cfg(test)]
mod tests;
