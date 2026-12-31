//! Shared shader contract and per-variant sources for OpenGL-family hosts.
//!
//! `engine-gl` owns shader semantics and source text; hosts own compile/link
//! calls and program handles. One template serves every dialect: WebGL1/GLES2
//! (GLSL ES 1.00), compatibility-profile GL (GLSL 1.20), and core-profile GL
//! 3.2+ (GLSL 1.50, which macOS needs). A per-dialect prelude maps keywords
//! (`ATTRIBUTE`, `VARYING`, `TEXTURE`, `FRAG_COLOR`) so the body cannot drift
//! between dialects.
//!
//! Draws pick a `ShaderVariant`. Hosts compile every variant at startup but
//! the untinted ones, which they compile when a batch first asks for one
//! (`ShaderVariant::compiles_at_startup`):
//!
//! - Without `repeat`, the fragment shader samples the interpolated varying
//!   directly. A coordinate computed in the fragment shader runs at `mediump`
//!   on GLES, which is fp16 on Mali and Adreno and cannot address every texel
//!   of a texture wider than about 2048 pixels; it sampled the wrong texels on
//!   every phone measured (backlog: Sprite Shader Samples the Wrong Texels).
//!   With `repeat`, the shader needs `fract`, and runs it at `highp` where the
//!   GPU has it. It wraps within `u_repeat_rect`, the part of the texture one
//!   repeat covers, along the axes `u_repeat_axes` says repeat, and clamps to
//!   it along the others (`MeshWrap`). The part is the whole texture, or a
//!   linearly filtered image inside a copy bordered with its opposite edges
//!   along the axes that repeat and its own edges along the others, so its
//!   samples blend across a repeat and not across a clamped edge (ADR 0062).
//!   Hardware repeat would need sizes that are powers of two on GLES 2 and
//!   WebGL 1, and could not repeat a region of a texture. An image too large
//!   for the border along a repeating axis has none; there `u_repeat_seams`
//!   holds its size in texels, and within half a texel of a repeat's edge the
//!   shader blends the last texel with the first from two (or, at a corner,
//!   four) samples at texel centres; elsewhere it samples once. Only the
//!   `seams` variants hold that code: on GPUs without real branching (Mali
//!   Utgard) even an untaken branch costs every pixel.
//! - Without `color_effects`, the shader only modulates by the vertex color.
//!   The ColorTransform math (desaturate, invert, then multiply and add, ADR
//!   0032) was the largest per-pixel cost on every GPU measured, and most
//!   draws don't use it.
//! - The layer color (`LayerColor`, ADR 0051) is folded into the varyings in
//!   the vertex shader, because the math is linear: `(x * mul + add) * layer_mul
//!   + layer_add` is `x * (mul * layer_mul) + (add * layer_mul + layer_add)`. So
//!   a layer color adds no per-pixel work. A layer that adds color needs the
//!   varying the plain programs lack, so it draws with `color_effects`.
//! - With `palette`, `u_texture` is an 8-bit index texture (`.r` is index /
//!   255) and the color comes from row `v_palette` of the palette page on unit
//!   1 (ADR 0030). `index * 255/256 + 0.5/256` lands on texel centers, which
//!   fp16 (`mediump`) resolves exactly for 256 entries.
//! - With `premultiplied`, `u_texture` holds colors already multiplied by
//!   their alpha (`AlphaMode::Premultiplied`, ADR 0062), so the shader doesn't
//!   multiply them again; its color effects invert against alpha and add in
//!   proportion to it, which gives the straight result times alpha. The
//!   tint's alpha then scales color and alpha as the straight variants'
//!   combined alpha does (ADR 0032): up to an opacity of 1, past which the
//!   color stops growing. Palette pages hold straight colors, so no variant
//!   is both.
//! - With `untinted`, the batch's tint is the identity: every vertex color is
//!   exactly white and every vertex flat, no color effects, and an identity
//!   layer color (`Batch::program`). The program has no color
//!   varying, and the fragment stage writes the sampled color premultiplied
//!   and nothing else: what the tinted math gives there, since multiplying
//!   by 1.0 and clamping a sampled color to 0..1 are exact (ADR 0086). On
//!   Utgard-class GPUs that math is a third of a frame's GPU time, however
//!   the tint is supplied, so it is saved only where it can be skipped.
//! - With `weighted`, an untinted program also multiplies by the blend's
//!   source scale. With `solid`, it leaves out multiplying by alpha, for
//!   palettes whose colors are all opaque or all zero (ADR 0109).
//!
//! Attribute locations are fixed by the contract order (`a_position` is 0, and
//! so on), so every program shares one vertex attribute setup.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShaderDialect {
    GlslEs100,
    Glsl120Compat,
    Glsl150Core,
}

/// Which compiled program a batch draws with.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct ShaderVariant {
    /// Texture coordinates wrap (`TextureWrap::Repeat`) in the shader.
    pub repeat: bool,
    /// The draw uses ColorTransform add, invert, or desaturate.
    pub color_effects: bool,
    /// The texture holds palette indices, looked up in a palette page.
    pub palette: bool,
    /// The texture's colors are already multiplied by their alpha. Never
    /// set with `palette`.
    pub premultiplied: bool,
    /// A repeat whose texture has no border along a repeating axis: the
    /// shader blends across the repeat's edge itself (`u_repeat_seams`).
    /// Only with `repeat` and a linearly filtered image, so never with
    /// `palette`. A program of its own, so every other repeat runs exactly
    /// the code it ran without seams.
    pub seams: bool,
    /// The tint is the identity, so the program skips the tint math and has
    /// no color varying. Never set with `color_effects`.
    pub untinted: bool,
    /// An untinted program that also scales by the batch's blend weights
    /// (`SourceScale`), for `AlphaSrcDst` blends (ADR 0109).
    pub weighted: bool,
    /// An untinted palette program for palettes of only opaque and fully
    /// transparent colors, which skips multiplying them by their alpha
    /// (`SolidPaletteRows`, ADR 0109).
    pub solid: bool,
}

impl ShaderVariant {
    pub const COUNT: usize = 36;

    /// Every variant, in `index` order: the general ones, then the
    /// untinted twins of those without color effects.
    pub const ALL: [Self; Self::COUNT] = [
        Self::new(false, false),
        Self::new(true, false),
        Self::new(false, true),
        Self::new(true, true),
        Self::new(false, false).with_palette(true),
        Self::new(true, false).with_palette(true),
        Self::new(false, true).with_palette(true),
        Self::new(true, true).with_palette(true),
        Self::new(false, false).with_premultiplied(true),
        Self::new(true, false).with_premultiplied(true),
        Self::new(false, true).with_premultiplied(true),
        Self::new(true, true).with_premultiplied(true),
        Self::new(true, false).with_seams(true),
        Self::new(true, true).with_seams(true),
        Self::new(true, false)
            .with_premultiplied(true)
            .with_seams(true),
        Self::new(true, true)
            .with_premultiplied(true)
            .with_seams(true),
        Self::new(false, false).with_untinted(true),
        Self::new(true, false).with_untinted(true),
        Self::new(false, false)
            .with_palette(true)
            .with_untinted(true),
        Self::new(true, false)
            .with_palette(true)
            .with_untinted(true),
        Self::new(false, false)
            .with_premultiplied(true)
            .with_untinted(true),
        Self::new(true, false)
            .with_premultiplied(true)
            .with_untinted(true),
        Self::new(true, false).with_seams(true).with_untinted(true),
        Self::new(true, false)
            .with_premultiplied(true)
            .with_seams(true)
            .with_untinted(true),
        Self::new(false, false)
            .with_untinted(true)
            .with_weighted(true),
        Self::new(true, false)
            .with_untinted(true)
            .with_weighted(true),
        Self::new(false, false)
            .with_palette(true)
            .with_untinted(true)
            .with_weighted(true),
        Self::new(true, false)
            .with_palette(true)
            .with_untinted(true)
            .with_weighted(true),
        Self::new(false, false)
            .with_premultiplied(true)
            .with_untinted(true)
            .with_weighted(true),
        Self::new(true, false)
            .with_premultiplied(true)
            .with_untinted(true)
            .with_weighted(true),
        Self::new(true, false)
            .with_seams(true)
            .with_untinted(true)
            .with_weighted(true),
        Self::new(true, false)
            .with_premultiplied(true)
            .with_seams(true)
            .with_untinted(true)
            .with_weighted(true),
        Self::SOLID,
        Self::SOLID.with_repeat(true),
        Self::SOLID.with_weighted(true),
        Self::SOLID.with_repeat(true).with_weighted(true),
    ];

    /// Variants that aren't untinted: the programs hosts compile at startup.
    pub const GENERAL_COUNT: usize = 16;

    /// General programs per kind of texel: straight, palette, premultiplied.
    const PER_TEXEL_KIND: usize = 4;

    /// Untinted programs per kind of texel: without and with repeat.
    const UNTINTED_PER_TEXEL_KIND: usize = 2;

    /// Untinted programs without weights that multiply by alpha.
    const UNTINTED_COUNT: usize = 8;

    const SOLID: Self = Self::new(false, false)
        .with_palette(true)
        .with_untinted(true)
        .with_solid(true);

    pub const fn new(repeat: bool, color_effects: bool) -> Self {
        Self {
            repeat,
            color_effects,
            palette: false,
            premultiplied: false,
            seams: false,
            untinted: false,
            weighted: false,
            solid: false,
        }
    }

    pub const fn with_palette(mut self, palette: bool) -> Self {
        self.palette = palette;
        self
    }

    pub const fn with_premultiplied(mut self, premultiplied: bool) -> Self {
        self.premultiplied = premultiplied;
        self
    }

    pub const fn with_seams(mut self, seams: bool) -> Self {
        self.seams = seams;
        self
    }

    pub const fn with_untinted(mut self, untinted: bool) -> Self {
        self.untinted = untinted;
        self
    }

    const fn with_repeat(mut self, repeat: bool) -> Self {
        self.repeat = repeat;
        self
    }

    pub const fn with_weighted(mut self, weighted: bool) -> Self {
        self.weighted = weighted;
        self
    }

    pub const fn with_solid(mut self, solid: bool) -> Self {
        self.solid = solid;
        self
    }

    /// The general program that draws what this one does, for a driver that
    /// refuses an untinted one.
    pub const fn general_twin(self) -> Self {
        self.with_untinted(false)
            .with_weighted(false)
            .with_solid(false)
    }

    /// Whether the program has `u_source_scale`.
    pub const fn scales_source(self) -> bool {
        !self.untinted || self.weighted
    }

    /// Whether hosts compile this program at startup. An untinted one
    /// compiles when a batch first asks for it, so the programs that can
    /// draw anything are ready before the first frame and startup compiles
    /// no more than it did before untinted programs existed. If the driver
    /// refuses one, its general twin (`general_twin`) draws instead,
    /// with the same pixels.
    pub const fn compiles_at_startup(self) -> bool {
        !self.untinted
    }

    /// Dense index into `ALL`, for host program tables.
    pub const fn index(self) -> usize {
        // After the sixteen general ones: straight, palette, then
        // premultiplied, each without and with repeat, then the seam ones,
        // straight then premultiplied.
        if self.untinted {
            let within = if self.seams {
                3 * Self::UNTINTED_PER_TEXEL_KIND + (self.premultiplied as usize)
            } else {
                (self.repeat as usize) + self.texel_kind() * Self::UNTINTED_PER_TEXEL_KIND
            };
            if self.solid {
                return Self::GENERAL_COUNT
                    + 2 * Self::UNTINTED_COUNT
                    + (self.repeat as usize)
                    + ((self.weighted as usize) << 1);
            }
            return Self::GENERAL_COUNT + (self.weighted as usize) * Self::UNTINTED_COUNT + within;
        }
        // After the twelve without seams: straight then premultiplied, each
        // without and with color effects.
        if self.seams {
            return 3 * Self::PER_TEXEL_KIND
                + (self.color_effects as usize)
                + ((self.premultiplied as usize) << 1);
        }
        (self.repeat as usize)
            + ((self.color_effects as usize) << 1)
            + self.texel_kind() * Self::PER_TEXEL_KIND
    }

    /// 0 for straight colors, 1 for palette indices, 2 for premultiplied
    /// colors.
    const fn texel_kind(self) -> usize {
        if self.palette {
            1
        } else if self.premultiplied {
            2
        } else {
            0
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShaderSource {
    pub dialect: ShaderDialect,
    pub variant: ShaderVariant,
    pub vertex: String,
    pub fragment: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShaderContract {
    /// Attribute names; each one's position is its bound location.
    pub attributes: &'static [&'static str],
    pub uniforms: &'static [&'static str],
}

impl ShaderContract {
    /// The fixed location hosts bind `name` to before linking.
    pub fn attribute_location(&self, name: &str) -> Option<u32> {
        self.attributes
            .iter()
            .position(|attribute| *attribute == name)
            .map(|location| location as u32)
    }
}

pub const STANDARD_SHADER_CONTRACT: ShaderContract = ShaderContract {
    attributes: &[
        "a_position",
        "a_tex_coord",
        "a_color",
        "a_color_add",
        "a_color_fx",
        "a_palette",
    ],
    // `u_palette` exists only in palette variants, `u_layer_add` and
    // `u_layer_fx` only in color effects variants, `u_repeat_rect` and
    // `u_repeat_axes` only in repeat variants, `u_repeat_seams` only in seam
    // variants, `u_layer_multiply` in every variant but the untinted ones,
    // and `u_source_scale` in those and the weighted ones.
    uniforms: &[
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
        "u_repeat_seams",
    ],
};

const ES100_VERTEX_PRELUDE: &str = "#define ATTRIBUTE attribute
#define VARYING varying
#define UV_PRECISION highp
";

// Fragment shaders on GLES may lack highp (Utgard Mali is fp16 only).
const ES100_FRAGMENT_PRELUDE: &str = "#ifdef GL_FRAGMENT_PRECISION_HIGH
#define UV_PRECISION highp
#else
#define UV_PRECISION mediump
#endif
precision mediump float;
#define VARYING varying
#define TEXTURE texture2D
#define FRAG_COLOR gl_FragColor
";

const GLSL120_VERTEX_PRELUDE: &str = "#version 120
#define ATTRIBUTE attribute
#define VARYING varying
#define UV_PRECISION
";

const GLSL120_FRAGMENT_PRELUDE: &str = "#version 120
#define VARYING varying
#define UV_PRECISION
#define TEXTURE texture2D
#define FRAG_COLOR gl_FragColor
";

// Core profile removes `attribute`/`varying`, `texture2D`, and `gl_FragColor`.
// A single fragment output is bound to color attachment 0 without a layout
// qualifier, which GLSL 1.50 lacks.
const GLSL150_VERTEX_PRELUDE: &str = "#version 150
#define ATTRIBUTE in
#define VARYING out
#define UV_PRECISION
";

const GLSL150_FRAGMENT_PRELUDE: &str = "#version 150
#define VARYING in
#define UV_PRECISION
#define TEXTURE texture
#define FRAG_COLOR o_color
out vec4 o_color;
";

const VERTEX_BODY: &str = "
// x and y in layer pixels, then the homogeneous weight `w` (ADR 0058): the
// GPU interpolates what reaches the fragment stage by clip-space w, so a mesh
// drawn in perspective samples its texture undistorted. Quads and flat meshes
// send 1.
ATTRIBUTE vec3 a_position;
ATTRIBUTE vec2 a_tex_coord;
ATTRIBUTE vec4 a_color;
ATTRIBUTE vec3 a_color_add;
ATTRIBUTE vec4 a_color_fx;
ATTRIBUTE float a_palette;
uniform vec2 u_resolution;
// The layer transform (`LayerTransform`), so moving a layer changes these
// two uniforms instead of every vertex.
uniform vec3 u_layer_x;
uniform vec3 u_layer_y;
VARYING UV_PRECISION vec2 v_tex_coord;
#ifndef UNTINTED
// The layer color (`LayerColor`), so recoloring a layer changes these instead
// of every vertex.
uniform vec4 u_layer_multiply;
VARYING vec4 v_color;
#endif
#ifdef COLOR_EFFECTS
uniform vec3 u_layer_add;
// The layer's inversion, grey and grey weights (red, green), folded into the
// item's own as `LayerColor::fold_effects` does.
uniform vec4 u_layer_fx;
VARYING vec3 v_color_add;
VARYING vec4 v_color_fx;
#endif
#ifdef PALETTE
VARYING float v_palette;
#endif

void main() {
    vec3 local = vec3(a_position.xy, 1.0);
    vec2 position = vec2(dot(u_layer_x, local), dot(u_layer_y, local));
    vec2 zero_to_one = position / u_resolution;
    vec2 clip = zero_to_one * 2.0 - 1.0;
    // Scaling x and y by w keeps the drawn position after the GPU's divide.
    float w = a_position.z;
    gl_Position = vec4(clip * vec2(1.0, -1.0) * w, 0.0, w);
    v_tex_coord = a_tex_coord;
#ifndef UNTINTED
    v_color = a_color * u_layer_multiply;
#endif
#ifdef COLOR_EFFECTS
    v_color_add = a_color_add * u_layer_multiply.rgb + u_layer_add;
    v_color_fx = vec4(
        max(a_color_fx.x, u_layer_fx.x),
        1.0 - (1.0 - a_color_fx.y) * (1.0 - u_layer_fx.y),
        mix(a_color_fx.zw, u_layer_fx.zw, step(0.000001, u_layer_fx.y)));
#endif
#ifdef PALETTE
    v_palette = a_palette;
#endif
}
";

// Without COLOR_EFFECTS the result equals the full math with an identity
// transform: mix(x, y, 0.0) and + 0.0 are exact. With UNTINTED it equals the
// math without COLOR_EFFECTS for a tint of exactly one (ADR 0086), and for a
// source scale of one too unless SOURCE_SCALE is defined (ADR 0109). The
// output is premultiplied (ADR 0032): `lower_blend` relies on it so
// transparent texels never change the destination, whatever the blend mode.
const FRAGMENT_BODY: &str = "
uniform sampler2D u_texture;
VARYING UV_PRECISION vec2 v_tex_coord;
#ifdef SOURCE_SCALE
uniform vec2 u_source_scale;
#endif
#ifndef UNTINTED
VARYING vec4 v_color;
#endif
#ifdef COLOR_EFFECTS
VARYING vec3 v_color_add;
VARYING vec4 v_color_fx;
#endif
#ifdef PALETTE
uniform sampler2D u_palette;
VARYING float v_palette;
#endif
#ifdef REPEAT
// The part of the texture one repeat covers: origin, then size.
uniform UV_PRECISION vec4 u_repeat_rect;
// 1 along an axis that repeats, 0 along one clamped to the part's edges.
uniform vec2 u_repeat_axes;
#endif
#ifdef REPEAT_SEAMS
// The texture's size in texels along an axis whose repeat edge the shader
// blends because the texture has no border there; 0 along the others.
uniform UV_PRECISION vec2 u_repeat_seams;

// The two coordinates to sample along one axis, and the weight of the second:
// within half a texel of a repeat's edge, the centres of the last texel and
// the first; elsewhere, the coordinate itself, twice.
UV_PRECISION vec3 repeat_seam(UV_PRECISION float coordinate, UV_PRECISION float texels) {
    UV_PRECISION float texel = coordinate * texels;
    if (texels > 0.0 && (texel < 0.5 || texel > texels - 0.5)) {
        UV_PRECISION float weight = texel < 0.5 ? texel + 0.5 : texel - (texels - 0.5);
        return vec3((texels - 0.5) / texels, 0.5 / texels, weight);
    }
    return vec3(coordinate, coordinate, 0.0);
}
#endif

void main() {
#ifdef REPEAT
    // Chosen, not mixed: a repeating axis gets exactly `fract`.
    UV_PRECISION vec2 repeated = vec2(
        u_repeat_axes.x > 0.5 ? fract(v_tex_coord.x) : clamp(v_tex_coord.x, 0.0, 1.0),
        u_repeat_axes.y > 0.5 ? fract(v_tex_coord.y) : clamp(v_tex_coord.y, 0.0, 1.0));
    UV_PRECISION vec2 uv = u_repeat_rect.xy + repeated * u_repeat_rect.zw;
#ifdef REPEAT_SEAMS
    // One sample away from a join, two beside one, four at a corner. Scene
    // textures have no mipmaps and minify as they magnify, so a sample in a
    // branch reads what it would outside one.
    UV_PRECISION vec3 across = repeat_seam(uv.x, u_repeat_seams.x);
    UV_PRECISION vec3 down = repeat_seam(uv.y, u_repeat_seams.y);
    vec4 sampled = TEXTURE(u_texture, vec2(across.x, down.x));
    if (across.z > 0.0) {
        sampled = mix(sampled, TEXTURE(u_texture, vec2(across.y, down.x)), across.z);
    }
    if (down.z > 0.0) {
        vec4 below = TEXTURE(u_texture, vec2(across.x, down.y));
        if (across.z > 0.0) {
            below = mix(below, TEXTURE(u_texture, vec2(across.y, down.y)), across.z);
        }
        sampled = mix(sampled, below, down.z);
    }
#else
    vec4 sampled = TEXTURE(u_texture, uv);
#endif
#else
    vec4 sampled = TEXTURE(u_texture, v_tex_coord);
#endif
#ifdef PALETTE
    sampled = TEXTURE(u_palette, vec2(sampled.r * (255.0 / 256.0) + (0.5 / 256.0), v_palette));
#endif
#ifdef UNTINTED
    // The tinted math below with a tint of one, and without SOURCE_SCALE a
    // source scale of one: a sampled color is within 0..1 already, and
    // multiplying by one is exact.
#ifdef SOLID
    // Each color is opaque or all zero, so it is its own product with alpha.
#ifdef SOURCE_SCALE
    FRAG_COLOR = sampled * u_source_scale.xxxy;
#else
    FRAG_COLOR = sampled;
#endif
#else
#ifdef PREMULTIPLIED
    // A premultiplied color stays clamped to its alpha, as there.
    vec3 rgb = clamp(sampled.rgb, 0.0, sampled.a);
#ifdef SOURCE_SCALE
    FRAG_COLOR = vec4(rgb * u_source_scale.x, sampled.a * u_source_scale.y);
#else
    FRAG_COLOR = vec4(rgb, sampled.a);
#endif
#else
#ifdef SOURCE_SCALE
    FRAG_COLOR = vec4(sampled.rgb * (sampled.a * u_source_scale.x), sampled.a * u_source_scale.y);
#else
    FRAG_COLOR = vec4(sampled.rgb * sampled.a, sampled.a);
#endif
#endif
#endif
#else
#ifdef COLOR_EFFECTS
    float desaturate = clamp(v_color_fx.y, 0.0, 1.0);
    vec3 weights = vec3(v_color_fx.z, v_color_fx.w, 1.0 - v_color_fx.z - v_color_fx.w);
    vec3 rgb = mix(sampled.rgb, vec3(dot(sampled.rgb, weights)), desaturate);
#ifdef PREMULTIPLIED
    // A premultiplied color inverts against its alpha and adds in proportion
    // to it: the straight result, times alpha, clamped to alpha as the
    // straight result is to 1.
    rgb = mix(rgb, vec3(sampled.a) - rgb, clamp(v_color_fx.x, 0.0, 1.0));
    rgb = clamp(rgb * v_color.rgb + v_color_add * sampled.a, 0.0, sampled.a);
#else
    rgb = mix(rgb, vec3(1.0) - rgb, clamp(v_color_fx.x, 0.0, 1.0));
    rgb = rgb * v_color.rgb + v_color_add;
    vec4 source = clamp(vec4(rgb, sampled.a * v_color.a), 0.0, 1.0);
#endif
#else
#ifdef PREMULTIPLIED
    // Clamped to alpha, as a straight color clamped to 1 and then multiplied.
    vec3 rgb = clamp(sampled.rgb * v_color.rgb, 0.0, sampled.a);
#else
    vec4 source = clamp(sampled * v_color, 0.0, 1.0);
#endif
#endif
#ifdef PREMULTIPLIED
    // The color already carries the texel's alpha. The straight variants'
    // color is multiplied by the combined alpha, clamped to 1; here that is
    // the tint's alpha, until the combined alpha passes 1, and then whatever
    // brings the color to the texel's color at full opacity.
    float tint_alpha = max(v_color.a, 0.0);
    float alpha = sampled.a * tint_alpha;
    FRAG_COLOR = vec4(rgb * (tint_alpha / max(alpha, 1.0) * u_source_scale.x),
                      min(alpha, 1.0) * u_source_scale.y);
#else
    FRAG_COLOR = vec4(source.rgb * (source.a * u_source_scale.x), source.a * u_source_scale.y);
#endif
#endif
}
";

/// The value of `u_layer_fx` for `color`: its inversion, grey, and the red
/// and green weights of its grey.
pub fn layer_effects_uniform(color: engine_core::LayerColor) -> [f32; 4] {
    let weights = color.grayscale_weights();
    [
        if color.is_inverted() { 1.0 } else { 0.0 },
        color.desaturate_amount(),
        weights.red(),
        weights.green(),
    ]
}

/// The vertex and fragment preludes of `dialect`: its keywords, and
/// `UV_PRECISION`, the precision texture coordinates are interpolated at.
/// The present program (`present.rs`) shares them, so the two cannot drift.
pub(crate) fn dialect_preludes(dialect: ShaderDialect) -> (&'static str, &'static str) {
    match dialect {
        ShaderDialect::GlslEs100 => (ES100_VERTEX_PRELUDE, ES100_FRAGMENT_PRELUDE),
        ShaderDialect::Glsl120Compat => (GLSL120_VERTEX_PRELUDE, GLSL120_FRAGMENT_PRELUDE),
        ShaderDialect::Glsl150Core => (GLSL150_VERTEX_PRELUDE, GLSL150_FRAGMENT_PRELUDE),
    }
}

/// Vertex and fragment source for one dialect and variant.
pub fn shader_source(dialect: ShaderDialect, variant: ShaderVariant) -> ShaderSource {
    let (vertex_prelude, fragment_prelude) = dialect_preludes(dialect);
    let mut defines = String::new();
    if variant.repeat {
        defines.push_str("#define REPEAT\n");
    }
    if variant.color_effects {
        defines.push_str("#define COLOR_EFFECTS\n");
    }
    if variant.palette {
        defines.push_str("#define PALETTE\n");
    }
    if variant.premultiplied {
        defines.push_str("#define PREMULTIPLIED\n");
    }
    if variant.seams {
        defines.push_str("#define REPEAT_SEAMS\n");
    }
    if variant.untinted {
        defines.push_str("#define UNTINTED\n");
    }
    if variant.scales_source() {
        defines.push_str("#define SOURCE_SCALE\n");
    }
    if variant.solid {
        defines.push_str("#define SOLID\n");
    }
    ShaderSource {
        dialect,
        variant,
        vertex: format!("{vertex_prelude}{defines}{VERTEX_BODY}"),
        fragment: format!("{fragment_prelude}{defines}{FRAGMENT_BODY}"),
    }
}

#[cfg(test)]
mod tests;
