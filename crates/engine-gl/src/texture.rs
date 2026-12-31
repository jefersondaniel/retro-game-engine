//! Backend-neutral texture identities and extracted texture payloads.
//!
//! These values identify and carry CPU-side texture snapshots for batch planning.
//! Host crates own the corresponding WebGL/OpenGL texture handles and translate
//! these keys into backend-native residency maps.
//!
//! A batch samples one texture, except an indexed batch (ADR 0030), which
//! samples an 8-bit index texture on unit 0 and a palette page on unit 1. Both
//! are residency uses of the same draw.
//!
//! An image's texture is RGBA8, or one byte per texel for an opaque grey
//! picture on a host with `RendererBackendCaps::grey_textures`; the shaders and
//! the batches are the same for both.
//!
//! Upload sources carry the texture's `TextureChanges`, from which
//! `region_upload_bytes` decides whether a resident can catch up by uploading
//! only changed rectangles, and `region_texels` packs a rectangle's rows for
//! hosts (ADR 0045).

use std::sync::Arc;

use engine_core::{
    BitmapFontPageTexture, GlyphAtlasTexture, ImageSnapshot, IndexTextureSnapshot,
    PalettePageTexture, ReadPixels, RenderTexture, SpriteRegionRect, TextureChanges, TexturePixels,
    PALETTE_PAGE_SIZE,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TextureIdentity {
    Image { id: u64 },
    IndexedImage { id: u64 },
    PalettePage { id: u64 },
    GlyphAtlas { id: u64 },
    BitmapFontPage { font_id: u64, page_id: u32 },
}

impl TextureIdentity {
    /// The engine texture id, for the textures engine-core places texels
    /// in: images and atlas pages, palette pages and glyph pages. Bitmap
    /// font pages never change once made.
    pub const fn engine_id(self) -> Option<u64> {
        match self {
            Self::Image { id }
            | Self::IndexedImage { id }
            | Self::PalettePage { id }
            | Self::GlyphAtlas { id } => Some(id),
            Self::BitmapFontPage { .. } => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TextureRevision {
    Static,
    Version(u64),
}

impl TextureRevision {
    /// Whether a texture at this revision has everything a draw extracted
    /// at `wanted` samples. Textures that change in place only gain texels
    /// (an atlas page gains images, a palette page rows, a glyph page
    /// letters; engine-core rebuilds draws whose texels move), so a newer
    /// version of the same size serves an older draw.
    pub fn covers(self, wanted: TextureRevision) -> bool {
        match (self, wanted) {
            (TextureRevision::Version(have), TextureRevision::Version(wanted)) => have >= wanted,
            (have, wanted) => have == wanted,
        }
    }
}

/// How texels are stored on the GPU.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TextureFormat {
    /// Four bytes per texel.
    Rgba8,
    /// One byte per texel: an indexed image's, read as `.r` in shaders, or an
    /// opaque grey picture's, read as a color. `LUMINANCE` on GLES, WebGL and
    /// compatibility GL, which gives both; `R8` on core-profile GL, where
    /// pictures are RGBA8 (`RendererBackendCaps::grey_textures`).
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

/// What one upload sends (`TextureUploadSource::texels`).
#[derive(Debug, Clone)]
pub struct UploadTexels {
    size: TextureSize,
    format: TextureFormat,
    pixels: ReadPixels,
}

impl UploadTexels {
    pub const fn size(&self) -> TextureSize {
        self.size
    }

    pub const fn format(&self) -> TextureFormat {
        self.format
    }

    pub fn bytes(&self) -> &[u8] {
        &self.pixels[..self.size.bytes(self.format) as usize]
    }
}

#[derive(Debug, Clone)]
pub struct TextureUploadSource {
    identity: TextureIdentity,
    revision: TextureRevision,
    size: TextureSize,
    format: TextureFormat,
    pixels: TexturePixels,
    changes: TextureChanges,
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
            pixels: view.pixels.to_texture_pixels(),
            changes: view.changes.clone(),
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

    /// The texels to send, made now if the game's image doesn't hold them
    /// (`TexturePixels::read_for_upload`), with the size and format to send
    /// them in. Read them once an upload, and let them go after it.
    ///
    /// Those are `size()` and `format()`, but for a grey picture that couldn't
    /// be made again. One byte per texel can't be transparent, so its texture
    /// is a single transparent RGBA8 texel, which takes no more than the
    /// picture is counted at.
    pub fn texels(&self) -> UploadTexels {
        let pixels = self.pixels.read_for_upload();
        let (size, format) = if self.pixels.is_grey() && !pixels.is_grey() {
            (TextureSize::new(1, 1), TextureFormat::Rgba8)
        } else {
            (self.size, self.format)
        };
        UploadTexels {
            size,
            format,
            pixels,
        }
    }

    /// Bytes to upload to bring a resident copy at `since` up to date by
    /// uploading only the rectangles written after it, or `None` when a
    /// whole upload is needed or cheaper: the texture keeps no log, the log
    /// no longer reaches back to `since`, or the rectangles are many or
    /// cover much of the texture (ADR 0045).
    pub fn region_upload_bytes(&self, since: TextureRevision) -> Option<u64> {
        let TextureRevision::Version(since) = since else {
            return None;
        };
        let texel = self.format.bytes_per_texel();
        let (width, height) = (self.size.width_px(), self.size.height_px());
        let mut count = 0;
        let mut bytes = 0u64;
        for rect in self.changes.since(since)? {
            if rect.x + rect.width > width || rect.y + rect.height > height {
                return None;
            }
            count += 1;
            bytes += u64::from(rect.width) * u64::from(rect.height) * texel;
        }
        (count > 0 && count <= MAX_REGIONS_PER_UPLOAD && bytes <= self.bytes() / 2).then_some(bytes)
    }

    /// The rectangles to upload for `UploadRegions` from `since`; check
    /// `region_upload_bytes` first.
    pub fn regions_since(
        &self,
        since: TextureRevision,
    ) -> impl Iterator<Item = SpriteRegionRect> + '_ {
        let since = match since {
            TextureRevision::Version(since) => Some(since),
            TextureRevision::Static => None,
        };
        since
            .and_then(|since| self.changes.since(since))
            .into_iter()
            .flatten()
    }
}

/// A region upload with more rectangles than this uploads the whole texture
/// instead: one large call beats many small ones.
const MAX_REGIONS_PER_UPLOAD: usize = 16;

/// The rows of `rect` of a `width`-texel-wide texture, packed tightly for
/// `glTexSubImage2D` (GLES2 and WebGL1 have no `UNPACK_ROW_LENGTH`). A rect
/// spanning whole rows is borrowed from `pixels`; otherwise its rows are
/// copied into `scratch`, which callers reuse across uploads.
pub fn region_texels<'a>(
    pixels: &'a [u8],
    width: u32,
    format: TextureFormat,
    rect: SpriteRegionRect,
    scratch: &'a mut Vec<u8>,
) -> &'a [u8] {
    let texel = format.bytes_per_texel() as usize;
    let stride = width as usize * texel;
    let row = rect.width as usize * texel;
    let first = rect.y as usize * stride + rect.x as usize * texel;
    if rect.x == 0 && rect.width == width {
        return &pixels[first..first + row * rect.height as usize];
    }
    scratch.clear();
    for line in 0..rect.height as usize {
        let start = first + line * stride;
        scratch.extend_from_slice(&pixels[start..start + row]);
    }
    scratch
}

/// A texture a batch samples, as residency sees it: which texture, and the
/// revision and size the batch was extracted against.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SampledTexture {
    pub(crate) identity: TextureIdentity,
    pub(crate) revision: TextureRevision,
    pub(crate) size: TextureSize,
}

impl SampledTexture {
    fn of(view: &TextureView<'_>) -> Self {
        Self {
            identity: view.identity,
            revision: view.revision,
            size: view.size,
        }
    }
}

struct TextureView<'a> {
    identity: TextureIdentity,
    revision: TextureRevision,
    size: TextureSize,
    format: TextureFormat,
    pixels: ViewPixels<'a>,
    changes: &'a TextureChanges,
}

/// A texture's texels as its snapshot has them. Only an image's may be made
/// again; the pages the renderer writes are always in memory.
#[derive(Clone, Copy)]
enum ViewPixels<'a> {
    Image(&'a TexturePixels),
    Page(&'a Arc<[u8]>),
}

impl ViewPixels<'_> {
    fn to_texture_pixels(self) -> TexturePixels {
        match self {
            Self::Image(pixels) => pixels.clone(),
            Self::Page(pixels) => pixels.clone().into(),
        }
    }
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
            Self::Image(snapshot) => {
                snapshot.pixels = snapshot.pixels.let_go(no_pixels());
                snapshot.changes = TextureChanges::none();
            }
            Self::Indexed { indices, palette } => {
                indices.indices = no_pixels().into();
                indices.changes = TextureChanges::none();
                palette.pixels = no_pixels();
                palette.changes = TextureChanges::none();
            }
            Self::GlyphAtlas(page) => {
                page.pixels = no_pixels();
                page.changes = TextureChanges::none();
            }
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

    /// What the residency plan compares of the texture on unit 0, without
    /// the upload source's clones of its pixels and change log.
    pub(crate) fn sampled(&self) -> SampledTexture {
        SampledTexture::of(&self.view())
    }

    /// As `sampled`, for an indexed batch's palette page on unit 1.
    pub(crate) fn sampled_palette(&self) -> Option<SampledTexture> {
        self.palette_view().map(|view| SampledTexture::of(&view))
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
            pixels: ViewPixels::Page(&palette.pixels),
            changes: &palette.changes,
        })
    }

    fn view(&self) -> TextureView<'_> {
        match self {
            Self::Image(snapshot) => TextureView {
                identity: TextureIdentity::Image { id: snapshot.id },
                revision: TextureRevision::Version(snapshot.revision),
                size: TextureSize::new(snapshot.width, snapshot.height),
                format: if snapshot.pixels.is_grey() {
                    TextureFormat::Index8
                } else {
                    TextureFormat::Rgba8
                },
                pixels: ViewPixels::Image(&snapshot.pixels),
                changes: &snapshot.changes,
            },
            Self::Indexed { indices, .. } => TextureView {
                identity: TextureIdentity::IndexedImage { id: indices.id },
                revision: TextureRevision::Version(indices.revision),
                size: TextureSize::new(indices.width, indices.height),
                format: TextureFormat::Index8,
                pixels: ViewPixels::Image(&indices.indices),
                changes: &indices.changes,
            },
            Self::GlyphAtlas(page) => TextureView {
                identity: TextureIdentity::GlyphAtlas { id: page.id },
                revision: TextureRevision::Version(page.version),
                size: TextureSize::new(page.width, page.height),
                format: TextureFormat::Rgba8,
                pixels: ViewPixels::Page(&page.pixels),
                changes: &page.changes,
            },
            Self::BitmapFontPage(page) => TextureView {
                identity: TextureIdentity::BitmapFontPage {
                    font_id: page.font_id,
                    page_id: page.page_id,
                },
                revision: TextureRevision::Version(page.revision),
                size: TextureSize::new(page.width, page.height),
                format: TextureFormat::Rgba8,
                pixels: ViewPixels::Page(&page.pixels),
                changes: no_changes(),
            },
        }
    }
}

/// The empty log of textures that never change.
fn no_changes() -> &'static TextureChanges {
    static NONE: TextureChanges = TextureChanges::none();
    &NONE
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
