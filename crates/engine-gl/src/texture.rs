//! Backend-neutral texture identities and extracted texture payloads.
//!
//! These values identify and carry CPU-side texture snapshots for batch planning.
//! Host crates own the corresponding WebGL/OpenGL texture handles and translate
//! these keys into backend-native residency maps.
//!
//! A batch samples one texture, except an indexed batch (ADR 0030), which
//! samples an 8-bit index texture on unit 0 and a palette page on unit 1. Both
//! are residency uses of the same draw.

use std::sync::Arc;

use engine_core::{
    BitmapFontPageTexture, GlyphAtlasTexture, ImageSnapshot, IndexTextureSnapshot,
    PalettePageTexture, RenderTexture, PALETTE_PAGE_SIZE,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TextureIdentity {
    Image { id: u64 },
    IndexedImage { id: u64 },
    PalettePage { id: u64 },
    GlyphAtlas { id: u64 },
    BitmapFontPage { font_id: u64, page_id: u32 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TextureRevision {
    Static,
    Version(u64),
}

/// How texels are stored on the GPU.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TextureFormat {
    /// Four bytes per texel.
    Rgba8,
    /// One byte per texel, read as `.r` in shaders: `LUMINANCE` on GLES2,
    /// WebGL1, and compatibility GL; `R8` on core-profile GL.
    Index8,
}

impl TextureFormat {
    pub const fn bytes_per_texel(self) -> u64 {
        match self {
            Self::Rgba8 => 4,
            Self::Index8 => 1,
        }
    }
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

    pub const fn bytes(self, format: TextureFormat) -> u64 {
        (self.width_px as u64)
            .saturating_mul(self.height_px as u64)
            .saturating_mul(format.bytes_per_texel())
    }
}

#[derive(Debug, Clone)]
pub struct TextureUploadSource {
    identity: TextureIdentity,
    revision: TextureRevision,
    size: TextureSize,
    format: TextureFormat,
    pixels: Arc<[u8]>,
}

impl TextureUploadSource {
    pub fn from_batch_texture(texture: &BatchTexture) -> Self {
        Self::from_view(&texture.view())
    }

    fn from_view(view: &TextureView<'_>) -> Self {
        Self {
            identity: view.identity,
            revision: view.revision,
            size: view.size,
            format: view.format,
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

    pub const fn format(&self) -> TextureFormat {
        self.format
    }

    /// Bytes this upload sends to the GPU.
    pub const fn bytes(&self) -> u64 {
        self.size.bytes(self.format)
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
    format: TextureFormat,
    pixels: &'a Arc<[u8]>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum BatchTextureKey {
    Image {
        id: u64,
        revision: u64,
    },
    /// Index texture plus palette page; the palette row is per vertex, so
    /// draws with different rows of one page share a batch.
    Indexed {
        id: u64,
        revision: u64,
        palette_page: u64,
        palette_revision: u64,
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
    Indexed {
        indices: IndexTextureSnapshot,
        palette: PalettePageTexture,
    },
    GlyphAtlas(GlyphAtlasTexture),
    BitmapFontPage(BitmapFontPageTexture),
}

/// Shared empty pixels for textures whose snapshot was dropped.
fn no_pixels() -> Arc<[u8]> {
    static EMPTY: std::sync::OnceLock<Arc<[u8]>> = std::sync::OnceLock::new();
    EMPTY.get_or_init(|| Arc::from(Vec::new())).clone()
}

impl BatchTexture {
    /// Drop the CPU pixel snapshot, keeping identity, revision and size.
    /// Cached batches (`layer_cache.rs`) do this between frames so atlas and
    /// palette pages are not kept shared, which would make writes copy them;
    /// such a batch is drawn only while its texture is resident.
    pub fn drop_pixels(&mut self) {
        match self {
            Self::Image(snapshot) => snapshot.pixels = no_pixels(),
            Self::Indexed { indices, palette } => {
                indices.indices = no_pixels();
                palette.pixels = no_pixels();
            }
            Self::GlyphAtlas(page) => page.pixels = no_pixels(),
            Self::BitmapFontPage(page) => page.pixels = no_pixels(),
        }
    }

    pub fn key(&self) -> BatchTextureKey {
        match self {
            Self::Image(snapshot) => BatchTextureKey::Image {
                id: snapshot.id,
                revision: snapshot.revision,
            },
            Self::Indexed { indices, palette } => BatchTextureKey::Indexed {
                id: indices.id,
                revision: indices.revision,
                palette_page: palette.id,
                palette_revision: palette.revision,
            },
            Self::GlyphAtlas(page) => BatchTextureKey::GlyphAtlas {
                id: page.id,
                version: page.version,
            },
            Self::BitmapFontPage(page) => BatchTextureKey::BitmapFontPage {
                font_id: page.font_id,
                page_id: page.page_id,
                revision: page.revision,
            },
        }
    }

    /// The texture bound to unit 0.
    pub fn identity(&self) -> TextureIdentity {
        self.view().identity
    }

    pub fn revision(&self) -> TextureRevision {
        self.view().revision
    }

    pub fn size(&self) -> TextureSize {
        self.view().size
    }

    pub fn format(&self) -> TextureFormat {
        self.view().format
    }

    pub fn upload_source(&self) -> TextureUploadSource {
        TextureUploadSource::from_batch_texture(self)
    }

    /// The palette page bound to unit 1 for indexed batches.
    pub fn palette_identity(&self) -> Option<TextureIdentity> {
        self.palette_view().map(|view| view.identity)
    }

    pub fn palette_upload_source(&self) -> Option<TextureUploadSource> {
        self.palette_view()
            .map(|view| TextureUploadSource::from_view(&view))
    }

    fn palette_view(&self) -> Option<TextureView<'_>> {
        let Self::Indexed { palette, .. } = self else {
            return None;
        };
        Some(TextureView {
            identity: TextureIdentity::PalettePage { id: palette.id },
            revision: TextureRevision::Version(palette.revision),
            size: TextureSize::new(PALETTE_PAGE_SIZE, PALETTE_PAGE_SIZE),
            format: TextureFormat::Rgba8,
            pixels: &palette.pixels,
        })
    }

    fn view(&self) -> TextureView<'_> {
        match self {
            Self::Image(snapshot) => TextureView {
                identity: TextureIdentity::Image { id: snapshot.id },
                revision: TextureRevision::Version(snapshot.revision),
                size: TextureSize::new(snapshot.width, snapshot.height),
                format: TextureFormat::Rgba8,
                pixels: &snapshot.pixels,
            },
            Self::Indexed { indices, .. } => TextureView {
                identity: TextureIdentity::IndexedImage { id: indices.id },
                revision: TextureRevision::Version(indices.revision),
                size: TextureSize::new(indices.width, indices.height),
                format: TextureFormat::Index8,
                pixels: &indices.indices,
            },
            Self::GlyphAtlas(page) => TextureView {
                identity: TextureIdentity::GlyphAtlas { id: page.id },
                revision: TextureRevision::Version(page.version),
                size: TextureSize::new(page.width, page.height),
                format: TextureFormat::Rgba8,
                pixels: &page.pixels,
            },
            Self::BitmapFontPage(page) => TextureView {
                identity: TextureIdentity::BitmapFontPage {
                    font_id: page.font_id,
                    page_id: page.page_id,
                },
                revision: TextureRevision::Version(page.revision),
                size: TextureSize::new(page.width, page.height),
                format: TextureFormat::Rgba8,
                pixels: &page.pixels,
            },
        }
    }
}

pub(crate) fn batch_texture(texture: &RenderTexture) -> BatchTexture {
    match texture {
        RenderTexture::Image { snapshot, .. } => BatchTexture::Image(snapshot.clone()),
        RenderTexture::Indexed {
            indices, palette, ..
        } => BatchTexture::Indexed {
            indices: indices.clone(),
            palette: palette.clone(),
        },
        RenderTexture::GlyphAtlas { page, .. } => BatchTexture::GlyphAtlas(page.clone()),
        RenderTexture::BitmapFontPage { page, .. } => BatchTexture::BitmapFontPage(page.clone()),
    }
}

pub(crate) fn batch_texture_key(texture: &RenderTexture) -> BatchTextureKey {
    match texture {
        RenderTexture::Image { snapshot, .. } => BatchTextureKey::Image {
            id: snapshot.id,
            revision: snapshot.revision,
        },
        RenderTexture::Indexed {
            indices, palette, ..
        } => BatchTextureKey::Indexed {
            id: indices.id,
            revision: indices.revision,
            palette_page: palette.id,
            palette_revision: palette.revision,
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
        RenderTexture::Image { snapshot, .. } => TextureSize::new(snapshot.width, snapshot.height),
        RenderTexture::Indexed { indices, .. } => TextureSize::new(indices.width, indices.height),
        RenderTexture::GlyphAtlas { page, .. } => TextureSize::new(page.width, page.height),
        RenderTexture::BitmapFontPage { page, .. } => TextureSize::new(page.width, page.height),
    }
}

/// The palette row coordinate every vertex of `texture` carries; 0 for
/// textures without a palette.
pub(crate) fn palette_coordinate(texture: &RenderTexture) -> f32 {
    match texture {
        RenderTexture::Indexed { palette_row, .. } => {
            PalettePageTexture::row_coordinate(*palette_row)
        }
        _ => 0.0,
    }
}
