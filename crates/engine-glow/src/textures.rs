//! Shared OpenGL/GLES texture residency handle map.

use std::collections::HashMap;

use engine_core::TextureFilter;
use engine_gl::{DrawOrdinal, ResidentTextureKey, SamplerKey, TextureAction, TextureUploadSource};
use glow::HasContext;

#[derive(Default)]
pub(super) struct GlTextures {
    handles: HashMap<ResidentTextureKey, glow::NativeTexture>,
    bound: Option<ResidentTextureKey>,
    diagnostics: TextureDiagnostics,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct TextureDiagnostics {
    texture_uploads: u32,
    texture_upload_bytes: u64,
    sampler_changes: u32,
}

#[derive(Debug, Default)]
pub(super) struct TextureApplyOutcome {
    pub(super) applied_actions: usize,
    pub(super) texture_uploads: u32,
    pub(super) texture_upload_bytes: u64,
    pub(super) sampler_changes: u32,
    pub(super) error: Option<anyhow::Error>,
}

impl GlTextures {
    pub(super) fn invalidate_binding(&mut self) {
        self.bound = None;
    }

    pub(super) fn apply_actions_until_ordinal(
        &mut self,
        gl: &glow::Context,
        actions: &[TextureAction],
        start: usize,
        draw_ordinal: DrawOrdinal,
    ) -> anyhow::Result<TextureApplyOutcome> {
        self.apply_actions_while(gl, actions, start, |action| {
            action
                .ordinal()
                .is_some_and(|ordinal| ordinal.get() <= draw_ordinal.get())
        })
    }

    pub(super) fn apply_trailing_actions(
        &mut self,
        gl: &glow::Context,
        actions: &[TextureAction],
        start: usize,
    ) -> anyhow::Result<TextureApplyOutcome> {
        self.apply_actions_while(gl, actions, start, |_| true)
    }

    pub(super) fn bind_for_draw(
        &mut self,
        gl: &glow::Context,
        key: ResidentTextureKey,
    ) -> anyhow::Result<bool> {
        let texture = self
            .handles
            .get(&key)
            .ok_or_else(|| anyhow::anyhow!("missing resident GPU texture for draw"))?;
        if self.bound == Some(key) {
            return Ok(false);
        }
        unsafe { gl.bind_texture(glow::TEXTURE_2D, Some(*texture)) };
        self.bound = Some(key);
        Ok(true)
    }

    pub(super) fn delete_all_with_current_context(&mut self, gl: &glow::Context) {
        for (_, texture) in self.handles.drain() {
            unsafe { gl.delete_texture(texture) };
        }
        self.bound = None;
    }

    pub(super) fn reset_frame_diagnostics(&mut self) {
        self.diagnostics = TextureDiagnostics::default();
    }

    fn apply_actions_while(
        &mut self,
        gl: &glow::Context,
        actions: &[TextureAction],
        start: usize,
        should_apply: impl Fn(&TextureAction) -> bool,
    ) -> anyhow::Result<TextureApplyOutcome> {
        let mut outcome = TextureApplyOutcome {
            applied_actions: start,
            ..TextureApplyOutcome::default()
        };
        let pending = &actions[start..];
        let count = pending
            .iter()
            .take_while(|action| should_apply(action))
            .count();
        let (applied, result) = super::upload::apply_checked_actions(&pending[..count], |action| {
            let stats = self.apply_one(gl, action)?;
            outcome.texture_uploads += stats.texture_uploads;
            outcome.texture_upload_bytes += stats.texture_upload_bytes;
            outcome.sampler_changes += stats.sampler_changes;
            Ok(())
        });
        outcome.applied_actions += applied;
        outcome.error = result.err();
        Ok(outcome)
    }

    fn apply_one(
        &mut self,
        gl: &glow::Context,
        action: &TextureAction,
    ) -> anyhow::Result<TextureDiagnostics> {
        // Upload helpers may change GL binding before failing. Never retain a
        // stale binding cache when the action did not complete.
        self.bound = None;
        match action {
            TextureAction::CreateAndUpload { key, upload, .. } => {
                let texture = create_texture(gl)?;
                if let Err(error) = upload_texture(gl, texture, upload) {
                    unsafe { gl.delete_texture(texture) };
                    return Err(error);
                }
                self.handles.insert(*key, texture);
                self.bound = Some(*key);
                Ok(TextureDiagnostics {
                    texture_uploads: 1,
                    texture_upload_bytes: upload.size().rgba8_bytes(),
                    sampler_changes: 0,
                })
            }
            TextureAction::UploadExisting { key, upload, .. } => {
                let texture = *self.handles.get(key).ok_or_else(|| {
                    anyhow::anyhow!("shared plan uploaded an unknown resident texture")
                })?;
                upload_texture(gl, texture, upload)?;
                self.bound = Some(*key);
                Ok(TextureDiagnostics {
                    texture_uploads: 1,
                    texture_upload_bytes: upload.size().rgba8_bytes(),
                    sampler_changes: 0,
                })
            }
            TextureAction::SetSampler { key, sampler, .. } => {
                let texture = *self.handles.get(key).ok_or_else(|| {
                    anyhow::anyhow!("shared plan sampled an unknown resident texture")
                })?;
                apply_sampler(gl, texture, *sampler);
                self.bound = Some(*key);
                Ok(TextureDiagnostics {
                    texture_uploads: 0,
                    texture_upload_bytes: 0,
                    sampler_changes: 1,
                })
            }
            TextureAction::DeleteResident { key } => {
                if let Some(texture) = self.handles.remove(key) {
                    unsafe { gl.delete_texture(texture) };
                }
                if self.bound == Some(*key) {
                    self.bound = None;
                }
                Ok(TextureDiagnostics::default())
            }
            TextureAction::ForgetResident { key } => {
                self.handles.remove(key);
                if self.bound == Some(*key) {
                    self.bound = None;
                }
                Ok(TextureDiagnostics::default())
            }
            TextureAction::ForgetAllResidents => {
                self.handles.clear();
                self.bound = None;
                Ok(TextureDiagnostics::default())
            }
        }
    }
}

fn create_texture(gl: &glow::Context) -> anyhow::Result<glow::NativeTexture> {
    unsafe {
        let texture = gl.create_texture().map_err(anyhow::Error::msg)?;
        gl.bind_texture(glow::TEXTURE_2D, Some(texture));
        gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 1);
        gl.tex_parameter_i32(
            glow::TEXTURE_2D,
            glow::TEXTURE_WRAP_S,
            glow::CLAMP_TO_EDGE as i32,
        );
        gl.tex_parameter_i32(
            glow::TEXTURE_2D,
            glow::TEXTURE_WRAP_T,
            glow::CLAMP_TO_EDGE as i32,
        );
        apply_sampler_to_bound(gl, SamplerKey::new(TextureFilter::Nearest));
        Ok(texture)
    }
}

fn upload_texture(
    gl: &glow::Context,
    texture: glow::NativeTexture,
    upload: &TextureUploadSource,
) -> anyhow::Result<()> {
    let size = upload.size();
    unsafe {
        gl.bind_texture(glow::TEXTURE_2D, Some(texture));
        gl.tex_image_2d(
            glow::TEXTURE_2D,
            0,
            glow::RGBA as i32,
            size.width_px() as i32,
            size.height_px() as i32,
            0,
            glow::RGBA,
            glow::UNSIGNED_BYTE,
            glow::PixelUnpackData::Slice(Some(upload.pixels())),
        );
    }
    super::upload::check_error(unsafe { gl.get_error() }, "texture upload")
}

fn apply_sampler(gl: &glow::Context, texture: glow::NativeTexture, sampler: SamplerKey) {
    unsafe {
        gl.bind_texture(glow::TEXTURE_2D, Some(texture));
    }
    apply_sampler_to_bound(gl, sampler);
}

fn apply_sampler_to_bound(gl: &glow::Context, sampler: SamplerKey) {
    let filter = match sampler.filter() {
        TextureFilter::Nearest => glow::NEAREST,
        TextureFilter::Linear => glow::LINEAR,
    } as i32;
    unsafe {
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, filter);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, filter);
    }
}
