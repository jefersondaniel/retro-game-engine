//! WebGL context acquisition and normalized limit queries.
//!
//! Browser startup stays WebGL2-first for compatibility with the existing wasm
//! shell, but all rendering uses the WebGL1/GLES2-compatible shared GL contract.
//! This module owns DOM context request order, WebGL output-limit normalization,
//! and the private WebGL1-only request path used by tests/proofs; renderer
//! construction lives in `BrowserGl` after a context has been acquired.
//!
//! The context is asked for with [`CANVAS_ATTRIBUTES`], not the browser's
//! defaults, which give the canvas a multisampled, translucent backing store
//! with a depth buffer that the renderer never uses.

use engine_core::UVec2;
use engine_gl::{GlCapabilities, GlLimits};
use js_sys::{Array, Int32Array};
use wasm_bindgen::JsCast;
use web_sys::{
    HtmlCanvasElement, WebGl2RenderingContext, WebGlContextAttributes, WebGlRenderingContext,
};

use crate::browser::{js_error, CanvasOutputLimits};

/// What the renderer needs of the canvas's backing store.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct CanvasAttributes {
    pub(super) antialias: bool,
    pub(super) alpha: bool,
    pub(super) depth: bool,
    pub(super) stencil: bool,
}

/// The renderer draws 2D batches in order, with no depth or stencil test, and
/// smooths nothing by multisampling: every edge is a texel's. The page never
/// shows through: frames are opaque on every host (native windows ask for no
/// transparency), so the canvas is too, which also spares the browser's
/// compositor a blend. Without multisampling the store is the canvas's own
/// pixels, with no resolve each frame: on a Mali-450 under Chromium 108 these
/// attributes took a two-pass frame from 30 to 27 ms. `desynchronized` (85 ms
/// frames there) and `powerPreference` are left at the browser's choice.
pub(super) const CANVAS_ATTRIBUTES: CanvasAttributes = CanvasAttributes {
    antialias: false,
    alpha: false,
    depth: false,
    stencil: false,
};

impl CanvasAttributes {
    fn to_web(self) -> WebGlContextAttributes {
        let attributes = WebGlContextAttributes::new();
        attributes.set_antialias(self.antialias);
        attributes.set_alpha(self.alpha);
        attributes.set_depth(self.depth);
        attributes.set_stencil(self.stencil);
        attributes
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ContextRequestPolicy {
    WebGl2First,
    WebGl1OnlyProof,
}

pub(super) struct WebGlContext {
    pub(super) gl: WebGlRenderingContext,
    /// The same context as WebGL 2, when the browser gave one: rendering
    /// keeps to WebGL 1 calls, and only fences use it (ADR 0071).
    pub(super) gl2: Option<WebGl2RenderingContext>,
    pub(super) max_texture_size: u32,
    pub(super) output_limits: CanvasOutputLimits,
    pub(super) capabilities: GlCapabilities,
}

impl WebGlContext {
    pub(super) fn acquire(canvas: &HtmlCanvasElement) -> anyhow::Result<Self> {
        Self::acquire_with_policy(canvas, ContextRequestPolicy::WebGl2First)
    }

    #[allow(dead_code)]
    pub(super) fn acquire_webgl1_only_for_proof(
        canvas: &HtmlCanvasElement,
    ) -> anyhow::Result<Self> {
        Self::acquire_with_policy(canvas, ContextRequestPolicy::WebGl1OnlyProof)
    }

    fn acquire_with_policy(
        canvas: &HtmlCanvasElement,
        policy: ContextRequestPolicy,
    ) -> anyhow::Result<Self> {
        let attributes = CANVAS_ATTRIBUTES.to_web();
        for name in context_request_order(policy) {
            let requested = canvas
                .get_context_with_context_options(name, &attributes)
                .map_err(|error| js_error(&format!("failed to request {name} context"), error))?;
            if let Some(context) = requested {
                let gl2 = (*name == "webgl2")
                    .then(|| context.clone().unchecked_into::<WebGl2RenderingContext>());
                let gl = context.unchecked_into::<WebGlRenderingContext>();
                let limits = query_webgl_limits(&gl);
                return Ok(Self {
                    gl,
                    gl2,
                    max_texture_size: limits.max_texture_size,
                    output_limits: limits.output_limits,
                    capabilities: normalized_webgl_capabilities(),
                });
            }
        }
        anyhow::bail!("browser did not provide a supported WebGL context")
    }

    pub(super) fn refresh_limits(&mut self) {
        let limits = query_webgl_limits(&self.gl);
        self.max_texture_size = limits.max_texture_size;
        self.output_limits = limits.output_limits;
    }
}

pub(super) fn normalized_webgl_capabilities() -> GlCapabilities {
    GlCapabilities::webgl1(GlLimits::baseline_2d())
}

fn context_request_order(policy: ContextRequestPolicy) -> &'static [&'static str] {
    match policy {
        ContextRequestPolicy::WebGl2First => &["webgl2", "webgl"],
        ContextRequestPolicy::WebGl1OnlyProof => &["webgl"],
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct QueriedWebGlLimits {
    pub(super) max_texture_size: u32,
    pub(super) output_limits: CanvasOutputLimits,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct RawWebGlOutputLimits {
    max_texture_size: Option<u32>,
    max_renderbuffer_size: Option<u32>,
    max_viewport_dims: Option<UVec2>,
}

pub(super) fn query_webgl_limits(gl: &WebGlRenderingContext) -> QueriedWebGlLimits {
    normalize_webgl_output_limits(RawWebGlOutputLimits {
        max_texture_size: scalar_limit_parameter(gl, WebGlRenderingContext::MAX_TEXTURE_SIZE),
        max_renderbuffer_size: scalar_limit_parameter(
            gl,
            WebGlRenderingContext::MAX_RENDERBUFFER_SIZE,
        ),
        max_viewport_dims: viewport_dims_parameter(gl),
    })
}

fn normalize_webgl_output_limits(raw: RawWebGlOutputLimits) -> QueriedWebGlLimits {
    let max_texture_size = raw.max_texture_size.unwrap_or(4096).max(1);
    let max_renderbuffer_size = raw
        .max_renderbuffer_size
        .filter(|size| *size > 0)
        .unwrap_or(max_texture_size)
        .max(1);
    let max_viewport_dims = raw
        .max_viewport_dims
        .filter(|size| size.x > 0 && size.y > 0)
        .unwrap_or(UVec2::splat(max_texture_size));
    let output_max_size = UVec2::new(
        max_texture_size
            .min(max_renderbuffer_size)
            .min(max_viewport_dims.x),
        max_texture_size
            .min(max_renderbuffer_size)
            .min(max_viewport_dims.y),
    )
    .max(UVec2::ONE);

    QueriedWebGlLimits {
        max_texture_size,
        output_limits: CanvasOutputLimits::with_max_size(output_max_size),
    }
}

fn scalar_limit_parameter(gl: &WebGlRenderingContext, parameter: u32) -> Option<u32> {
    gl.get_parameter(parameter)
        .ok()
        .and_then(|value| value.as_f64())
        .filter(|value| value.is_finite() && *value > 0.0)
        .map(|value| value.min(u32::MAX as f64) as u32)
}

fn viewport_dims_parameter(gl: &WebGlRenderingContext) -> Option<UVec2> {
    gl.get_parameter(WebGlRenderingContext::MAX_VIEWPORT_DIMS)
        .ok()
        .and_then(viewport_dims_from_js)
}

fn viewport_dims_from_js(value: wasm_bindgen::JsValue) -> Option<UVec2> {
    if value.is_instance_of::<Int32Array>() {
        let array = Int32Array::from(value);
        return viewport_dims_from_array(array.length(), |index| array.get_index(index) as f64);
    }
    if Array::is_array(&value) {
        let array = Array::from(&value);
        return viewport_dims_from_array(array.length(), |index| {
            array.get(index).as_f64().unwrap_or(0.0)
        });
    }
    None
}

fn viewport_dims_from_array(length: u32, value_at: impl Fn(u32) -> f64) -> Option<UVec2> {
    if length < 2 {
        return None;
    }
    let width = value_at(0);
    let height = value_at(1);
    if width.is_finite() && width > 0.0 && height.is_finite() && height > 0.0 {
        Some(UVec2::new(
            width.min(u32::MAX as f64) as u32,
            height.min(u32::MAX as f64) as u32,
        ))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine_core::uvec2;

    #[test]
    fn the_canvas_has_no_multisampling_depth_stencil_or_translucency() {
        assert_eq!(
            CANVAS_ATTRIBUTES,
            CanvasAttributes {
                antialias: false,
                alpha: false,
                depth: false,
                stencil: false,
            }
        );
    }

    #[test]
    fn normal_context_request_order_is_webgl2_first() {
        assert_eq!(
            context_request_order(ContextRequestPolicy::WebGl2First),
            ["webgl2", "webgl"]
        );
    }

    #[test]
    fn proof_context_request_order_is_webgl1_only() {
        assert_eq!(
            context_request_order(ContextRequestPolicy::WebGl1OnlyProof),
            ["webgl"]
        );
    }

    #[test]
    fn normalized_capabilities_use_webgl1_baseline() {
        assert_eq!(
            normalized_webgl_capabilities(),
            GlCapabilities::webgl1(GlLimits::baseline_2d())
        );
    }

    #[test]
    fn output_limits_use_renderbuffer_and_viewport_without_shrinking_texture_caps() {
        let limits = normalize_webgl_output_limits(RawWebGlOutputLimits {
            max_texture_size: Some(8192),
            max_renderbuffer_size: Some(4096),
            max_viewport_dims: Some(uvec2(2048, 3072)),
        });

        assert_eq!(limits.max_texture_size, 8192);
        assert_eq!(limits.output_limits.max_size, uvec2(2048, 3072));
    }

    #[test]
    fn malformed_output_limits_fall_back_to_safe_values() {
        let limits = normalize_webgl_output_limits(RawWebGlOutputLimits {
            max_texture_size: None,
            max_renderbuffer_size: Some(0),
            max_viewport_dims: Some(UVec2::ZERO),
        });

        assert_eq!(limits.max_texture_size, 4096);
        assert_eq!(limits.output_limits.max_size, uvec2(4096, 4096));
    }

    #[test]
    fn viewport_dim_parser_rejects_short_or_invalid_values() {
        assert_eq!(viewport_dims_from_array(1, |_| 4096.0), None);
        assert_eq!(
            viewport_dims_from_array(2, |index| if index == 0 { -1.0 } else { 4096.0 }),
            None
        );
        assert_eq!(
            viewport_dims_from_array(2, |index| if index == 0 { 800.0 } else { 600.0 }),
            Some(uvec2(800, 600))
        );
    }
}
