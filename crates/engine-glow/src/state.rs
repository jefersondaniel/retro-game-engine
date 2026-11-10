//! Shared OpenGL/GLES adapter for shared semantic state commands.

use engine_gl::{
    BlendCommand, BlendEquation, BlendFactor, ClearCommand, FramebufferIntent, ScissorCommand,
    StateCommand,
};
use glow::HasContext;

use super::shader::ShaderPrograms;

#[derive(Debug, Default)]
pub(super) struct GlState {
    blend: Option<BlendCommand>,
    scissor: Option<ScissorCommand>,
    viewport: Option<engine_gl::GlViewport>,
    effective_changes: u32,
}

impl GlState {
    pub(super) fn apply(
        &mut self,
        gl: &glow::Context,
        programs: &mut ShaderPrograms,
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
                if programs.set_source_scale(gl, scale) {
                    self.effective_changes += 1;
                }
                Ok(())
            }
            StateCommand::LayerTransform(transform) => {
                if programs.set_layer_transform(gl, transform) {
                    self.effective_changes += 1;
                }
                Ok(())
            }
            StateCommand::LayerColor(color) => {
                if programs.set_layer_color(gl, color) {
                    self.effective_changes += 1;
                }
                Ok(())
            }
            StateCommand::Program(variant) => {
                if programs.use_variant(gl, variant) {
                    self.effective_changes += 1;
                }
                Ok(())
            }
            StateCommand::RepeatRect(rect) => {
                if programs.set_repeat_rect(gl, rect) {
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
    // The host/executor binds the concrete framebuffer before plan execution.
    // The pure command only records intent and never owns a driver handle.
    let _ = intent;
    Ok(())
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
    }
}
