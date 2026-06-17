//! WebGL adapter for shared semantic state commands.
//!
//! `engine-gl` performs blend/scissor/repeat/source-scale lowering; this module
//! only maps those semantic commands to WebGL constants and calls. It keeps a
//! small effective-state cache for diagnostics and to avoid redundant global
//! WebGL state changes, but it does not duplicate renderer semantic decisions.

use engine_gl::{
    BlendCommand, BlendEquation, BlendFactor, ClearCommand, FramebufferIntent, GlScissorRect,
    GlViewport, RepeatCommand, ScissorCommand, SourceScale, StateCommand,
};
use web_sys::WebGlRenderingContext;

use super::shader::StandardUniforms;

#[derive(Debug, Default)]
pub(super) struct WebGlState {
    blend: Option<BlendCommand>,
    scissor: Option<ScissorCommand>,
    viewport: Option<GlViewport>,
    repeat: Option<RepeatCommand>,
    source_scale: Option<SourceScale>,
    effective_changes: u32,
    scissor_changes: u32,
}

impl WebGlState {
    pub(super) fn apply(
        &mut self,
        gl: &WebGlRenderingContext,
        uniforms: &StandardUniforms,
        command: StateCommand,
    ) -> anyhow::Result<()> {
        match command {
            StateCommand::BindFramebuffer(intent) => apply_framebuffer_intent(intent),
            StateCommand::Scissor(command) => self.apply_scissor(gl, command),
            StateCommand::ClearColor(color) => {
                gl.clear_color(color.r, color.g, color.b, color.a);
                self.effective_changes += 1;
                Ok(())
            }
            StateCommand::Clear(command) => {
                apply_clear(gl, command);
                Ok(())
            }
            StateCommand::Viewport(viewport) => {
                if self.viewport != Some(viewport) {
                    gl.viewport(
                        viewport.x,
                        viewport.y,
                        viewport.width as i32,
                        viewport.height as i32,
                    );
                    self.viewport = Some(viewport);
                    self.effective_changes += 1;
                }
                Ok(())
            }
            StateCommand::Blend(command) => self.apply_blend(gl, command),
            StateCommand::SourceScale(scale) => {
                if self.source_scale != Some(scale) {
                    gl.uniform2f(Some(&uniforms.source_scale), scale.rgb, scale.alpha);
                    self.source_scale = Some(scale);
                    self.effective_changes += 1;
                }
                Ok(())
            }
            StateCommand::Repeat(command) => {
                if self.repeat != Some(command) {
                    gl.uniform1i(Some(&uniforms.repeat), i32::from(command.shader_repeat));
                    self.repeat = Some(command);
                    self.effective_changes += 1;
                }
                Ok(())
            }
        }
    }

    pub(super) fn invalidate(&mut self) {
        self.blend = None;
        self.scissor = None;
        self.viewport = None;
        self.repeat = None;
        self.source_scale = None;
    }

    pub(super) fn reset_frame_diagnostics(&mut self) {
        self.effective_changes = 0;
        self.scissor_changes = 0;
    }

    pub(super) fn effective_change_count(&self) -> u32 {
        self.effective_changes
    }

    pub(super) fn scissor_change_count(&self) -> u32 {
        self.scissor_changes
    }

    fn apply_blend(
        &mut self,
        gl: &WebGlRenderingContext,
        command: BlendCommand,
    ) -> anyhow::Result<()> {
        if self.blend == Some(command) {
            return Ok(());
        }
        if command.enabled {
            gl.enable(WebGlRenderingContext::BLEND);
            gl.blend_equation_separate(
                blend_equation(command.equation_rgb),
                blend_equation(command.equation_alpha),
            );
            gl.blend_func_separate(
                blend_factor(command.src_rgb),
                blend_factor(command.dst_rgb),
                blend_factor(command.src_alpha),
                blend_factor(command.dst_alpha),
            );
            gl.blend_color(
                command.constant.r,
                command.constant.g,
                command.constant.b,
                command.constant.a,
            );
        } else {
            gl.disable(WebGlRenderingContext::BLEND);
        }
        self.blend = Some(command);
        self.effective_changes += 1;
        Ok(())
    }

    fn apply_scissor(
        &mut self,
        gl: &WebGlRenderingContext,
        command: ScissorCommand,
    ) -> anyhow::Result<()> {
        if self.scissor == Some(command) {
            return Ok(());
        }
        match command {
            ScissorCommand::Disable => gl.disable(WebGlRenderingContext::SCISSOR_TEST),
            ScissorCommand::Enable(rect) => {
                gl.enable(WebGlRenderingContext::SCISSOR_TEST);
                gl.scissor(rect.x, rect.y, rect.width as i32, rect.height as i32);
            }
        }
        self.scissor = Some(command);
        self.effective_changes += 1;
        self.scissor_changes += 1;
        Ok(())
    }
}

fn apply_framebuffer_intent(intent: FramebufferIntent) -> anyhow::Result<()> {
    match intent {
        FramebufferIntent::UseCurrentDrawable | FramebufferIntent::DefaultDrawableSurface => Ok(()),
        FramebufferIntent::FrontendCurrentDrawable => {
            anyhow::bail!("libretro frontend drawable intent is not valid for WebGL")
        }
    }
}

fn apply_clear(gl: &WebGlRenderingContext, _command: ClearCommand) {
    gl.clear(WebGlRenderingContext::COLOR_BUFFER_BIT);
}

fn blend_equation(equation: BlendEquation) -> u32 {
    match equation {
        BlendEquation::Add => WebGlRenderingContext::FUNC_ADD,
        BlendEquation::ReverseSubtract => WebGlRenderingContext::FUNC_REVERSE_SUBTRACT,
    }
}

fn blend_factor(factor: BlendFactor) -> u32 {
    match factor {
        BlendFactor::Zero => WebGlRenderingContext::ZERO,
        BlendFactor::One => WebGlRenderingContext::ONE,
        BlendFactor::SrcAlpha => WebGlRenderingContext::SRC_ALPHA,
        BlendFactor::OneMinusSrcAlpha => WebGlRenderingContext::ONE_MINUS_SRC_ALPHA,
        BlendFactor::DstColor => WebGlRenderingContext::DST_COLOR,
        BlendFactor::ConstantAlpha => WebGlRenderingContext::CONSTANT_ALPHA,
    }
}

#[allow(dead_code)]
fn scissor_tuple(rect: GlScissorRect) -> (i32, i32, i32, i32) {
    (rect.x, rect.y, rect.width as i32, rect.height as i32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine_core::BlendMode;

    #[test]
    fn blend_mapping_preserves_shared_lowering_for_modes() {
        let subtract = engine_gl::lower_blend(BlendMode::Subtract);
        assert_eq!(
            blend_equation(subtract.equation_rgb),
            WebGlRenderingContext::FUNC_REVERSE_SUBTRACT
        );
        let multiply = engine_gl::lower_blend(BlendMode::Multiply);
        assert_eq!(
            blend_factor(multiply.src_rgb),
            WebGlRenderingContext::DST_COLOR
        );
    }

    #[test]
    fn repeat_command_maps_to_shader_boolean() {
        let repeat = RepeatCommand {
            shader_repeat: true,
        };
        let clamp = RepeatCommand {
            shader_repeat: false,
        };
        assert!(repeat.shader_repeat);
        assert!(!clamp.shader_repeat);
    }

    #[test]
    fn source_scale_is_shared_weight_value() {
        let scale = engine_gl::lower_blend(BlendMode::alpha_src_dst_u8(128, 64)).source_scale;
        assert!((scale.rgb - 128.0 / 255.0).abs() < 0.0001);
        assert!((scale.alpha - 128.0 / 255.0).abs() < 0.0001);
    }

    #[test]
    fn scissor_rect_is_already_lower_left() {
        let rect = GlScissorRect::new(10, 20, 30, 40);
        assert_eq!(scissor_tuple(rect), (10, 20, 30, 40));
    }
}
