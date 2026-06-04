//! WebGL draw-state lowering for batches.
//!
//! This private module maps backend-neutral blend and scissor state to WebGL1
//! calls. It keeps global-state caches and y-down logical-to-bottom-left scissor
//! conversion out of `BrowserGl::render`, and never exposes WebGL handles through
//! framework render data.

use engine_core::{BlendMode, PhysicalScissorRect, RenderPrimitiveState};
use web_sys::WebGlRenderingContext;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct SourceScale {
    pub rgb: f32,
    pub alpha: f32,
}

impl SourceScale {
    pub const ONE: Self = Self {
        rgb: 1.0,
        alpha: 1.0,
    };
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct BlendLowering {
    pub enabled: bool,
    pub equation_rgb: u32,
    pub equation_alpha: u32,
    pub src_rgb: u32,
    pub dst_rgb: u32,
    pub src_alpha: u32,
    pub dst_alpha: u32,
    pub constant_color: [f32; 4],
    pub source_scale: SourceScale,
}

impl BlendLowering {
    fn disabled() -> Self {
        Self {
            enabled: false,
            equation_rgb: WebGlRenderingContext::FUNC_ADD,
            equation_alpha: WebGlRenderingContext::FUNC_ADD,
            src_rgb: WebGlRenderingContext::ONE,
            dst_rgb: WebGlRenderingContext::ZERO,
            src_alpha: WebGlRenderingContext::ONE,
            dst_alpha: WebGlRenderingContext::ZERO,
            constant_color: [0.0; 4],
            source_scale: SourceScale::ONE,
        }
    }
}

#[derive(Debug, Default)]
pub(super) struct BlendStateCache {
    current: Option<BlendLowering>,
}

impl BlendStateCache {
    pub(super) fn invalidate(&mut self) {
        self.current = None;
    }

    pub(super) fn apply(&mut self, gl: &WebGlRenderingContext, lowering: BlendLowering) {
        if self.current == Some(lowering) {
            return;
        }
        if lowering.enabled {
            gl.enable(WebGlRenderingContext::BLEND);
            gl.blend_equation_separate(lowering.equation_rgb, lowering.equation_alpha);
            gl.blend_func_separate(
                lowering.src_rgb,
                lowering.dst_rgb,
                lowering.src_alpha,
                lowering.dst_alpha,
            );
            gl.blend_color(
                lowering.constant_color[0],
                lowering.constant_color[1],
                lowering.constant_color[2],
                lowering.constant_color[3],
            );
        } else {
            gl.disable(WebGlRenderingContext::BLEND);
        }
        self.current = Some(lowering);
    }
}

#[derive(Debug, Default)]
pub(super) struct ScissorStateCache {
    current: Option<Option<(i32, i32, i32, i32)>>,
    changes: u32,
}

impl ScissorStateCache {
    pub(super) fn invalidate(&mut self) {
        self.current = None;
    }

    pub(super) fn disable(&mut self, gl: &WebGlRenderingContext) {
        self.apply(gl, None);
    }

    pub(super) fn apply(&mut self, gl: &WebGlRenderingContext, rect: Option<(i32, i32, i32, i32)>) {
        if self.current == Some(rect) {
            return;
        }
        if let Some((x, y, width, height)) = rect {
            gl.enable(WebGlRenderingContext::SCISSOR_TEST);
            gl.scissor(x, y, width, height);
        } else {
            gl.disable(WebGlRenderingContext::SCISSOR_TEST);
        }
        self.current = Some(rect);
        self.changes += 1;
    }

    pub(super) fn change_count(&self) -> u32 {
        self.changes
    }
}

pub(super) fn lower_blend(mode: BlendMode) -> BlendLowering {
    let alpha = WebGlRenderingContext::SRC_ALPHA;
    let inv_alpha = WebGlRenderingContext::ONE_MINUS_SRC_ALPHA;
    match mode {
        BlendMode::None => BlendLowering::disabled(),
        BlendMode::Alpha => BlendLowering {
            enabled: true,
            equation_rgb: WebGlRenderingContext::FUNC_ADD,
            equation_alpha: WebGlRenderingContext::FUNC_ADD,
            src_rgb: alpha,
            dst_rgb: inv_alpha,
            src_alpha: WebGlRenderingContext::ONE,
            dst_alpha: inv_alpha,
            constant_color: [0.0; 4],
            source_scale: SourceScale::ONE,
        },
        BlendMode::Add | BlendMode::AddAlpha => BlendLowering {
            enabled: true,
            equation_rgb: WebGlRenderingContext::FUNC_ADD,
            equation_alpha: WebGlRenderingContext::FUNC_ADD,
            src_rgb: alpha,
            dst_rgb: WebGlRenderingContext::ONE,
            src_alpha: WebGlRenderingContext::ONE,
            dst_alpha: inv_alpha,
            constant_color: [0.0; 4],
            source_scale: SourceScale::ONE,
        },
        BlendMode::Subtract => BlendLowering {
            enabled: true,
            equation_rgb: WebGlRenderingContext::FUNC_REVERSE_SUBTRACT,
            equation_alpha: WebGlRenderingContext::FUNC_ADD,
            src_rgb: alpha,
            dst_rgb: WebGlRenderingContext::ONE,
            src_alpha: WebGlRenderingContext::ONE,
            dst_alpha: inv_alpha,
            constant_color: [0.0; 4],
            source_scale: SourceScale::ONE,
        },
        BlendMode::Add1 => BlendLowering {
            enabled: true,
            equation_rgb: WebGlRenderingContext::FUNC_ADD,
            equation_alpha: WebGlRenderingContext::FUNC_ADD,
            src_rgb: WebGlRenderingContext::ONE,
            dst_rgb: WebGlRenderingContext::ONE,
            src_alpha: WebGlRenderingContext::ONE,
            dst_alpha: inv_alpha,
            constant_color: [0.0; 4],
            source_scale: SourceScale::ONE,
        },
        BlendMode::Multiply => BlendLowering {
            enabled: true,
            equation_rgb: WebGlRenderingContext::FUNC_ADD,
            equation_alpha: WebGlRenderingContext::FUNC_ADD,
            src_rgb: WebGlRenderingContext::DST_COLOR,
            dst_rgb: WebGlRenderingContext::ZERO,
            src_alpha: WebGlRenderingContext::ONE,
            dst_alpha: inv_alpha,
            constant_color: [0.0; 4],
            source_scale: SourceScale::ONE,
        },
        BlendMode::AlphaSrcDst { src, dst } => weighted_alpha(src, dst),
        BlendMode::AddSrcDst { src, dst } => weighted_add(src, dst),
    }
}

fn weighted_alpha(src: u8, dst: u8) -> BlendLowering {
    let srcw = src as f32 / 255.0;
    let dstw = dst as f32 / 255.0;
    BlendLowering {
        enabled: true,
        equation_rgb: WebGlRenderingContext::FUNC_ADD,
        equation_alpha: WebGlRenderingContext::FUNC_ADD,
        src_rgb: WebGlRenderingContext::SRC_ALPHA,
        dst_rgb: WebGlRenderingContext::CONSTANT_ALPHA,
        src_alpha: WebGlRenderingContext::ONE,
        dst_alpha: WebGlRenderingContext::CONSTANT_ALPHA,
        constant_color: [0.0, 0.0, 0.0, dstw],
        source_scale: SourceScale {
            rgb: srcw,
            alpha: srcw,
        },
    }
}

fn weighted_add(src: u8, dst: u8) -> BlendLowering {
    let srcw = src as f32 / 255.0;
    let dstw = dst as f32 / 255.0;
    BlendLowering {
        enabled: true,
        equation_rgb: WebGlRenderingContext::FUNC_ADD,
        equation_alpha: WebGlRenderingContext::FUNC_ADD,
        src_rgb: WebGlRenderingContext::ONE,
        dst_rgb: WebGlRenderingContext::CONSTANT_ALPHA,
        src_alpha: WebGlRenderingContext::ONE,
        dst_alpha: WebGlRenderingContext::CONSTANT_ALPHA,
        constant_color: [0.0, 0.0, 0.0, dstw],
        source_scale: SourceScale {
            rgb: srcw,
            alpha: srcw,
        },
    }
}

pub(super) fn apply_batch_render_state(
    gl: &WebGlRenderingContext,
    blend_cache: &mut BlendStateCache,
    scissor_cache: &mut ScissorStateCache,
    state: RenderPrimitiveState,
    scissor: Option<PhysicalScissorRect>,
) -> SourceScale {
    let lowering = lower_blend(state.blend);
    blend_cache.apply(gl, lowering);
    scissor_cache.apply(
        gl,
        scissor.map(|rect| webgl_physical_scissor_rect(rect, gl.drawing_buffer_height())),
    );
    lowering.source_scale
}

fn webgl_physical_scissor_rect(
    rect: PhysicalScissorRect,
    drawing_buffer_height: i32,
) -> (i32, i32, i32, i32) {
    (
        rect.x,
        drawing_buffer_height - rect.y - rect.height as i32,
        rect.width as i32,
        rect.height as i32,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn none_disables_blending() {
        assert!(!lower_blend(BlendMode::None).enabled);
    }

    #[test]
    fn subtract_uses_reverse_subtract_for_rgb() {
        assert_eq!(
            lower_blend(BlendMode::Subtract).equation_rgb,
            WebGlRenderingContext::FUNC_REVERSE_SUBTRACT
        );
    }

    #[test]
    fn weighted_modes_use_u8_units() {
        let lowering = lower_blend(BlendMode::alpha_src_dst_u8(128, 64));
        assert!((lowering.source_scale.rgb - 128.0 / 255.0).abs() < 0.0001);
        assert!((lowering.source_scale.alpha - 128.0 / 255.0).abs() < 0.0001);
        assert!((lowering.constant_color[3] - 64.0 / 255.0).abs() < 0.0001);
    }

    #[test]
    fn scissor_converts_y_down_to_webgl_bottom_left() {
        assert_eq!(
            webgl_physical_scissor_rect(
                PhysicalScissorRect {
                    x: 10,
                    y: 20,
                    width: 30,
                    height: 40,
                },
                200,
            ),
            (10, 140, 30, 40)
        );
    }
}
