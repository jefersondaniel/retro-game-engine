//! Shared OpenGL/GLES texture residency handle map.
//!
//! Draw textures live on unit 0, and every upload and sampler change binds
//! there too. Indexed batches (ADR 0030) also sample a palette page on
//! unit 1; binding it switches the active unit and back, so unit 0 stays the
//! active unit between calls. Index textures are one byte per texel:
//! `LUMINANCE` on GLES2, WebGL1-equivalent, and compatibility GL, and `R8`
//! on core profiles, which removed `LUMINANCE`. The shader reads `.r`, which
//! both formats fill with the index. An opaque grey picture takes the same one
//! byte per texel where that is `LUMINANCE`, which its shader reads as the
//! color (`RendererBackendCaps::grey_textures`).
//!
//! `UploadRegions` updates rectangles of an existing texture with
//! `tex_sub_image_2d` in the format it was created with, packing rows into a
//! reused scratch buffer (ADR 0045).

use engine_core::TextureFilter;
use engine_gl::{
    region_texels, DrawOrdinal, ResidentTextureKey, ResidentTextureMap, SamplerKey, TextureAction,
    TextureFormat, TextureRevision, TextureUploadSource,
};
use glow::HasContext;

pub(super) struct GlTextures {
    handles: ResidentTextureMap<glow::NativeTexture>,
    bound: Option<ResidentTextureKey>,
    bound_palette: Option<ResidentTextureKey>,
    index_format: IndexUploadFormat,
    /// Rows of a changed rectangle, packed for `tex_sub_image_2d`.
    region_scratch: Vec<u8>,
    diagnostics: TextureDiagnostics,
}

/// Internal format, format, for one-byte textures.
#[derive(Debug, Clone, Copy)]
struct IndexUploadFormat {
    internal: u32,
    format: u32,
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
    pub(super) fn new(core_profile: bool) -> Self {
        let index_format = if core_profile {
            IndexUploadFormat {
                internal: glow::R8,
                format: glow::RED,
            }
        } else {
            IndexUploadFormat {
                internal: glow::LUMINANCE,
                format: glow::LUMINANCE,
            }
        };
        Self {
            handles: ResidentTextureMap::default(),
            bound: None,
            bound_palette: None,
            index_format,
            region_scratch: Vec::new(),
            diagnostics: TextureDiagnostics::default(),
        }
    }

    pub(super) fn invalidate_binding(&mut self) {
        self.bound = None;
        self.bound_palette = None;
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
        // Only a texture with a name is ever bound, and deleting a name
        // forgets its binding, so a bound key needs no lookup.
        if self.bound == Some(key) {
            return Ok(false);
        }
        let texture = self
            .handles
            .get(&key)
            .ok_or_else(|| anyhow::anyhow!("missing resident GPU texture for draw"))?;
        unsafe { gl.bind_texture(glow::TEXTURE_2D, Some(*texture)) };
        self.bound = Some(key);
        Ok(true)
    }

    /// Bind an indexed batch's palette page on unit 1, leaving unit 0 active.
    pub(super) fn bind_palette_for_draw(
        &mut self,
        gl: &glow::Context,
        key: ResidentTextureKey,
    ) -> anyhow::Result<bool> {
        if self.bound_palette == Some(key) {
            return Ok(false);
        }
        let texture = self
            .handles
            .get(&key)
            .ok_or_else(|| anyhow::anyhow!("missing resident palette page for draw"))?;
        unsafe {
            gl.active_texture(glow::TEXTURE1);
            gl.bind_texture(glow::TEXTURE_2D, Some(*texture));
            gl.active_texture(glow::TEXTURE0);
        }
        self.bound_palette = Some(key);
        Ok(true)
    }

    pub(super) fn delete_all_with_current_context(&mut self, gl: &glow::Context) {
        for (_, texture) in self.handles.drain() {
            unsafe { gl.delete_texture(texture) };
        }
        self.bound = None;
        self.bound_palette = None;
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
                if let Err(error) = upload_texture(gl, texture, upload, self.index_format) {
                    unsafe { gl.delete_texture(texture) };
                    return Err(error);
                }
                self.handles.insert(*key, texture);
                self.bound = Some(*key);
                Ok(TextureDiagnostics {
                    texture_uploads: 1,
                    texture_upload_bytes: upload.bytes(),
                    sampler_changes: 0,
                })
            }
            TextureAction::UploadExisting { key, upload, .. } => {
                let texture = *self.handles.get(key).ok_or_else(|| {
                    anyhow::anyhow!("shared plan uploaded an unknown resident texture")
                })?;
                upload_texture(gl, texture, upload, self.index_format)?;
                self.bound = Some(*key);
                Ok(TextureDiagnostics {
                    texture_uploads: 1,
                    texture_upload_bytes: upload.bytes(),
                    sampler_changes: 0,
                })
            }
            TextureAction::UploadRegions {
                key, upload, since, ..
            } => {
                let texture = *self.handles.get(key).ok_or_else(|| {
                    anyhow::anyhow!("shared plan updated an unknown resident texture")
                })?;
                let bytes = upload_regions(
                    gl,
                    texture,
                    upload,
                    *since,
                    self.index_format,
                    &mut self.region_scratch,
                )?;
                self.bound = Some(*key);
                Ok(TextureDiagnostics {
                    texture_uploads: 1,
                    texture_upload_bytes: bytes,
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
                self.forget_binding(*key);
                Ok(TextureDiagnostics::default())
            }
            TextureAction::ForgetResident { key } => {
                self.handles.remove(key);
                self.forget_binding(*key);
                Ok(TextureDiagnostics::default())
            }
            TextureAction::ForgetAllResidents => {
                self.handles.clear();
                self.invalidate_binding();
                Ok(TextureDiagnostics::default())
            }
        }
    }
}

impl GlTextures {
    // A deleted name may be reused by the driver, so the cache must not
    // claim it is still bound.
    fn forget_binding(&mut self, key: ResidentTextureKey) {
        if self.bound == Some(key) {
            self.bound = None;
        }
        if self.bound_palette == Some(key) {
            self.bound_palette = None;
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
    index_format: IndexUploadFormat,
) -> anyhow::Result<()> {
    let size = upload.size();
    let (format, texels) = upload.texels();
    let (internal, format) = match format {
        TextureFormat::Rgba8 => (glow::RGBA, glow::RGBA),
        TextureFormat::Index8 => (index_format.internal, index_format.format),
    };
    unsafe {
        gl.bind_texture(glow::TEXTURE_2D, Some(texture));
        gl.tex_image_2d(
            glow::TEXTURE_2D,
            0,
            internal as i32,
            size.width_px() as i32,
            size.height_px() as i32,
            0,
            format,
            glow::UNSIGNED_BYTE,
            glow::PixelUnpackData::Slice(Some(&texels)),
        );
    }
    super::upload::check_error(unsafe { gl.get_error() }, "texture upload")
}

/// Upload the rectangles written since `since` into an existing texture of
/// the same size; returns the bytes sent.
fn upload_regions(
    gl: &glow::Context,
    texture: glow::NativeTexture,
    upload: &TextureUploadSource,
    since: TextureRevision,
    index_format: IndexUploadFormat,
    scratch: &mut Vec<u8>,
) -> anyhow::Result<u64> {
    let (texel_format, pixels) = upload.texels();
    let format = match texel_format {
        TextureFormat::Rgba8 => glow::RGBA,
        TextureFormat::Index8 => index_format.format,
    };
    let width = upload.size().width_px();
    let mut bytes = 0;
    unsafe { gl.bind_texture(glow::TEXTURE_2D, Some(texture)) };
    for rect in upload.regions_since(since) {
        let texels = region_texels(&pixels, width, texel_format, rect, scratch);
        bytes += texels.len() as u64;
        unsafe {
            gl.tex_sub_image_2d(
                glow::TEXTURE_2D,
                0,
                rect.x as i32,
                rect.y as i32,
                rect.width as i32,
                rect.height as i32,
                format,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(Some(texels)),
            );
        }
    }
    super::upload::check_error(unsafe { gl.get_error() }, "texture region upload")?;
    Ok(bytes)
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
