//! WebGL texture residency and upload policy.
//!
//! `BrowserGl` owns frame orchestration and draw calls; this module owns the
//! backend-native texture caches behind extracted batch textures. Keep upload,
//! revision, pruning, and reset-cache behavior here so bitmap font pages follow
//! the same residency rules as images, palette variants, and glyph atlases.

use std::collections::{HashMap, HashSet};

use engine_core::TextureFilter;
use engine_gl::{BatchTexture, BatchTextureKey};
use web_sys::{WebGlRenderingContext, WebGlTexture};

use crate::browser::js_error;

#[derive(Default)]
pub(super) struct LiveTextures {
    images: HashSet<(BatchTextureKey, TextureFilter)>,
    glyphs: HashSet<(u64, TextureFilter)>,
}

impl LiveTextures {
    pub(super) fn mark(&mut self, texture: &BatchTexture, filter: TextureFilter) {
        match texture {
            BatchTexture::Image(_) | BatchTexture::PaletteVariant { .. } => {
                self.images.insert((texture.key(), filter));
            }
            BatchTexture::GlyphAtlas(page) => {
                self.glyphs.insert((page.id, filter));
            }
            BatchTexture::BitmapFontPage(_) => {
                self.images.insert((texture.key(), filter));
            }
        }
    }
}

#[derive(Default)]
pub(super) struct TextureCache {
    image_textures: HashMap<(BatchTextureKey, TextureFilter), VersionedTexture>,
    glyph_textures: HashMap<(u64, TextureFilter), GlyphTexture>,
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
                let key = (texture.key(), filter);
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
            BatchTexture::PaletteVariant { snapshot, version } => self
                .ensure_versioned_image_texture(
                    gl,
                    (texture.key(), filter),
                    Some(*version),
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
                (texture.key(), filter),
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
        key: (BatchTextureKey, TextureFilter),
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
}
