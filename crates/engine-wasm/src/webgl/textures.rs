//! WebGL texture-handle map driven by shared residency actions.
//!
//! The shared `engine-gl` residency planner owns identity, revision, sampler,
//! grace-window, delete, and forget decisions. This module keeps only wasm-local
//! `ResidentTextureKey -> WebGlTexture` handles and applies ordered
//! `TextureAction`s. Upload pacing is decided by the shared plan's per-frame
//! budget (ADR 0020); this module applies whatever the plan contains.
//!
//! Draw textures, uploads, and sampler changes use unit 0. Indexed batches
//! (ADR 0030) also sample a palette page on unit 1; binding it switches the
//! active unit and back. Index textures upload as one-byte `LUMINANCE`, the
//! WebGL1 single-channel format; the shader reads `.r`.
//!
//! `UploadRegions` updates rectangles of an existing texture with
//! `texSubImage2D`, packing rows into a reused scratch buffer (ADR 0045).
//!
//! Only a whole upload, which allocates the texture's storage, asks
//! `getError`, since the call waits for the GPU process (`upload.rs`, ADR
//! 0082). An error an earlier, unchecked call left is kept for the runtime to
//! report, and the texture with it.

use engine_core::TextureFilter;
use engine_gl::{
    region_texels, DrawOrdinal, ResidentTextureKey, ResidentTextureMap, SamplerKey, TextureAction,
    TextureFormat, TextureRevision, TextureUploadSource,
};
use web_sys::{WebGlRenderingContext, WebGlTexture};

use super::upload::{check_allocation, AllocationCheck, GlErrorCode};
use crate::browser::js_error;

#[derive(Default)]
pub(super) struct WebGlTextures {
    handles: ResidentTextureMap<WebGlTexture>,
    bound: Option<ResidentTextureKey>,
    bound_palette: Option<ResidentTextureKey>,
    /// Rows of a changed rectangle, packed for `texSubImage2D`.
    region_scratch: Vec<u8>,
    diagnostics: TextureDiagnostics,
    /// The last error an allocation check found that an earlier, unchecked
    /// call had left, until the runtime takes it to report.
    earlier_error: Option<GlErrorCode>,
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

impl WebGlTextures {
    pub(super) fn apply_actions_until_ordinal(
        &mut self,
        gl: &WebGlRenderingContext,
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
        gl: &WebGlRenderingContext,
        actions: &[TextureAction],
        start: usize,
    ) -> anyhow::Result<TextureApplyOutcome> {
        self.apply_actions_while(gl, actions, start, |_| true)
    }

    pub(super) fn bind_for_draw(
        &mut self,
        gl: &WebGlRenderingContext,
        key: ResidentTextureKey,
    ) -> anyhow::Result<bool> {
        // Only a texture with a name is ever bound, and deleting a name
        // forgets its binding, so a bound key needs no lookup.
        if self.bound == Some(key) {
            return Ok(false);
        }
        let texture = self
            .handles
            .get(&key)
            .ok_or_else(|| anyhow::anyhow!("missing resident WebGL texture for draw"))?;
        gl.bind_texture(WebGlRenderingContext::TEXTURE_2D, Some(texture));
        self.bound = Some(key);
        Ok(true)
    }

    /// Bind an indexed batch's palette page on unit 1, leaving unit 0 active.
    pub(super) fn bind_palette_for_draw(
        &mut self,
        gl: &WebGlRenderingContext,
        key: ResidentTextureKey,
    ) -> anyhow::Result<bool> {
        if self.bound_palette == Some(key) {
            return Ok(false);
        }
        let texture = self
            .handles
            .get(&key)
            .ok_or_else(|| anyhow::anyhow!("missing resident WebGL palette page for draw"))?;
        gl.active_texture(WebGlRenderingContext::TEXTURE1);
        gl.bind_texture(WebGlRenderingContext::TEXTURE_2D, Some(texture));
        gl.active_texture(WebGlRenderingContext::TEXTURE0);
        self.bound_palette = Some(key);
        Ok(true)
    }

    /// Forget which textures are bound, after another pass bound its own.
    pub(super) fn invalidate_binding(&mut self) {
        self.bound = None;
        self.bound_palette = None;
    }

    pub(super) fn forget_all_after_context_loss(&mut self) {
        self.handles.clear();
        self.bound = None;
        self.bound_palette = None;
    }

    pub(super) fn delete_all_with_current_context(&mut self, gl: &WebGlRenderingContext) {
        for (_, texture) in self.handles.drain() {
            gl.delete_texture(Some(&texture));
        }
        self.bound = None;
        self.bound_palette = None;
    }

    // A deleted name may be reused, so the cache must not claim it is bound.
    fn forget_binding(&mut self, key: ResidentTextureKey) {
        if self.bound == Some(key) {
            self.bound = None;
        }
        if self.bound_palette == Some(key) {
            self.bound_palette = None;
        }
    }

    pub(super) fn len(&self) -> usize {
        self.handles.len()
    }

    pub(super) fn reset_frame_diagnostics(&mut self) {
        self.diagnostics = TextureDiagnostics::default();
    }

    /// The error an allocation check found left by an earlier call, if any
    /// since the last time this was asked.
    pub(super) fn take_earlier_error(&mut self) -> Option<GlErrorCode> {
        self.earlier_error.take()
    }

    /// Keep an error an earlier call left, for the runtime to report.
    fn note_earlier_error(&mut self, earlier: Option<GlErrorCode>) {
        if earlier.is_some() {
            self.earlier_error = earlier;
        }
    }

    fn apply_actions_while(
        &mut self,
        gl: &WebGlRenderingContext,
        actions: &[TextureAction],
        start: usize,
        should_apply: impl Fn(&TextureAction) -> bool,
    ) -> anyhow::Result<TextureApplyOutcome> {
        let mut index = start;
        let mut outcome = TextureApplyOutcome {
            applied_actions: start,
            ..TextureApplyOutcome::default()
        };
        while let Some(action) = actions.get(index) {
            if !should_apply(action) {
                break;
            }
            let action_stats = match self.apply_one(gl, action) {
                Ok(stats) => stats,
                Err(error) => {
                    outcome.error = Some(error);
                    return Ok(outcome);
                }
            };
            outcome.texture_uploads += action_stats.texture_uploads;
            outcome.texture_upload_bytes += action_stats.texture_upload_bytes;
            outcome.sampler_changes += action_stats.sampler_changes;
            index += 1;
            outcome.applied_actions = index;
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
                match upload_texture(gl, &texture, upload) {
                    Ok(earlier) => self.note_earlier_error(earlier),
                    Err(error) => {
                        gl.delete_texture(Some(&texture));
                        return Err(error);
                    }
                }
                self.handles.insert(*key, texture);
                self.bound = Some(*key);
                self.diagnostics.texture_uploads += 1;
                self.diagnostics.texture_upload_bytes += upload.bytes();
                Ok(TextureDiagnostics {
                    texture_uploads: 1,
                    texture_upload_bytes: upload.bytes(),
                    sampler_changes: 0,
                })
            }
            TextureAction::UploadExisting { key, upload, .. } => {
                let texture = self.handles.get(key).ok_or_else(|| {
                    anyhow::anyhow!("shared plan uploaded an unknown WebGL resident texture")
                })?;
                let earlier = upload_texture(gl, texture, upload)?;
                self.note_earlier_error(earlier);
                self.bound = Some(*key);
                self.diagnostics.texture_uploads += 1;
                self.diagnostics.texture_upload_bytes += upload.bytes();
                Ok(TextureDiagnostics {
                    texture_uploads: 1,
                    texture_upload_bytes: upload.bytes(),
                    sampler_changes: 0,
                })
            }
            TextureAction::UploadRegions {
                key, upload, since, ..
            } => {
                let texture = self.handles.get(key).ok_or_else(|| {
                    anyhow::anyhow!("shared plan updated an unknown WebGL resident texture")
                })?;
                let bytes = upload_regions(gl, texture, upload, *since, &mut self.region_scratch)?;
                self.bound = Some(*key);
                self.diagnostics.texture_uploads += 1;
                self.diagnostics.texture_upload_bytes += bytes;
                Ok(TextureDiagnostics {
                    texture_uploads: 1,
                    texture_upload_bytes: bytes,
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
                self.forget_binding(*key);
                Ok(TextureDiagnostics::default())
            }
            TextureAction::ForgetResident { key } => {
                self.handles.remove(key);
                self.forget_binding(*key);
                Ok(TextureDiagnostics::default())
            }
            TextureAction::ForgetAllResidents => {
                self.forget_all_after_context_loss();
                Ok(TextureDiagnostics::default())
            }
        }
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

/// Allocate the texture's storage and fill it. Returns the error an earlier,
/// unchecked call left, when the check found one that isn't this
/// allocation's (`upload.rs`).
fn upload_texture(
    gl: &WebGlRenderingContext,
    texture: &WebGlTexture,
    upload: &TextureUploadSource,
) -> anyhow::Result<Option<GlErrorCode>> {
    let size = upload.size();
    let (format, texels) = upload.texels();
    let format = match format {
        TextureFormat::Rgba8 => WebGlRenderingContext::RGBA,
        TextureFormat::Index8 => WebGlRenderingContext::LUMINANCE,
    };
    gl.bind_texture(WebGlRenderingContext::TEXTURE_2D, Some(texture));
    gl.tex_image_2d_with_i32_and_i32_and_i32_and_format_and_type_and_opt_u8_array(
        WebGlRenderingContext::TEXTURE_2D,
        0,
        format as i32,
        size.width_px() as i32,
        size.height_px() as i32,
        0,
        format,
        WebGlRenderingContext::UNSIGNED_BYTE,
        Some(&texels),
    )
    .map_err(|error| js_error("failed to upload texture", error))?;
    // The one check the web host makes: storage is allocated here.
    match check_allocation(|| gl.get_error()) {
        AllocationCheck::Allocated => Ok(None),
        AllocationCheck::AllocatedAfterEarlierError(earlier) => Ok(Some(earlier)),
        AllocationCheck::Failed(error) => {
            anyhow::bail!("texture upload failed with GL error {error}")
        }
    }
}

/// Upload the rectangles written since `since` into an existing texture of
/// the same size; returns the bytes sent. Not checked with `getError`: the
/// storage exists, and a failure only leaves texels stale (`upload.rs`).
fn upload_regions(
    gl: &WebGlRenderingContext,
    texture: &WebGlTexture,
    upload: &TextureUploadSource,
    since: TextureRevision,
    scratch: &mut Vec<u8>,
) -> anyhow::Result<u64> {
    let (texel_format, pixels) = upload.texels();
    let format = match texel_format {
        TextureFormat::Rgba8 => WebGlRenderingContext::RGBA,
        TextureFormat::Index8 => WebGlRenderingContext::LUMINANCE,
    };
    let width = upload.size().width_px();
    let mut bytes = 0;
    gl.bind_texture(WebGlRenderingContext::TEXTURE_2D, Some(texture));
    for rect in upload.regions_since(since) {
        let texels = region_texels(&pixels, width, texel_format, rect, scratch);
        bytes += texels.len() as u64;
        gl.tex_sub_image_2d_with_i32_and_i32_and_u32_and_type_and_opt_u8_array(
            WebGlRenderingContext::TEXTURE_2D,
            0,
            rect.x as i32,
            rect.y as i32,
            rect.width as i32,
            rect.height as i32,
            format,
            WebGlRenderingContext::UNSIGNED_BYTE,
            Some(texels),
        )
        .map_err(|error| js_error("failed to upload texture region", error))?;
    }
    Ok(bytes)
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
    use engine_gl::{TextureIdentity, TextureUploadReason, TextureUseOrdinal};
    use std::sync::Arc;

    fn upload(identity: TextureIdentity) -> TextureUploadSource {
        // Build the upload source through a real batch texture so the test uses
        // the same identity/revision normalization as the shared residency plan.
        match identity {
            TextureIdentity::GlyphAtlas { id } => {
                engine_gl::BatchTexture::GlyphAtlas(engine_core::GlyphAtlasTexture {
                    changes: Default::default(),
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
                    changes: Default::default(),
                    id,
                    revision: 0,
                    width: 1,
                    height: 1,
                    pixels: vec![255, 255, 255, 255].into(),
                })
                .upload_source()
            }
            TextureIdentity::IndexedImage { id } => indexed(id, 1).upload_source(),
            TextureIdentity::PalettePage { id } => indexed(1, id)
                .palette_upload_source()
                .expect("indexed textures carry a palette page"),
        }
    }

    fn indexed(id: u64, page: u64) -> engine_gl::BatchTexture {
        engine_gl::BatchTexture::Indexed {
            indices: engine_core::IndexTextureSnapshot {
                changes: Default::default(),
                id,
                revision: 0,
                width: 1,
                height: 1,
                indices: vec![1].into(),
            },
            palette: engine_core::PalettePageTexture {
                changes: Default::default(),
                id: page,
                revision: 1,
                pixels: Arc::from(vec![0; 256 * 256 * 4].into_boxed_slice()),
                solid_rows: Default::default(),
            },
        }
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
