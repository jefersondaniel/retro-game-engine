//! Pure semantic GL state commands and renderer-state lowering.
//!
//! Host renderers map these values to WebGL/GLES/desktop GL/libretro calls. The
//! module centralizes viewport, clear, blend, scissor, shader source-scale, and
//! shader program selection without exposing raw GL constants. Coordinates are canonical
//! lower-left physical pixels after one explicit origin conversion.

use engine_core::{BlendMode, Color, LayerColor, PhysicalScissorRect};

use crate::frame_target::{GlFrameTarget, PhysicalTargetSize, ScissorOrigin};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum StateCommand {
    BindFramebuffer(crate::FramebufferIntent),
    Scissor(ScissorCommand),
    ClearColor(GlClearColor),
    Clear(ClearCommand),
    Viewport(GlViewport),
    Blend(BlendCommand),
    SourceScale(SourceScale),
    /// The layer transform for the following draws (`u_layer_x`,
    /// `u_layer_y`); hosts reapply it when the program changes.
    LayerTransform(LayerTransform),
    /// The layer color for the following draws (`u_layer_multiply`,
    /// `u_layer_add`, `u_layer_fx`); hosts reapply it when the program changes.
    LayerColor(LayerColor),
    /// Use the program compiled for this variant. Uniform values are per
    /// program, so hosts reapply the current source scale, layer transform,
    /// layer color, repeat rectangle, and resolution.
    Program(crate::ShaderVariant),
    /// What the following repeat draws wrap (`u_repeat_rect`,
    /// `u_repeat_axes`); hosts reapply it when the program changes. Only
    /// repeat programs have it.
    Repeat(RepeatUniforms),
}

/// What a repeat program wraps: the part of the texture one repeat covers
/// (`u_repeat_rect`, `Batch::repeat_rect`), which axes repeat rather than
/// clamp to its edges (`u_repeat_axes`, `BatchKey::wrap`), and along which
/// the shader blends across a repeat's edge itself (`u_repeat_seams`,
/// `Batch::repeat_seams`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RepeatUniforms {
    pub rect: engine_core::UvRect,
    pub wrap: engine_core::MeshWrap,
    /// The texture's size in texels along an axis whose repeat edge the
    /// shader blends, 0 along the others.
    pub seams: [f32; 2],
}

impl RepeatUniforms {
    /// The whole texture, repeating both ways, blended by nothing.
    pub const WHOLE: Self = Self {
        rect: engine_core::UvRect::WHOLE,
        wrap: engine_core::MeshWrap::REPEAT,
        seams: [0.0; 2],
    };

    /// `u_repeat_axes`: 1 along an axis that repeats, 0 along one that clamps.
    pub fn axes(self) -> [f32; 2] {
        let axis = |wrap| match wrap {
            engine_core::TextureWrap::Repeat => 1.0,
            engine_core::TextureWrap::ClampToEdge => 0.0,
        };
        [axis(self.wrap.horizontal), axis(self.wrap.vertical)]
    }
}

/// The affine layer transform the vertex shader applies to positions, as the
/// rows of its matrix: `x' = dot(x, (px, py, 1))`, `y' = dot(y, (px, py, 1))`
/// (`u_layer_x`, `u_layer_y`). Batches of baked runs use the identity.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LayerTransform {
    pub x: [f32; 3],
    pub y: [f32; 3],
}

impl LayerTransform {
    pub const IDENTITY: Self = Self {
        x: [1.0, 0.0, 0.0],
        y: [0.0, 1.0, 0.0],
    };

    pub fn from_transform(transform: engine_core::Transform2D) -> Self {
        Self {
            x: [transform.m11, transform.m21, transform.tx],
            y: [transform.m12, transform.m22, transform.ty],
        }
    }
}

impl Default for LayerTransform {
    fn default() -> Self {
        Self::IDENTITY
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GlViewport {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl GlViewport {
    pub const fn new(x: i32, y: i32, width: u32, height: u32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub fn from_target_content(target: GlFrameTarget) -> Self {
        gl_rect_from_y_down(target.content_rect().y_down(), target)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GlScissorRect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl GlScissorRect {
    pub const fn new(x: i32, y: i32, width: u32, height: u32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub const fn is_empty(self) -> bool {
        self.width == 0 || self.height == 0
    }

    /// The pixels in both, empty when there are none.
    pub fn intersection(self, other: Self) -> Self {
        let span = |a: i32, a_length: u32, b: i32, b_length: u32| {
            let start = a.max(b);
            let end = (a + a_length as i32).min(b + b_length as i32);
            (start, (end - start).max(0) as u32)
        };
        let (x, width) = span(self.x, self.width, other.x, other.width);
        let (y, height) = span(self.y, self.height, other.y, other.height);
        Self::new(x, y, width, height)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GlClearColor {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl GlClearColor {
    pub const fn rgba(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }
}

impl From<Color> for GlClearColor {
    fn from(value: Color) -> Self {
        Self::rgba(value.r, value.g, value.b, value.a)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ClearCommand {
    pub full_physical_target: PhysicalTargetSize,
}

impl ClearCommand {
    pub fn full_target(target: GlFrameTarget) -> Self {
        let physical = target.physical_size();
        Self {
            full_physical_target: physical,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ScissorCommand {
    Disable,
    Enable(GlScissorRect),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SourceScale {
    pub rgb: f32,
    pub alpha: f32,
}

impl SourceScale {
    pub const ONE: Self = Self {
        rgb: 1.0,
        alpha: 1.0,
    };
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BlendEquation {
    Add,
    ReverseSubtract,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BlendFactor {
    Zero,
    One,
    SrcAlpha,
    OneMinusSrcAlpha,
    DstColor,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BlendCommand {
    pub enabled: bool,
    pub equation_rgb: BlendEquation,
    pub equation_alpha: BlendEquation,
    pub src_rgb: BlendFactor,
    pub dst_rgb: BlendFactor,
    pub src_alpha: BlendFactor,
    pub dst_alpha: BlendFactor,
    pub source_scale: SourceScale,
}

impl BlendCommand {
    pub const fn disabled() -> Self {
        Self {
            enabled: false,
            equation_rgb: BlendEquation::Add,
            equation_alpha: BlendEquation::Add,
            src_rgb: BlendFactor::One,
            dst_rgb: BlendFactor::Zero,
            src_alpha: BlendFactor::One,
            dst_alpha: BlendFactor::Zero,
            source_scale: SourceScale::ONE,
        }
    }
}

/// Lower a blend mode to fixed-function state (ADR 0032).
///
/// The shader writes premultiplied color, `(rgb * a * scale.rgb, a *
/// scale.alpha)`, so every mode leaves the destination unchanged under a
/// transparent texel (`a == 0`), and a masked sprite never touches its
/// bounding rectangle. Every blended mode keeps destination alpha as
/// `a' + D.a * (1 - a')`.
pub fn lower_blend(mode: BlendMode) -> BlendCommand {
    use BlendEquation::{Add, ReverseSubtract};
    use BlendFactor::{DstColor, One, OneMinusSrcAlpha};

    let blended = |equation_rgb, src_rgb, dst_rgb, source_scale| BlendCommand {
        enabled: true,
        equation_rgb,
        equation_alpha: Add,
        src_rgb,
        dst_rgb,
        src_alpha: One,
        dst_alpha: OneMinusSrcAlpha,
        source_scale,
    };
    match mode {
        BlendMode::None => BlendCommand::disabled(),
        // S·a + D·(1 - a)
        BlendMode::Alpha => blended(Add, One, OneMinusSrcAlpha, SourceScale::ONE),
        // D + S·a
        BlendMode::Add => blended(Add, One, One, SourceScale::ONE),
        // D - S·a
        BlendMode::Subtract => blended(ReverseSubtract, One, One, SourceScale::ONE),
        // D·(S·a + 1 - a): D·S where opaque, D where transparent.
        BlendMode::Multiply => blended(Add, DstColor, OneMinusSrcAlpha, SourceScale::ONE),
        // S·a·src + D·(1 - a·(1 - dst)): S·src + D·dst where opaque, D where
        // transparent. The alpha the blend reads is a·(1 - dst).
        BlendMode::AlphaSrcDst { src, dst } => blended(
            Add,
            One,
            OneMinusSrcAlpha,
            SourceScale {
                rgb: src.get(),
                alpha: 1.0 - dst.get(),
            },
        ),
    }
}

pub fn gl_rect_from_y_down(rect: PhysicalScissorRect, target: GlFrameTarget) -> GlViewport {
    let y = match target.scissor_origin() {
        ScissorOrigin::UpperLeft => target
            .physical_size()
            .height()
            .saturating_sub(rect.y.max(0) as u32)
            .saturating_sub(rect.height) as i32,
    };
    GlViewport::new(rect.x, y, rect.width, rect.height)
}

pub fn gl_scissor_from_y_down(rect: PhysicalScissorRect, target: GlFrameTarget) -> GlScissorRect {
    let viewport = gl_rect_from_y_down(rect, target);
    GlScissorRect::new(viewport.x, viewport.y, viewport.width, viewport.height)
}
