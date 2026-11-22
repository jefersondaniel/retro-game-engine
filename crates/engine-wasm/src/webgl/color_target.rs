//! A framebuffer object whose colour is an RGBA8 texture: the offscreen image
//! (`present.rs`), and where a repeated frame draws while the scene goes
//! straight to the canvas (`render_straight` in `webgl.rs`).
//!
//! RGBA8 colour attachments are core in WebGL1, so this needs no extension.
//! The texture samples nearest and clamps at its edges; the caller changes
//! the filter where it presents with another one.

use engine_core::UVec2;
use web_sys::{WebGlFramebuffer, WebGlRenderingContext as Gl, WebGlTexture};

pub(super) struct ColorTarget {
    pub(super) framebuffer: WebGlFramebuffer,
    pub(super) texture: WebGlTexture,
}

impl ColorTarget {
    /// Create one of `size`. Leaves its framebuffer and texture bound:
    /// callers invalidate their cached bindings.
    pub(super) fn new(gl: &Gl, size: UVec2) -> anyhow::Result<Self> {
        let texture = gl
            .create_texture()
            .ok_or_else(|| anyhow::anyhow!("failed to create an offscreen colour texture"))?;
        gl.bind_texture(Gl::TEXTURE_2D, Some(&texture));
        let allocated = gl
            .tex_image_2d_with_i32_and_i32_and_i32_and_format_and_type_and_opt_u8_array(
                Gl::TEXTURE_2D,
                0,
                Gl::RGBA as i32,
                size.x as i32,
                size.y as i32,
                0,
                Gl::RGBA,
                Gl::UNSIGNED_BYTE,
                None,
            );
        if let Err(error) = allocated {
            gl.delete_texture(Some(&texture));
            anyhow::bail!("allocating an offscreen colour texture failed: {error:?}");
        }
        for (parameter, value) in [
            (Gl::TEXTURE_MIN_FILTER, Gl::NEAREST),
            (Gl::TEXTURE_MAG_FILTER, Gl::NEAREST),
            (Gl::TEXTURE_WRAP_S, Gl::CLAMP_TO_EDGE),
            (Gl::TEXTURE_WRAP_T, Gl::CLAMP_TO_EDGE),
        ] {
            gl.tex_parameteri(Gl::TEXTURE_2D, parameter, value as i32);
        }
        let Some(framebuffer) = gl.create_framebuffer() else {
            gl.delete_texture(Some(&texture));
            anyhow::bail!("failed to create an offscreen framebuffer");
        };
        gl.bind_framebuffer(Gl::FRAMEBUFFER, Some(&framebuffer));
        gl.framebuffer_texture_2d(
            Gl::FRAMEBUFFER,
            Gl::COLOR_ATTACHMENT0,
            Gl::TEXTURE_2D,
            Some(&texture),
            0,
        );
        let status = gl.check_framebuffer_status(Gl::FRAMEBUFFER);
        if status != Gl::FRAMEBUFFER_COMPLETE {
            gl.bind_framebuffer(Gl::FRAMEBUFFER, None);
            gl.delete_framebuffer(Some(&framebuffer));
            gl.delete_texture(Some(&texture));
            anyhow::bail!(
                "offscreen target {}x{} is incomplete (status {status:#x})",
                size.x,
                size.y
            );
        }
        Ok(Self {
            framebuffer,
            texture,
        })
    }

    pub(super) fn bind(&self, gl: &Gl) {
        gl.bind_framebuffer(Gl::FRAMEBUFFER, Some(&self.framebuffer));
    }

    pub(super) fn delete(self, gl: &Gl) {
        gl.delete_framebuffer(Some(&self.framebuffer));
        gl.delete_texture(Some(&self.texture));
    }
}
