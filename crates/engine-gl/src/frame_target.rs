//! Drawable-frame target descriptors for OpenGL-family host renderers.
//!
//! This module translates the shared `engine-core` projection fit into pure GL
//! planning inputs: physical drawable size, projected content rect, shader
//! logical resolution, scissor origin policy, and framebuffer binding intent.
//! It intentionally carries no WebGL, EGL, libretro, raw GL, or framebuffer
//! object handles; hosts keep those platform values private and use the explicit
//! submission skip path when no current drawable surface exists.

use engine_core::{PhysicalScissorRect, ProjectionFit, UVec2};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PhysicalTargetSize {
    width: u32,
    height: u32,
}

impl PhysicalTargetSize {
    pub const fn new(width: u32, height: u32) -> Self {
        Self { width, height }
    }

    pub const fn from_uvec2(size: UVec2) -> Self {
        Self::new(size.x, size.y)
    }

    pub const fn width(self) -> u32 {
        self.width
    }

    pub const fn height(self) -> u32 {
        self.height
    }

    pub const fn as_uvec2(self) -> UVec2 {
        UVec2::new(self.width, self.height)
    }

    pub const fn is_empty(self) -> bool {
        self.width == 0 || self.height == 0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GlLogicalResolution {
    width: u32,
    height: u32,
}

impl GlLogicalResolution {
    pub const fn new(width: u32, height: u32) -> Self {
        Self { width, height }
    }

    pub const fn from_uvec2(size: UVec2) -> Self {
        Self::new(size.x, size.y)
    }

    pub const fn width(self) -> u32 {
        self.width
    }

    pub const fn height(self) -> u32 {
        self.height
    }

    pub const fn as_uvec2(self) -> UVec2 {
        UVec2::new(self.width, self.height)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GlContentRect {
    y_down: PhysicalScissorRect,
}

impl GlContentRect {
    pub const fn from_y_down(rect: PhysicalScissorRect) -> Self {
        Self { y_down: rect }
    }

    pub const fn y_down(self) -> PhysicalScissorRect {
        self.y_down
    }

    pub const fn is_empty(self) -> bool {
        self.y_down.width == 0 || self.y_down.height == 0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ScissorOrigin {
    /// Input physical scissors are y-down with an upper-left origin.
    UpperLeft,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FramebufferIntent {
    UseCurrentDrawable,
    DefaultDrawableSurface,
    FrontendCurrentDrawable,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GlFrameTarget {
    physical_size: PhysicalTargetSize,
    content_rect: GlContentRect,
    logical_resolution: GlLogicalResolution,
    fit: ProjectionFit,
    scissor_origin: ScissorOrigin,
    framebuffer_intent: FramebufferIntent,
}

impl GlFrameTarget {
    pub fn drawable(
        fit: ProjectionFit,
        logical_resolution: GlLogicalResolution,
        framebuffer_intent: FramebufferIntent,
        scissor_origin: ScissorOrigin,
    ) -> Option<Self> {
        let physical_size = PhysicalTargetSize::from_uvec2(fit.physical_output_size);
        if physical_size.is_empty() {
            return None;
        }
        Some(Self {
            physical_size,
            content_rect: GlContentRect::from_y_down(fit.content_rect_physical()),
            logical_resolution,
            fit,
            scissor_origin,
            framebuffer_intent,
        })
    }

    pub const fn physical_size(self) -> PhysicalTargetSize {
        self.physical_size
    }

    pub const fn content_rect(self) -> GlContentRect {
        self.content_rect
    }

    pub const fn logical_resolution(self) -> GlLogicalResolution {
        self.logical_resolution
    }

    pub const fn projection_fit(self) -> ProjectionFit {
        self.fit
    }

    pub const fn scissor_origin(self) -> ScissorOrigin {
        self.scissor_origin
    }

    pub const fn framebuffer_intent(self) -> FramebufferIntent {
        self.framebuffer_intent
    }

    pub const fn has_content(self) -> bool {
        !self.content_rect.is_empty()
    }
}
