//! Pure semantic GL state commands and renderer-state lowering.
//!
//! Host renderers map these values to WebGL/GLES/desktop GL/libretro calls. The
//! module centralizes viewport, clear, blend, scissor, shader source-scale, and
//! repeat semantics without exposing raw GL constants. Coordinates are canonical
//! lower-left physical pixels after one explicit origin conversion.

use engine_core::{BlendMode, Color, PhysicalScissorRect, TextureWrap};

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
    Repeat(RepeatCommand),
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RepeatCommand {
    pub shader_repeat: bool,
}

impl RepeatCommand {
    pub const fn from_wrap(wrap: TextureWrap) -> Self {
        Self {
            shader_repeat: matches!(wrap, TextureWrap::Repeat),
        }
    }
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
    ConstantAlpha,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BlendConstant {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl BlendConstant {
    pub const ZERO: Self = Self {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: 0.0,
    };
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
    pub constant: BlendConstant,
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
            constant: BlendConstant::ZERO,
            source_scale: SourceScale::ONE,
        }
    }
}

pub fn lower_blend(mode: BlendMode) -> BlendCommand {
    use BlendEquation::{Add, ReverseSubtract};
    use BlendFactor::{DstColor, One, OneMinusSrcAlpha, SrcAlpha, Zero};

    match mode {
        BlendMode::None => BlendCommand::disabled(),
        BlendMode::Alpha => BlendCommand {
            enabled: true,
            equation_rgb: Add,
            equation_alpha: Add,
            src_rgb: SrcAlpha,
            dst_rgb: OneMinusSrcAlpha,
            src_alpha: One,
            dst_alpha: OneMinusSrcAlpha,
            constant: BlendConstant::ZERO,
            source_scale: SourceScale::ONE,
        },
        BlendMode::Add | BlendMode::AddAlpha => BlendCommand {
            enabled: true,
            equation_rgb: Add,
            equation_alpha: Add,
            src_rgb: SrcAlpha,
            dst_rgb: One,
            src_alpha: One,
            dst_alpha: OneMinusSrcAlpha,
            constant: BlendConstant::ZERO,
            source_scale: SourceScale::ONE,
        },
        BlendMode::Subtract => BlendCommand {
            enabled: true,
            equation_rgb: ReverseSubtract,
            equation_alpha: Add,
            src_rgb: SrcAlpha,
            dst_rgb: One,
            src_alpha: One,
            dst_alpha: OneMinusSrcAlpha,
            constant: BlendConstant::ZERO,
            source_scale: SourceScale::ONE,
        },
        BlendMode::Add1 => BlendCommand {
            enabled: true,
            equation_rgb: Add,
            equation_alpha: Add,
            src_rgb: One,
            dst_rgb: One,
            src_alpha: One,
            dst_alpha: OneMinusSrcAlpha,
            constant: BlendConstant::ZERO,
            source_scale: SourceScale::ONE,
        },
        BlendMode::Multiply => BlendCommand {
            enabled: true,
            equation_rgb: Add,
            equation_alpha: Add,
            src_rgb: DstColor,
            dst_rgb: Zero,
            src_alpha: One,
            dst_alpha: OneMinusSrcAlpha,
            constant: BlendConstant::ZERO,
            source_scale: SourceScale::ONE,
        },
        BlendMode::AlphaSrcDst { src, dst } => weighted(src, dst, SrcAlpha, false),
        BlendMode::AddSrcDst { src, dst } => weighted(src, dst, One, true),
    }
}

fn weighted(src: u8, dst: u8, src_rgb: BlendFactor, scale_source_rgb: bool) -> BlendCommand {
    let srcw = src as f32 / 255.0;
    let dstw = dst as f32 / 255.0;
    BlendCommand {
        enabled: true,
        equation_rgb: BlendEquation::Add,
        equation_alpha: BlendEquation::Add,
        src_rgb,
        dst_rgb: BlendFactor::ConstantAlpha,
        src_alpha: BlendFactor::One,
        dst_alpha: BlendFactor::ConstantAlpha,
        constant: BlendConstant {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: dstw,
        },
        source_scale: SourceScale {
            rgb: if scale_source_rgb { srcw } else { 1.0 },
            alpha: srcw,
        },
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
