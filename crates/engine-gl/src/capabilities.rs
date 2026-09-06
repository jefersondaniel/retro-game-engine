//! Normalized OpenGL-family capability and profile data.
//!
//! Host runners translate platform queries into these pure Rust values before
//! constructing a `BatchPlanner`. This module intentionally avoids WebGL,
//! libretro, EGL, windowing, or raw GL types so the shared planner stays usable
//! across all OpenGL-family hosts.

use thiserror::Error;

use crate::vertex::{DEFAULT_MAX_GEOMETRY_BYTES_PER_BATCH, DEFAULT_MAX_QUADS_PER_BATCH};

#[derive(Debug, Clone, Error, PartialEq, Eq)]
pub enum GlPlanError {
    #[error("missing required OpenGL-family capability: {0}")]
    MissingCapability(&'static str),
    #[error("unsupported shader dialect for profile: {0}")]
    UnsupportedShaderDialect(&'static str),
    #[error("invalid OpenGL-family limit {name}: {value}")]
    InvalidLimit { name: &'static str, value: usize },
    #[error("invalid OpenGL-family vertex layout: {0}")]
    InvalidLayout(&'static str),
    #[error("primitive geometry exceeds the selected baseline: {0}")]
    PrimitiveTooLarge(&'static str),
    #[error("failed to reserve {what} scratch capacity")]
    Capacity { what: &'static str },
    #[error("invalid texture residency frame order: {0}")]
    InvalidFrameOrder(&'static str),
    #[error("invalid OpenGL-family submission plan: {0}")]
    InvalidSubmission(&'static str),
}

impl GlPlanError {
    pub(crate) const fn capacity(what: &'static str) -> Self {
        Self::Capacity { what }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DesktopGlProfile {
    Compatibility,
    Core,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LibretroGlContext {
    OpenGL,
    OpenGlCore,
    OpenGlEs2,
    OpenGlEs3,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SubmissionPath {
    DynamicVertex,
}

impl Default for SubmissionPath {
    fn default() -> Self {
        Self::DynamicVertex
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BufferUpdatePath {
    BufferSubData,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IndexCaps {
    U16DrawElements,
    Missing,
}

impl IndexCaps {
    pub const fn u16_draw_elements() -> Self {
        Self::U16DrawElements
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShaderSupport {
    Dialect(crate::ShaderDialect),
    Unsupported(&'static str),
    Missing,
}

impl ShaderSupport {
    pub const fn dialect(dialect: crate::ShaderDialect) -> Self {
        Self::Dialect(dialect)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SubmissionCaps {
    dynamic_vertex_buffers: bool,
    dynamic_index_buffers: bool,
    index_caps: IndexCaps,
    buffer_update_path: Option<BufferUpdatePath>,
    blend: bool,
    scissor: bool,
    viewport: bool,
}

impl SubmissionCaps {
    pub const fn baseline_2d() -> Self {
        Self {
            dynamic_vertex_buffers: true,
            dynamic_index_buffers: true,
            index_caps: IndexCaps::U16DrawElements,
            buffer_update_path: Some(BufferUpdatePath::BufferSubData),
            blend: true,
            scissor: true,
            viewport: true,
        }
    }

    pub const fn without_dynamic_vertex_buffers(mut self) -> Self {
        self.dynamic_vertex_buffers = false;
        self
    }

    pub const fn without_dynamic_index_buffers(mut self) -> Self {
        self.dynamic_index_buffers = false;
        self
    }

    pub const fn without_u16_draw_elements(mut self) -> Self {
        self.index_caps = IndexCaps::Missing;
        self
    }

    pub const fn without_buffer_sub_data(mut self) -> Self {
        self.buffer_update_path = None;
        self
    }

    pub const fn without_blend(mut self) -> Self {
        self.blend = false;
        self
    }

    pub const fn without_scissor(mut self) -> Self {
        self.scissor = false;
        self
    }

    pub const fn without_viewport(mut self) -> Self {
        self.viewport = false;
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextureCaps {
    rgba_upload: bool,
}

impl TextureCaps {
    pub const fn baseline_2d() -> Self {
        Self { rgba_upload: true }
    }

    pub const fn without_rgba_upload(mut self) -> Self {
        self.rgba_upload = false;
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GlLimits {
    pub max_quads_per_batch: usize,
    pub max_geometry_bytes_per_batch: usize,
}

impl GlLimits {
    pub const fn baseline_2d() -> Self {
        Self {
            max_quads_per_batch: DEFAULT_MAX_QUADS_PER_BATCH,
            max_geometry_bytes_per_batch: DEFAULT_MAX_GEOMETRY_BYTES_PER_BATCH,
        }
    }

    pub const fn with_max_quads_per_batch(mut self, max_quads_per_batch: usize) -> Self {
        self.max_quads_per_batch = max_quads_per_batch;
        self
    }

    pub const fn with_max_geometry_bytes_per_batch(
        mut self,
        max_geometry_bytes_per_batch: usize,
    ) -> Self {
        self.max_geometry_bytes_per_batch = max_geometry_bytes_per_batch;
        self
    }

    pub(crate) fn validated(self) -> Result<Self, GlPlanError> {
        if self.max_quads_per_batch == 0 {
            return Err(GlPlanError::InvalidLimit {
                name: "max_quads_per_batch",
                value: self.max_quads_per_batch,
            });
        }
        if self.max_geometry_bytes_per_batch == 0 {
            return Err(GlPlanError::InvalidLimit {
                name: "max_geometry_bytes_per_batch",
                value: self.max_geometry_bytes_per_batch,
            });
        }
        Ok(self)
    }
}

impl Default for GlLimits {
    fn default() -> Self {
        Self::baseline_2d()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GlCapabilities {
    limits: GlLimits,
    submission: SubmissionCaps,
    texture: TextureCaps,
    shader: ShaderSupport,
    path: SubmissionPath,
}

impl GlCapabilities {
    pub const fn webgl1(limits: GlLimits) -> Self {
        Self::baseline(limits, crate::ShaderDialect::GlslEs100)
    }

    pub const fn gles2(limits: GlLimits) -> Self {
        Self::baseline(limits, crate::ShaderDialect::GlslEs100)
    }

    pub const fn desktop_gl(profile: DesktopGlProfile, limits: GlLimits) -> Self {
        match profile {
            DesktopGlProfile::Compatibility => {
                Self::baseline(limits, crate::ShaderDialect::Glsl120Compat)
            }
            DesktopGlProfile::Core => Self::unsupported_core(limits),
        }
    }

    pub const fn libretro(context: LibretroGlContext, limits: GlLimits) -> Self {
        match context {
            LibretroGlContext::OpenGL => {
                Self::baseline(limits, crate::ShaderDialect::Glsl120Compat)
            }
            LibretroGlContext::OpenGlEs2 | LibretroGlContext::OpenGlEs3 => {
                Self::baseline(limits, crate::ShaderDialect::GlslEs100)
            }
            LibretroGlContext::OpenGlCore => Self::unsupported_core(limits),
        }
    }

    pub const fn from_parts(
        limits: GlLimits,
        submission: SubmissionCaps,
        texture: TextureCaps,
        shader: ShaderSupport,
    ) -> Self {
        Self {
            limits,
            submission,
            texture,
            shader,
            path: SubmissionPath::DynamicVertex,
        }
    }

    /// Deprecated baseline alias kept for the transitional wasm renderer.
    #[deprecated(note = "use GlCapabilities::webgl1(GlLimits::baseline_2d())")]
    #[doc(hidden)]
    pub const fn fallback() -> Self {
        Self::webgl1(GlLimits::baseline_2d())
    }

    pub const fn limits(self) -> GlLimits {
        self.limits
    }

    pub const fn shader_support(self) -> ShaderSupport {
        self.shader
    }

    pub(crate) fn validate(self) -> Result<ValidatedCapabilities, GlPlanError> {
        let limits = self.limits.validated()?;
        validate_submission(self.submission)?;
        if !self.texture.rgba_upload {
            return Err(GlPlanError::MissingCapability("RGBA texture upload"));
        }
        let dialect = match self.shader {
            ShaderSupport::Dialect(dialect) => dialect,
            ShaderSupport::Unsupported(reason) => {
                return Err(GlPlanError::UnsupportedShaderDialect(reason));
            }
            ShaderSupport::Missing => {
                return Err(GlPlanError::UnsupportedShaderDialect(
                    "missing shader dialect",
                ));
            }
        };
        Ok(ValidatedCapabilities {
            limits,
            path: self.path,
            dialect,
        })
    }

    const fn baseline(limits: GlLimits, dialect: crate::ShaderDialect) -> Self {
        Self {
            limits,
            submission: SubmissionCaps::baseline_2d(),
            texture: TextureCaps::baseline_2d(),
            shader: ShaderSupport::Dialect(dialect),
            path: SubmissionPath::DynamicVertex,
        }
    }

    const fn unsupported_core(limits: GlLimits) -> Self {
        Self {
            limits,
            submission: SubmissionCaps::baseline_2d(),
            texture: TextureCaps::baseline_2d(),
            shader: ShaderSupport::Unsupported("core GL profiles require deferred Glsl150Core"),
            path: SubmissionPath::DynamicVertex,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ValidatedCapabilities {
    pub limits: GlLimits,
    pub path: SubmissionPath,
    pub dialect: crate::ShaderDialect,
}

fn validate_submission(submission: SubmissionCaps) -> Result<(), GlPlanError> {
    if !submission.dynamic_vertex_buffers {
        return Err(GlPlanError::MissingCapability("dynamic vertex buffers"));
    }
    if !submission.dynamic_index_buffers {
        return Err(GlPlanError::MissingCapability("dynamic index buffers"));
    }
    if submission.index_caps != IndexCaps::U16DrawElements {
        return Err(GlPlanError::MissingCapability("u16 draw elements"));
    }
    if submission.buffer_update_path != Some(BufferUpdatePath::BufferSubData) {
        return Err(GlPlanError::MissingCapability("buffer sub data updates"));
    }
    if !submission.blend {
        return Err(GlPlanError::MissingCapability("blend"));
    }
    if !submission.scissor {
        return Err(GlPlanError::MissingCapability("scissor"));
    }
    if !submission.viewport {
        return Err(GlPlanError::MissingCapability("viewport"));
    }
    Ok(())
}

#[cfg(test)]
mod tests;
