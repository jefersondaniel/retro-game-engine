//! WebGL texture residency and upload policy.
//!
//! `BrowserGl` owns frame orchestration and draw calls; this module owns the
//! backend-native texture caches behind extracted batch textures. Keep upload,
//! revision, pruning, and reset-cache behavior here so bitmap font pages follow
//! the same residency rules as images, palette variants, and glyph atlases.

use std::collections::{HashMap, HashSet};

use engine_core::TextureFilter;
use engine_gl::BatchTexture;
use web_sys::{WebGlRenderingContext, WebGlTexture};

use crate::browser::js_error;

#[derive(Default)]
pub(super) struct LiveTextures {
    images: HashSet<(ResidencyTextureKey, TextureFilter)>,
    glyphs: HashSet<(u64, TextureFilter)>,
}

impl LiveTextures {
    pub(super) fn mark(&mut self, texture: &BatchTexture, filter: TextureFilter) {
        match texture {
            BatchTexture::Image(_) | BatchTexture::PaletteVariant { .. } => {
                self.images.insert((residency_texture_key(texture), filter));
            }
            BatchTexture::GlyphAtlas(page) => {
                self.glyphs.insert((page.id, filter));
            }
            BatchTexture::BitmapFontPage(_) => {
                self.images.insert((residency_texture_key(texture), filter));
            }
        }
    }
}

#[derive(Default)]
pub(super) struct TextureCache {
    image_textures: HashMap<(ResidencyTextureKey, TextureFilter), VersionedTexture>,
    glyph_textures: HashMap<(u64, TextureFilter), GlyphTexture>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum ResidencyTextureKey {
    Image { id: u64 },
    PaletteVariant { id: u64 },
    BitmapFontPage { font_id: u64, page_id: u32 },
}

struct GlyphTexture {
    version: u64,
    texture: WebGlTexture,
}

struct VersionedTexture {
    version: Option<u64>,
    texture: WebGlTexture,
}

impl TextureCache {
    pub(super) fn ensure_batch_texture(
        &mut self,
        gl: &WebGlRenderingContext,
        texture: &BatchTexture,
        filter: TextureFilter,
        glyph_uploads_remaining: &mut u16,
    ) -> anyhow::Result<(Option<WebGlTexture>, bool)> {
        match texture {
            BatchTexture::Image(snapshot) => {
                let key = (residency_texture_key(texture), filter);
                let mut uploaded = false;
                if !self.image_textures.contains_key(&key) {
                    let web_texture = create_texture(gl, filter)?;
                    upload_texture(
                        gl,
                        &web_texture,
                        snapshot.width,
                        snapshot.height,
                        snapshot.pixels.as_ref(),
                        "sprite texture",
                    )?;
                    self.image_textures.insert(
                        key.clone(),
                        VersionedTexture {
                            version: None,
                            texture: web_texture,
                        },
                    );
                    uploaded = true;
                }
                self.image_textures
                    .get(&key)
                    .map(|entry| entry.texture.clone())
                    .map(|texture| (Some(texture), uploaded))
                    .ok_or_else(|| anyhow::anyhow!("image texture cache insert failed"))
            }
            BatchTexture::PaletteVariant { snapshot, revision } => self
                .ensure_versioned_image_texture(
                    gl,
                    (residency_texture_key(texture), filter),
                    Some(*revision),
                    filter,
                    snapshot.width,
                    snapshot.height,
                    snapshot.pixels.as_ref(),
                    "palette variant texture",
                    "palette texture cache insert failed",
                ),
            BatchTexture::GlyphAtlas(page) => {
                let key = (page.id, filter);
                let needs_upload = self
                    .glyph_textures
                    .get(&key)
                    .map(|cached| cached.version != page.version)
                    .unwrap_or(true);
                if needs_upload {
                    if !consume_glyph_upload_budget(glyph_uploads_remaining) {
                        return Ok((None, false));
                    }
                    let texture = if let Some(cached) = self.glyph_textures.get(&key) {
                        cached.texture.clone()
                    } else {
                        create_texture(gl, filter)?
                    };
                    upload_texture(
                        gl,
                        &texture,
                        page.width,
                        page.height,
                        page.pixels.as_ref(),
                        "glyph atlas texture",
                    )?;
                    self.glyph_textures.insert(
                        key,
                        GlyphTexture {
                            version: page.version,
                            texture,
                        },
                    );
                }
                self.glyph_textures
                    .get(&key)
                    .map(|cached| cached.texture.clone())
                    .map(|texture| (Some(texture), needs_upload))
                    .ok_or_else(|| anyhow::anyhow!("glyph texture cache insert failed"))
            }
            BatchTexture::BitmapFontPage(page) => self.ensure_versioned_image_texture(
                gl,
                (residency_texture_key(texture), filter),
                Some(page.revision),
                filter,
                page.width,
                page.height,
                page.pixels.as_ref(),
                "bitmap font page texture",
                "bitmap font texture cache insert failed",
            ),
        }
    }

    pub(super) fn prune(&mut self, gl: &WebGlRenderingContext, live: &LiveTextures) {
        self.image_textures.retain(|key, cached| {
            if live.images.contains(key) {
                true
            } else {
                gl.delete_texture(Some(&cached.texture));
                false
            }
        });
        self.glyph_textures.retain(|key, cached| {
            if live.glyphs.contains(key) {
                true
            } else {
                gl.delete_texture(Some(&cached.texture));
                false
            }
        });
    }

    pub(super) fn clear(&mut self, gl: &WebGlRenderingContext) {
        for (_, cached) in self.image_textures.drain() {
            gl.delete_texture(Some(&cached.texture));
        }
        for (_, cached) in self.glyph_textures.drain() {
            gl.delete_texture(Some(&cached.texture));
        }
    }

    fn ensure_versioned_image_texture(
        &mut self,
        gl: &WebGlRenderingContext,
        key: (ResidencyTextureKey, TextureFilter),
        version: Option<u64>,
        filter: TextureFilter,
        width: u32,
        height: u32,
        pixels: &[u8],
        label: &str,
        insert_error: &str,
    ) -> anyhow::Result<(Option<WebGlTexture>, bool)> {
        let needs_upload = self
            .image_textures
            .get(&key)
            .map(|entry| needs_versioned_upload(entry.version, version))
            .unwrap_or(true);
        if needs_upload {
            let texture = if let Some(entry) = self.image_textures.get(&key) {
                entry.texture.clone()
            } else {
                create_texture(gl, filter)?
            };
            upload_texture(gl, &texture, width, height, pixels, label)?;
            self.image_textures
                .insert(key.clone(), VersionedTexture { version, texture });
        }
        self.image_textures
            .get(&key)
            .map(|entry| entry.texture.clone())
            .map(|texture| (Some(texture), needs_upload))
            .ok_or_else(|| anyhow::anyhow!(insert_error.to_string()))
    }
}

fn residency_texture_key(texture: &BatchTexture) -> ResidencyTextureKey {
    match texture {
        BatchTexture::Image(snapshot) => ResidencyTextureKey::Image { id: snapshot.id },
        BatchTexture::PaletteVariant { snapshot, .. } => {
            ResidencyTextureKey::PaletteVariant { id: snapshot.id }
        }
        BatchTexture::GlyphAtlas(_) => unreachable!("glyph atlases use their own residency map"),
        BatchTexture::BitmapFontPage(page) => ResidencyTextureKey::BitmapFontPage {
            font_id: page.font_id,
            page_id: page.page_id,
        },
    }
}

fn needs_versioned_upload(cached: Option<u64>, source: Option<u64>) -> bool {
    cached != source
}

fn consume_glyph_upload_budget(remaining: &mut u16) -> bool {
    if *remaining == 0 {
        false
    } else {
        *remaining -= 1;
        true
    }
}

fn create_texture(
    gl: &WebGlRenderingContext,
    filter: TextureFilter,
) -> anyhow::Result<WebGlTexture> {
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
    let filter = match filter {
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
    Ok(texture)
}

fn upload_texture(
    gl: &WebGlRenderingContext,
    texture: &WebGlTexture,
    width: u32,
    height: u32,
    pixels: &[u8],
    label: &str,
) -> anyhow::Result<()> {
    gl.bind_texture(WebGlRenderingContext::TEXTURE_2D, Some(texture));
    gl.tex_image_2d_with_i32_and_i32_and_i32_and_format_and_type_and_opt_u8_array(
        WebGlRenderingContext::TEXTURE_2D,
        0,
        WebGlRenderingContext::RGBA as i32,
        width as i32,
        height as i32,
        0,
        WebGlRenderingContext::RGBA,
        WebGlRenderingContext::UNSIGNED_BYTE,
        Some(pixels),
    )
    .map_err(|error| js_error(&format!("failed to upload {label}"), error))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::sync::Arc;

    use engine_core::{BitmapFontPageTexture, ImageSnapshot};

    #[test]
    fn versioned_upload_decision_tracks_revisions() {
        assert!(!needs_versioned_upload(Some(1), Some(1)));
        assert!(needs_versioned_upload(None, Some(1)));
        assert!(needs_versioned_upload(Some(1), Some(2)));
        assert!(!needs_versioned_upload(None, None));
    }

    #[test]
    fn glyph_upload_budget_allows_only_two_pages() {
        let mut remaining = 2;
        assert!(consume_glyph_upload_budget(&mut remaining));
        assert!(consume_glyph_upload_budget(&mut remaining));
        assert!(!consume_glyph_upload_budget(&mut remaining));
        assert_eq!(remaining, 0);
    }

    #[test]
    fn palette_revision_does_not_change_residency_key() {
        let snapshot = ImageSnapshot {
            id: 42,
            width: 2,
            height: 2,
            pixels: Arc::from(vec![255; 16].into_boxed_slice()),
        };
        let first = BatchTexture::PaletteVariant {
            snapshot: snapshot.clone(),
            revision: 1,
        };
        let second = BatchTexture::PaletteVariant {
            snapshot,
            revision: 2,
        };

        assert_eq!(
            residency_texture_key(&first),
            residency_texture_key(&second)
        );
    }

    #[test]
    fn bitmap_font_revision_does_not_change_residency_key() {
        let first = BatchTexture::BitmapFontPage(BitmapFontPageTexture {
            font_id: 7,
            page_id: 3,
            revision: 1,
            width: 2,
            height: 2,
            pixels: Arc::from(vec![255; 16].into_boxed_slice()),
        });
        let second = BatchTexture::BitmapFontPage(BitmapFontPageTexture {
            font_id: 7,
            page_id: 3,
            revision: 2,
            width: 2,
            height: 2,
            pixels: Arc::from(vec![255; 16].into_boxed_slice()),
        });

        assert_eq!(
            residency_texture_key(&first),
            residency_texture_key(&second)
        );
    }
}
