//! Backend-neutral texture identities and extracted texture payloads.
//!
//! These values identify and carry CPU-side texture snapshots for batch planning.
//! Host crates own the corresponding WebGL/OpenGL texture handles and translate
//! these keys into backend-native residency maps.

use std::sync::Arc;

use engine_core::{BitmapFontPageTexture, GlyphAtlasTexture, ImageSnapshot, RenderTexture};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TextureIdentity {
    Image { id: u64 },
    PaletteVariant { id: u64 },
    GlyphAtlas { id: u64 },
    BitmapFontPage { font_id: u64, page_id: u32 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TextureRevision {
    Static,
    Version(u64),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TextureSize {
    width_px: u32,
    height_px: u32,
}

impl TextureSize {
    pub const fn new(width_px: u32, height_px: u32) -> Self {
        Self {
            width_px,
            height_px,
        }
    }

    pub const fn width_px(self) -> u32 {
        self.width_px
    }

    pub const fn height_px(self) -> u32 {
        self.height_px
    }

    pub const fn rgba8_bytes(self) -> u64 {
        (self.width_px as u64)
            .saturating_mul(self.height_px as u64)
            .saturating_mul(4)
    }
}

#[derive(Debug, Clone)]
pub struct TextureUploadSource {
    identity: TextureIdentity,
    revision: TextureRevision,
    size: TextureSize,
    pixels: Arc<[u8]>,
}

impl TextureUploadSource {
    pub fn from_batch_texture(texture: &BatchTexture) -> Self {
        let view = texture.view();
        Self {
            identity: view.identity,
            revision: view.revision,
            size: view.size,
            pixels: view.pixels.clone(),
        }
    }

    pub const fn identity(&self) -> TextureIdentity {
        self.identity
    }

    pub const fn revision(&self) -> TextureRevision {
        self.revision
    }

    pub const fn size(&self) -> TextureSize {
        self.size
    }

    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }

    pub fn pixels_arc(&self) -> &Arc<[u8]> {
        &self.pixels
    }
}

struct TextureView<'a> {
    identity: TextureIdentity,
    revision: TextureRevision,
    size: TextureSize,
    pixels: &'a Arc<[u8]>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum BatchTextureKey {
    Image {
        id: u64,
    },
    PaletteVariant {
        id: u64,
        revision: u64,
    },
    GlyphAtlas {
        id: u64,
        version: u64,
    },
    BitmapFontPage {
        font_id: u64,
        page_id: u32,
        revision: u64,
    },
}

#[derive(Debug, Clone)]
pub enum BatchTexture {
    Image(ImageSnapshot),
    PaletteVariant {
        snapshot: ImageSnapshot,
        revision: u64,
    },
    GlyphAtlas(GlyphAtlasTexture),
    BitmapFontPage(BitmapFontPageTexture),
}

impl BatchTexture {
    pub fn key(&self) -> BatchTextureKey {
        let view = self.view();
        match (view.identity, view.revision) {
            (TextureIdentity::Image { id }, TextureRevision::Static) => {
                BatchTextureKey::Image { id }
            }
            (TextureIdentity::PaletteVariant { id }, TextureRevision::Version(revision)) => {
                BatchTextureKey::PaletteVariant { id, revision }
            }
            (TextureIdentity::GlyphAtlas { id }, TextureRevision::Version(version)) => {
                BatchTextureKey::GlyphAtlas { id, version }
            }
            (
                TextureIdentity::BitmapFontPage { font_id, page_id },
                TextureRevision::Version(revision),
            ) => BatchTextureKey::BitmapFontPage {
                font_id,
                page_id,
                revision,
            },
            _ => unreachable!("texture identity/revision pair should be normalized"),
        }
    }

    pub fn identity(&self) -> TextureIdentity {
        self.view().identity
    }

    pub fn revision(&self) -> TextureRevision {
        self.view().revision
    }

    pub fn size(&self) -> TextureSize {
        self.view().size
    }

    pub fn upload_source(&self) -> TextureUploadSource {
        TextureUploadSource::from_batch_texture(self)
    }

    fn view(&self) -> TextureView<'_> {
        match self {
            Self::Image(snapshot) => TextureView {
                identity: TextureIdentity::Image { id: snapshot.id },
                revision: TextureRevision::Static,
                size: TextureSize::new(snapshot.width, snapshot.height),
                pixels: &snapshot.pixels,
            },
            Self::PaletteVariant { snapshot, revision } => TextureView {
                identity: TextureIdentity::PaletteVariant { id: snapshot.id },
                revision: TextureRevision::Version(*revision),
                size: TextureSize::new(snapshot.width, snapshot.height),
                pixels: &snapshot.pixels,
            },
            Self::GlyphAtlas(page) => TextureView {
                identity: TextureIdentity::GlyphAtlas { id: page.id },
                revision: TextureRevision::Version(page.version),
                size: TextureSize::new(page.width, page.height),
                pixels: &page.pixels,
            },
            Self::BitmapFontPage(page) => TextureView {
                identity: TextureIdentity::BitmapFontPage {
                    font_id: page.font_id,
                    page_id: page.page_id,
                },
                revision: TextureRevision::Version(page.revision),
                size: TextureSize::new(page.width, page.height),
                pixels: &page.pixels,
            },
        }
    }
}

pub(crate) fn batch_texture(texture: &RenderTexture) -> BatchTexture {
    match texture {
        RenderTexture::Image { snapshot, .. } => BatchTexture::Image(snapshot.clone()),
        RenderTexture::PaletteVariant {
            snapshot, revision, ..
        } => BatchTexture::PaletteVariant {
            snapshot: snapshot.clone(),
            revision: *revision,
        },
        RenderTexture::GlyphAtlas { page, .. } => BatchTexture::GlyphAtlas(page.clone()),
        RenderTexture::BitmapFontPage { page, .. } => BatchTexture::BitmapFontPage(page.clone()),
    }
}

pub(crate) fn batch_texture_key(texture: &RenderTexture) -> BatchTextureKey {
    match texture {
        RenderTexture::Image { snapshot, .. } => BatchTextureKey::Image { id: snapshot.id },
        RenderTexture::PaletteVariant {
            snapshot, revision, ..
        } => BatchTextureKey::PaletteVariant {
            id: snapshot.id,
            revision: *revision,
        },
        RenderTexture::GlyphAtlas { page, .. } => BatchTextureKey::GlyphAtlas {
            id: page.id,
            version: page.version,
        },
        RenderTexture::BitmapFontPage { page, .. } => BatchTextureKey::BitmapFontPage {
            font_id: page.font_id,
            page_id: page.page_id,
            revision: page.revision,
        },
    }
}

pub(crate) fn texture_size(texture: &RenderTexture) -> TextureSize {
    match texture {
        RenderTexture::Image { snapshot, .. } | RenderTexture::PaletteVariant { snapshot, .. } => {
            TextureSize::new(snapshot.width, snapshot.height)
        }
        RenderTexture::GlyphAtlas { page, .. } => TextureSize::new(page.width, page.height),
        RenderTexture::BitmapFontPage { page, .. } => TextureSize::new(page.width, page.height),
    }
}
