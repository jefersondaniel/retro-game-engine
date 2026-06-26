//! Native OpenGL adapter for shared semantic state commands.

use engine_gl::{
    BlendCommand, BlendEquation, BlendFactor, ClearCommand, FramebufferIntent, RepeatCommand,
    ScissorCommand, SourceScale, StateCommand,
};
use glow::HasContext;

use super::shader::StandardUniforms;

#[derive(Debug, Default)]
pub(super) struct NativeGlState {
    blend: Option<BlendCommand>,
    scissor: Option<ScissorCommand>,
    viewport: Option<engine_gl::GlViewport>,
    repeat: Option<RepeatCommand>,
    source_scale: Option<SourceScale>,
    effective_changes: u32,
}

impl NativeGlState {
    pub(super) fn apply(
        &mut self,
        gl: &glow::Context,
        uniforms: &StandardUniforms,
        command: StateCommand,
    ) -> anyhow::Result<()> {
        match command {
            StateCommand::BindFramebuffer(intent) => apply_framebuffer_intent(intent),
            StateCommand::Scissor(command) => {
                if self.scissor != Some(command) {
                    unsafe {
                        match command {
                            ScissorCommand::Disable => gl.disable(glow::SCISSOR_TEST),
                            ScissorCommand::Enable(rect) => {
                                gl.enable(glow::SCISSOR_TEST);
                                gl.scissor(rect.x, rect.y, rect.width as i32, rect.height as i32);
                            }
                        }
                    }
                    self.scissor = Some(command);
                    self.effective_changes += 1;
                }
                Ok(())
            }
            StateCommand::ClearColor(color) => {
                unsafe { gl.clear_color(color.r, color.g, color.b, color.a) };
                self.effective_changes += 1;
                Ok(())
            }
            StateCommand::Clear(command) => {
                apply_clear(gl, command);
                Ok(())
            }
            StateCommand::Viewport(viewport) => {
                if self.viewport != Some(viewport) {
                    unsafe {
                        gl.viewport(
                            viewport.x,
                            viewport.y,
                            viewport.width as i32,
                            viewport.height as i32,
                        );
                    }
                    self.viewport = Some(viewport);
                    self.effective_changes += 1;
                }
                Ok(())
            }
            StateCommand::Blend(command) => self.apply_blend(gl, command),
            StateCommand::SourceScale(scale) => {
                if self.source_scale != Some(scale) {
                    unsafe {
                        gl.uniform_2_f32(Some(&uniforms.source_scale), scale.rgb, scale.alpha);
                    }
                    self.source_scale = Some(scale);
                    self.effective_changes += 1;
                }
                Ok(())
            }
            StateCommand::Repeat(command) => {
                if self.repeat != Some(command) {
                    unsafe {
                        gl.uniform_1_i32(Some(&uniforms.repeat), i32::from(command.shader_repeat));
                    }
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
    }

    pub(super) fn effective_change_count(&self) -> u32 {
        self.effective_changes
    }

    fn apply_blend(&mut self, gl: &glow::Context, command: BlendCommand) -> anyhow::Result<()> {
        if self.blend == Some(command) {
            return Ok(());
        }
        unsafe {
            if command.enabled {
                gl.enable(glow::BLEND);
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
                gl.disable(glow::BLEND);
            }
        }
        self.blend = Some(command);
        self.effective_changes += 1;
        Ok(())
    }
}

fn apply_framebuffer_intent(intent: FramebufferIntent) -> anyhow::Result<()> {
    match intent {
        FramebufferIntent::UseCurrentDrawable | FramebufferIntent::DefaultDrawableSurface => Ok(()),
        FramebufferIntent::FrontendCurrentDrawable => {
            anyhow::bail!("libretro frontend drawable intent is not valid for native desktop")
        }
    }
}

fn apply_clear(gl: &glow::Context, _command: ClearCommand) {
    unsafe { gl.clear(glow::COLOR_BUFFER_BIT) };
}

fn blend_equation(equation: BlendEquation) -> u32 {
    match equation {
        BlendEquation::Add => glow::FUNC_ADD,
        BlendEquation::ReverseSubtract => glow::FUNC_REVERSE_SUBTRACT,
    }
}

fn blend_factor(factor: BlendFactor) -> u32 {
    match factor {
        BlendFactor::Zero => glow::ZERO,
        BlendFactor::One => glow::ONE,
        BlendFactor::SrcAlpha => glow::SRC_ALPHA,
        BlendFactor::OneMinusSrcAlpha => glow::ONE_MINUS_SRC_ALPHA,
        BlendFactor::DstColor => glow::DST_COLOR,
        BlendFactor::ConstantAlpha => glow::CONSTANT_ALPHA,
    }
}
