//! WebGL texture-handle map driven by shared residency actions.
//!
//! The shared `engine-gl` residency planner owns identity, revision, sampler,
//! grace-window, delete, and forget decisions. This module keeps only wasm-local
//! `ResidentTextureKey -> WebGlTexture` handles and applies ordered
//! `TextureAction`s. The current two glyph-atlas upload cap remains wasm-local
//! and prefix-only: when exhausted, action application stops before the first
//! unapplied upload so residency metadata can be re-emitted next drawable frame.

use std::collections::HashMap;

use engine_core::TextureFilter;
use engine_gl::{
    DrawOrdinal, ResidentTextureKey, SamplerKey, TextureAction, TextureIdentity,
    TextureUploadSource,
};
use web_sys::{WebGlRenderingContext, WebGlTexture};

use crate::browser::js_error;

#[derive(Default)]
pub(super) struct WebGlTextures {
    handles: HashMap<ResidentTextureKey, WebGlTexture>,
    bound: Option<ResidentTextureKey>,
    diagnostics: TextureDiagnostics,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct TextureDiagnostics {
    texture_uploads: u32,
    texture_upload_bytes: u64,
    sampler_changes: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct GlyphUploadBudget {
    remaining_glyph_uploads: Option<u16>,
}

impl Default for GlyphUploadBudget {
    fn default() -> Self {
        Self::uncapped()
    }
}

impl GlyphUploadBudget {
    pub(super) const fn glyph_atlas_uploads(uploads: u16) -> Self {
        Self {
            remaining_glyph_uploads: Some(uploads),
        }
    }

    pub(super) const fn uncapped() -> Self {
        Self {
            remaining_glyph_uploads: None,
        }
    }

    fn try_consume_for_upload(&mut self, upload: &TextureUploadSource) -> bool {
        if !matches!(upload.identity(), TextureIdentity::GlyphAtlas { .. }) {
            return true;
        }
        let Some(remaining) = &mut self.remaining_glyph_uploads else {
            return true;
        };
        if *remaining == 0 {
            false
        } else {
            *remaining -= 1;
            true
        }
    }
}

#[derive(Debug, Default)]
pub(super) struct TextureApplyOutcome {
    pub(super) applied_actions: usize,
    pub(super) stopped_at_prefix: bool,
    pub(super) remaining_budget: GlyphUploadBudget,
    pub(super) texture_uploads: u32,
    pub(super) texture_upload_bytes: u64,
    pub(super) sampler_changes: u32,
    pub(super) error: Option<anyhow::Error>,
}

impl WebGlTextures {
    pub(super) fn apply_actions_until_ordinal(
        &mut self,
        gl: &WebGlRenderingContext,
        actions: &[TextureAction],
        start: usize,
        draw_ordinal: DrawOrdinal,
        budget: GlyphUploadBudget,
    ) -> anyhow::Result<TextureApplyOutcome> {
        self.apply_actions_while(gl, actions, start, budget, |action| {
            action
                .ordinal()
                .is_some_and(|ordinal| ordinal.get() <= draw_ordinal.get())
        })
    }

    pub(super) fn apply_trailing_actions(
        &mut self,
        gl: &WebGlRenderingContext,
        actions: &[TextureAction],
        start: usize,
        budget: GlyphUploadBudget,
    ) -> anyhow::Result<TextureApplyOutcome> {
        self.apply_actions_while(gl, actions, start, budget, |_| true)
    }

    pub(super) fn bind_for_draw(
        &mut self,
        gl: &WebGlRenderingContext,
        key: ResidentTextureKey,
    ) -> anyhow::Result<bool> {
        let texture = self
            .handles
            .get(&key)
            .ok_or_else(|| anyhow::anyhow!("missing resident WebGL texture for draw"))?;
        if self.bound == Some(key) {
            return Ok(false);
        }
        gl.bind_texture(WebGlRenderingContext::TEXTURE_2D, Some(texture));
        self.bound = Some(key);
        Ok(true)
    }

    pub(super) fn forget_all_after_context_loss(&mut self) {
        self.handles.clear();
        self.bound = None;
    }

    pub(super) fn delete_all_with_current_context(&mut self, gl: &WebGlRenderingContext) {
        for (_, texture) in self.handles.drain() {
            gl.delete_texture(Some(&texture));
        }
        self.bound = None;
    }

    pub(super) fn len(&self) -> usize {
        self.handles.len()
    }

    pub(super) fn reset_frame_diagnostics(&mut self) {
        self.diagnostics = TextureDiagnostics::default();
    }

    fn apply_actions_while(
        &mut self,
        gl: &WebGlRenderingContext,
        actions: &[TextureAction],
        start: usize,
        mut budget: GlyphUploadBudget,
        should_apply: impl Fn(&TextureAction) -> bool,
    ) -> anyhow::Result<TextureApplyOutcome> {
        let mut index = start;
        let mut outcome = TextureApplyOutcome {
            applied_actions: start,
            remaining_budget: budget,
            ..TextureApplyOutcome::default()
        };
        while let Some(action) = actions.get(index) {
            if !should_apply(action) {
                break;
            }
            if let Some(upload) = upload_source(action) {
                if !budget.try_consume_for_upload(upload) {
                    outcome.stopped_at_prefix = true;
                    outcome.remaining_budget = budget;
                    return Ok(outcome);
                }
            }
            let action_stats = match self.apply_one(gl, action) {
                Ok(stats) => stats,
                Err(error) => {
                    outcome.error = Some(error);
                    outcome.remaining_budget = budget;
                    return Ok(outcome);
                }
            };
            outcome.texture_uploads += action_stats.texture_uploads;
            outcome.texture_upload_bytes += action_stats.texture_upload_bytes;
            outcome.sampler_changes += action_stats.sampler_changes;
            index += 1;
            outcome.applied_actions = index;
            outcome.remaining_budget = budget;
        }
        Ok(outcome)
    }

    fn apply_one(
        &mut self,
        gl: &WebGlRenderingContext,
        action: &TextureAction,
    ) -> anyhow::Result<TextureDiagnostics> {
        // Upload helpers may change GL binding before failing.
        self.bound = None;
        match action {
            TextureAction::CreateAndUpload { key, upload, .. } => {
                let texture = create_texture(gl)?;
                if let Err(error) = upload_texture(gl, &texture, upload, "texture") {
                    gl.delete_texture(Some(&texture));
                    return Err(error);
                }
                self.handles.insert(*key, texture);
                self.bound = Some(*key);
                self.diagnostics.texture_uploads += 1;
                self.diagnostics.texture_upload_bytes += upload.size().rgba8_bytes();
                Ok(TextureDiagnostics {
                    texture_uploads: 1,
                    texture_upload_bytes: upload.size().rgba8_bytes(),
                    sampler_changes: 0,
                })
            }
            TextureAction::UploadExisting { key, upload, .. } => {
                let texture = self.handles.get(key).ok_or_else(|| {
                    anyhow::anyhow!("shared plan uploaded an unknown WebGL resident texture")
                })?;
                upload_texture(gl, texture, upload, "texture")?;
                self.bound = Some(*key);
                self.diagnostics.texture_uploads += 1;
                self.diagnostics.texture_upload_bytes += upload.size().rgba8_bytes();
                Ok(TextureDiagnostics {
                    texture_uploads: 1,
                    texture_upload_bytes: upload.size().rgba8_bytes(),
                    sampler_changes: 0,
                })
            }
            TextureAction::SetSampler { key, sampler, .. } => {
                let texture = self.handles.get(key).ok_or_else(|| {
                    anyhow::anyhow!("shared plan sampled an unknown WebGL resident texture")
                })?;
                apply_sampler(gl, texture, *sampler);
                self.bound = Some(*key);
                self.diagnostics.sampler_changes += 1;
                Ok(TextureDiagnostics {
                    texture_uploads: 0,
                    texture_upload_bytes: 0,
                    sampler_changes: 1,
                })
            }
            TextureAction::DeleteResident { key } => {
                if let Some(texture) = self.handles.remove(key) {
                    gl.delete_texture(Some(&texture));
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
                self.forget_all_after_context_loss();
                Ok(TextureDiagnostics::default())
            }
        }
    }
}

fn upload_source(action: &TextureAction) -> Option<&TextureUploadSource> {
    match action {
        TextureAction::CreateAndUpload { upload, .. }
        | TextureAction::UploadExisting { upload, .. } => Some(upload),
        TextureAction::SetSampler { .. }
        | TextureAction::DeleteResident { .. }
        | TextureAction::ForgetResident { .. }
        | TextureAction::ForgetAllResidents => None,
    }
}

fn create_texture(gl: &WebGlRenderingContext) -> anyhow::Result<WebGlTexture> {
    let texture = gl
        .create_texture()
        .ok_or_else(|| anyhow::anyhow!("failed to create WebGL texture"))?;
    gl.bind_texture(WebGlRenderingContext::TEXTURE_2D, Some(&texture));
    gl.pixel_storei(WebGlRenderingContext::UNPACK_ALIGNMENT, 1);
    gl.tex_parameteri(
        WebGlRenderingContext::TEXTURE_2D,
        WebGlRenderingContext::TEXTURE_WRAP_S,
        WebGlRenderingContext::CLAMP_TO_EDGE as i32,
    );
    gl.tex_parameteri(
        WebGlRenderingContext::TEXTURE_2D,
        WebGlRenderingContext::TEXTURE_WRAP_T,
        WebGlRenderingContext::CLAMP_TO_EDGE as i32,
    );
    apply_sampler_to_bound(gl, SamplerKey::new(TextureFilter::Nearest));
    Ok(texture)
}

fn upload_texture(
    gl: &WebGlRenderingContext,
    texture: &WebGlTexture,
    upload: &TextureUploadSource,
    label: &str,
) -> anyhow::Result<()> {
    let size = upload.size();
    gl.bind_texture(WebGlRenderingContext::TEXTURE_2D, Some(texture));
    gl.tex_image_2d_with_i32_and_i32_and_i32_and_format_and_type_and_opt_u8_array(
        WebGlRenderingContext::TEXTURE_2D,
        0,
        WebGlRenderingContext::RGBA as i32,
        size.width_px() as i32,
        size.height_px() as i32,
        0,
        WebGlRenderingContext::RGBA,
        WebGlRenderingContext::UNSIGNED_BYTE,
        Some(upload.pixels()),
    )
    .map_err(|error| js_error(&format!("failed to upload {label}"), error))?;
    super::upload::check_error(gl.get_error(), "texture upload")
}

fn apply_sampler(gl: &WebGlRenderingContext, texture: &WebGlTexture, sampler: SamplerKey) {
    gl.bind_texture(WebGlRenderingContext::TEXTURE_2D, Some(texture));
    apply_sampler_to_bound(gl, sampler);
}

fn apply_sampler_to_bound(gl: &WebGlRenderingContext, sampler: SamplerKey) {
    let filter = match sampler.filter() {
        TextureFilter::Nearest => WebGlRenderingContext::NEAREST,
        TextureFilter::Linear => WebGlRenderingContext::LINEAR,
    } as i32;
    gl.tex_parameteri(
        WebGlRenderingContext::TEXTURE_2D,
        WebGlRenderingContext::TEXTURE_MIN_FILTER,
        filter,
    );
    gl.tex_parameteri(
        WebGlRenderingContext::TEXTURE_2D,
        WebGlRenderingContext::TEXTURE_MAG_FILTER,
        filter,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine_gl::{TextureUploadReason, TextureUseOrdinal};
    use std::sync::Arc;

    fn upload(identity: TextureIdentity) -> TextureUploadSource {
        // Build the upload source through a real batch texture so the test uses
        // the same identity/revision normalization as the shared residency plan.
        match identity {
            TextureIdentity::GlyphAtlas { id } => {
                engine_gl::BatchTexture::GlyphAtlas(engine_core::GlyphAtlasTexture {
                    id,
                    version: 1,
                    width: 1,
                    height: 1,
                    pixels: Arc::from(vec![255, 255, 255, 255].into_boxed_slice()),
                })
                .upload_source()
            }
            TextureIdentity::BitmapFontPage { font_id, page_id } => {
                engine_gl::BatchTexture::BitmapFontPage(engine_core::BitmapFontPageTexture {
                    font_id,
                    page_id,
                    revision: 1,
                    width: 1,
                    height: 1,
                    pixels: Arc::from(vec![255, 255, 255, 255].into_boxed_slice()),
                })
                .upload_source()
            }
            TextureIdentity::Image { id } => {
                engine_gl::BatchTexture::Image(engine_core::ImageSnapshot {
                    id,
                    width: 1,
                    height: 1,
                    pixels: Arc::from(vec![255, 255, 255, 255].into_boxed_slice()),
                })
                .upload_source()
            }
            TextureIdentity::PaletteVariant { id } => engine_gl::BatchTexture::PaletteVariant {
                snapshot: engine_core::ImageSnapshot {
                    id,
                    width: 1,
                    height: 1,
                    pixels: Arc::from(vec![255, 255, 255, 255].into_boxed_slice()),
                },
                revision: 1,
            }
            .upload_source(),
        }
    }

    #[test]
    fn glyph_upload_budget_caps_only_glyph_atlases() {
        let mut budget = GlyphUploadBudget::glyph_atlas_uploads(2);
        let glyph = upload(TextureIdentity::GlyphAtlas { id: 1 });
        let bitmap = upload(TextureIdentity::BitmapFontPage {
            font_id: 2,
            page_id: 0,
        });

        assert!(budget.try_consume_for_upload(&glyph));
        assert!(budget.try_consume_for_upload(&bitmap));
        assert!(budget.try_consume_for_upload(&glyph));
        assert!(!budget.try_consume_for_upload(&glyph));
    }

    #[test]
    fn sampler_key_is_not_part_of_resident_key() {
        let key = ResidentTextureKey::new(TextureIdentity::Image { id: 7 });
        assert_eq!(
            key,
            ResidentTextureKey::new(TextureIdentity::Image { id: 7 })
        );
        assert_ne!(
            SamplerKey::new(TextureFilter::Nearest),
            SamplerKey::new(TextureFilter::Linear)
        );
    }

    #[test]
    fn texture_action_ordinals_are_prefix_ordered() {
        let key = ResidentTextureKey::new(TextureIdentity::Image { id: 1 });
        let action = TextureAction::CreateAndUpload {
            key,
            ordinal: TextureUseOrdinal::new(3),
            upload: upload(TextureIdentity::Image { id: 1 }),
            reason: TextureUploadReason::FirstUse,
        };
        assert_eq!(action.ordinal(), Some(TextureUseOrdinal::new(3)));
        assert_eq!(action.key(), Some(key));
    }
}
