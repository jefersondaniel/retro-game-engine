//! Indexed image and palette-variant renderer resources.
//!
//! Indexed images store source palette indices and are not drawable by
//! themselves. A `PaletteVariant` pairs one indexed source with one palette and
//! mask policy, held as a row of the renderer's palette pages
//! (`palette_rows.rs`); hosts draw it with a palette lookup on the GPU (ADR
//! 0030), so nothing here converts pixels to RGBA. This module stays pure
//! Rust; backend texture objects live in host crates.
//!
//! A caller hands an image's indices over owned (`IndexedImageData`) or lends
//! them (`IndexedImageView`), and may give their largest index so creation
//! need not read every pixel (ADR 0091). The renderer copies the indices
//! either way: into an atlas page or into the image's own `Arc<[u8]>`.

use std::fmt;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use crate::resources::{OwnedIndex, ResourceOwnerId, StoreHandle};
use crate::{Color, Result};

use super::atlas_pages::AtlasSlot;
use super::Atlas;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct IndexedImage {
    owned: OwnedIndex,
}

impl IndexedImage {
    pub fn debug_id(self) -> u64 {
        self.owned.index().to_bits()
    }

    pub(crate) fn owner(self) -> ResourceOwnerId {
        self.owned.owner()
    }
}

impl fmt::Debug for IndexedImage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("IndexedImage")
            .field("owner", &self.owner().debug_fingerprint())
            .field("debug_id", &self.debug_id())
            .finish_non_exhaustive()
    }
}

impl StoreHandle for IndexedImage {
    fn from_owned_index(owned: OwnedIndex) -> Self {
        Self { owned }
    }

    fn owned_index(self) -> OwnedIndex {
        self.owned
    }
}

/// An indexed image's size and palette indices, one byte per pixel, row by
/// row, owned. To create many indexed images from one buffer the caller
/// keeps, use `IndexedImageView`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexedImageData {
    width: u32,
    height: u32,
    indices: Vec<u8>,
    /// The largest index, if the caller gave it (`with_largest_index`).
    largest_index: Option<u8>,
}

impl IndexedImageData {
    pub fn new(width: u32, height: u32, indices: Vec<u8>) -> Result<Self> {
        check_indexed_buffer(width, height, indices.len())?;
        Ok(Self {
            width,
            height,
            indices,
            largest_index: None,
        })
    }

    /// The same image, with the largest index any of its pixels holds given
    /// by a caller that knows it, so the renderer doesn't read every pixel to
    /// find it. What a wrong value does is in
    /// `IndexedImageView::with_largest_index`.
    pub fn with_largest_index(mut self, largest_index: u8) -> Self {
        self.largest_index = Some(largest_index);
        self
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    pub fn indices(&self) -> &[u8] {
        &self.indices
    }

    /// A copy no wider or taller than `max_side`, keeping the aspect ratio.
    ///
    /// Palette indices cannot be averaged, so each new pixel copies the
    /// original pixel at its center (like `ShrinkFilter::Nearest`). An image
    /// that already fits is returned unchanged. The engine never shrinks
    /// images by itself. A largest index given with `with_largest_index`
    /// stays: the copy's pixels are some of the original's.
    pub fn shrunk_to_fit(&self, max_side: u32) -> Result<Self> {
        if max_side == 0 {
            anyhow::bail!("cannot shrink an image to fit a maximum side of 0");
        }
        let size = (self.width, self.height);
        let target = crate::image::shrink::fitted_size(size.0, size.1, max_side);
        if target == size {
            return Ok(self.clone());
        }
        let indices = crate::image::shrink::nearest(&self.indices, 1, size, target);
        Ok(Self {
            largest_index: self.largest_index,
            ..Self::new(target.0, target.1, indices)?
        })
    }

    /// The image as a view, which every way of creating one goes through.
    pub(crate) fn view(&self) -> IndexedImageView<'_> {
        IndexedImageView {
            width: self.width,
            height: self.height,
            indices: &self.indices,
            largest_index: self.largest_index,
        }
    }
}

/// An indexed image's size and palette indices in a buffer the caller keeps,
/// for a caller that makes many indexed images in a row, such as one that
/// decodes its own image format. `IndexedImageData` owns its indices, so each
/// image needs a buffer of its own; with a view, the caller decodes every
/// image into one buffer it reuses. `Renderer::create_indexed_image_from_view`
/// and the atlas calls taking a view copy the indices, into a page of the
/// atlas or a texture of the image's own, before they return, so the buffer
/// is the caller's again as soon as the call ends. They create the same
/// image as their `IndexedImageData` forms.
///
/// The indices are one byte per pixel, row by row, `width * height` of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IndexedImageView<'a> {
    width: u32,
    height: u32,
    indices: &'a [u8],
    largest_index: Option<u8>,
}

impl<'a> IndexedImageView<'a> {
    /// A view of `indices` as a `width` x `height` image, checked as
    /// `IndexedImageData::new` checks its buffer.
    pub fn new(width: u32, height: u32, indices: &'a [u8]) -> Result<Self> {
        check_indexed_buffer(width, height, indices.len())?;
        Ok(Self {
            width,
            height,
            indices,
            largest_index: None,
        })
    }

    /// The same view, with the largest index any of its pixels holds given
    /// by a caller that knows it, such as a decoder that wrote every pixel.
    /// Without it the renderer reads every pixel to find it when the image is
    /// created.
    ///
    /// The largest index is what `Renderer::palette_variant` and
    /// `update_palette_variant` check a palette against: it must have more
    /// colors than the largest index, except that any palette goes with an
    /// image whose largest index is 0 under `MaskPolicy::Index0Transparent`.
    /// Nothing else reads it. So a wrong value does this:
    ///
    /// - **Too high:** the check is stricter. A palette that has a color for
    ///   every index the image holds may be refused; nothing else changes.
    /// - **Too low:** a palette too short for some pixels may be accepted.
    ///   Those pixels draw as transparent black, which every palette row
    ///   holds past its palette's end. Nothing reads outside a palette row,
    ///   and nothing panics.
    ///
    /// The value is trusted in every build, so debug and release builds
    /// draw a wrong value alike. A caller that wants it checked compares it
    /// with its pixels in its own tests.
    pub fn with_largest_index(mut self, largest_index: u8) -> Self {
        self.largest_index = Some(largest_index);
        self
    }

    /// The image's width in pixels.
    pub fn width(&self) -> u32 {
        self.width
    }

    /// The image's height in pixels.
    pub fn height(&self) -> u32 {
        self.height
    }

    /// The lent indices, one byte per pixel, row by row. They stay the
    /// caller's: the renderer keeps a copy, so changing the buffer after a
    /// create call returns changes no image.
    pub fn indices(&self) -> &'a [u8] {
        self.indices
    }

    /// The largest index palettes are checked against: the one given, or
    /// the largest pixel when none was.
    pub(crate) fn largest_index(&self) -> u8 {
        self.largest_index
            .unwrap_or_else(|| largest_pixel(self.indices))
    }
}

/// Checks a buffer of `len` indices against a `width` x `height` image.
fn check_indexed_buffer(width: u32, height: u32, len: usize) -> Result<()> {
    if width == 0 || height == 0 {
        anyhow::bail!("indexed image width and height must be non-zero");
    }
    let expected_len = checked_pixel_len(width, height)?;
    if len != expected_len {
        anyhow::bail!(
            "indexed image buffer has {len} bytes, expected {expected_len} for {width}x{height}"
        );
    }
    Ok(())
}

fn largest_pixel(indices: &[u8]) -> u8 {
    indices.iter().copied().max().unwrap_or(0)
}

/// An ordered list of 1 to 256 finite colors for drawing indexed images.
///
/// Cloning is cheap and shares the colors, so build a palette once and clone
/// it for each `palette_variant` call. Palettes with the same colors are equal
/// however they were built, and share one palette row.
#[derive(Clone)]
pub struct Palette {
    /// Shared by clones. `Arc` rather than `Rc` because a palette is plain
    /// data that custom asset loaders may build off the main thread.
    colors: Arc<[Color]>,
    /// `content_hash` of `colors`, so hashing a palette costs the same at any
    /// length. Variant creation looks palettes up more than it builds them.
    hash: u32,
}

impl Palette {
    pub fn from_colors(colors: impl Into<Vec<Color>>) -> Result<Self> {
        let colors = colors.into();
        if colors.is_empty() || colors.len() > 256 {
            anyhow::bail!("palette must contain between 1 and 256 colors");
        }
        let finite = |channel: f32| channel.is_finite();
        if !colors
            .iter()
            .all(|c| finite(c.r) && finite(c.g) && finite(c.b) && finite(c.a))
        {
            anyhow::bail!("palette colors must be finite");
        }
        Ok(Self {
            hash: content_hash(&colors),
            colors: colors.into(),
        })
    }

    pub fn len(&self) -> usize {
        self.colors.len()
    }

    pub fn is_empty(&self) -> bool {
        self.colors.is_empty()
    }

    pub fn colors(&self) -> &[Color] {
        &self.colors
    }

    /// A palette with a chosen hash, to test that equality doesn't trust it.
    #[cfg(test)]
    pub(crate) fn with_hash(colors: Vec<Color>, hash: u32) -> Self {
        Self {
            colors: colors.into(),
            hash,
        }
    }
}

/// Hashes the colors' bits a word at a time, in the manner of FxHash: only
/// lookups see the result, equality has the last word, and 32-bit steps stay
/// cheap on the 32-bit CPUs where this runs most often. Each step is a
/// bijection of the running hash, so palettes differing in one channel never
/// collide.
fn content_hash(colors: &[Color]) -> u32 {
    const MULTIPLIER: u32 = 0x9e37_79b1;
    let mut hash = colors.len() as u32;
    for color in colors {
        for channel in [color.r, color.g, color.b, color.a] {
            hash = (hash.rotate_left(5) ^ channel.to_bits()).wrapping_mul(MULTIPLIER);
        }
    }
    hash
}

impl fmt::Debug for Palette {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Palette")
            .field("len", &self.colors.len())
            .finish_non_exhaustive()
    }
}

/// Equal means the same bits, not the same float values: `-0.0` and `0.0`
/// differ, which matches `Hash`. Clones of one palette compare without
/// reading their colors.
impl PartialEq for Palette {
    fn eq(&self, other: &Self) -> bool {
        if Arc::ptr_eq(&self.colors, &other.colors) {
            return true;
        }
        self.hash == other.hash
            && self.colors.len() == other.colors.len()
            && self.colors.iter().zip(other.colors.iter()).all(|(a, b)| {
                a.r.to_bits() == b.r.to_bits()
                    && a.g.to_bits() == b.g.to_bits()
                    && a.b.to_bits() == b.b.to_bits()
                    && a.a.to_bits() == b.a.to_bits()
            })
    }
}

impl Eq for Palette {}

impl Hash for Palette {
    fn hash<H: Hasher>(&self, state: &mut H) {
        state.write_u32(self.hash);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MaskPolicy {
    Opaque,
    Index0Transparent,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct PaletteVariant {
    owned: OwnedIndex,
}

impl PaletteVariant {
    pub fn debug_id(self) -> u64 {
        self.owned.index().to_bits()
    }

    pub(crate) fn owner(self) -> ResourceOwnerId {
        self.owned.owner()
    }
}

impl fmt::Debug for PaletteVariant {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PaletteVariant")
            .field("owner", &self.owner().debug_fingerprint())
            .field("debug_id", &self.debug_id())
            .finish_non_exhaustive()
    }
}

impl StoreHandle for PaletteVariant {
    fn from_owned_index(owned: OwnedIndex) -> Self {
        Self { owned }
    }

    fn owned_index(self) -> OwnedIndex {
        self.owned
    }
}

/// What the variant cache is keyed on. A row stands for one palette and mask
/// policy for as long as a variant uses it, and a cached variant always uses
/// its row, so an entry can't outlive what its row means.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct PaletteVariantKey {
    pub(crate) source: IndexedImage,
    pub(crate) row: PaletteRow,
}

/// Renderer-side indexed image: indices hosts upload as an 8-bit index
/// texture (ADR 0030), shared by every frame's extraction without copies.
#[derive(Debug, Clone)]
pub(crate) struct IndexedImageState {
    /// The image's own texture id: its texture when stored on its own, and
    /// the key of its tiles or of a standalone copy (`tiles.rs`).
    pub(crate) texture_id: u64,
    pub(crate) width: u32,
    pub(crate) height: u32,
    /// Largest index in the image, so palette checks don't rescan pixels:
    /// found when the image was created, or given by its creator, who may
    /// have given a wrong one (`IndexedImageView::with_largest_index`).
    pub(crate) max_index: u8,
    pub(crate) storage: IndexStorage,
    /// The atlas the image belongs to and is freed with, if any. An image
    /// too large for an atlas page still belongs to it with storage `Own`.
    pub(crate) atlas: Option<Atlas>,
    /// Its palette variants, which go with it, so unloading it finds them
    /// without walking every variant.
    pub(crate) variants: Vec<PaletteVariant>,
}

/// Where an indexed image's indices live.
#[derive(Debug, Clone)]
pub(crate) enum IndexStorage {
    /// A texture of its own.
    Own(Arc<[u8]>),
    /// A region of one of its atlas's index pages (`atlas_pages.rs`).
    Packed(AtlasSlot),
}

#[derive(Debug, Clone)]
pub(crate) struct PaletteVariantState {
    pub(crate) source: IndexedImage,
    pub(crate) policy: MaskPolicy,
    /// Whether future `palette_variant` calls can find this variant. An
    /// updated variant can't: it has left the palette it was asked for with.
    pub(crate) cached: bool,
    /// The variant's row in the renderer's palette pages, which also holds
    /// its colors: a variant keeps no palette of its own.
    pub(crate) row: PaletteRow,
}

impl PaletteVariantState {
    pub(crate) fn cache_key(&self) -> PaletteVariantKey {
        PaletteVariantKey {
            source: self.source,
            row: self.row,
        }
    }
}

/// One 256-entry row of a palette page: `page` indexes the renderer's pages,
/// `row` the row within it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct PaletteRow {
    pub(crate) page: u32,
    pub(crate) row: u32,
}

/// Rejects a palette that some drawn pixel of the image would index past.
/// Index 0 is not drawn under `MaskPolicy::Index0Transparent`.
pub(crate) fn check_palette_indices(
    indexed: &IndexedImageState,
    palette: &Palette,
    policy: MaskPolicy,
) -> Result<()> {
    let index = indexed.max_index;
    if policy == MaskPolicy::Index0Transparent && index == 0 {
        return Ok(());
    }
    if usize::from(index) >= palette.len() {
        anyhow::bail!(
            "indexed image references palette index {index}, but palette has {} colors",
            palette.len()
        );
    }
    Ok(())
}

/// The RGBA8 texels of a palette row: the palette's colors with the mask
/// applied, then transparent black up to 256 entries. Those are sampled only
/// by an image created with too low a largest index, as
/// `check_palette_indices` otherwise rejects indices past the palette.
pub(crate) fn palette_row_texels(palette: &Palette, policy: MaskPolicy) -> [u8; 1024] {
    let mut texels = [0u8; 1024];
    for (index, color) in palette.colors.iter().enumerate() {
        if policy == MaskPolicy::Index0Transparent && index == 0 {
            continue;
        }
        let alpha = color_channel_to_u8(color.a);
        // A color that draws nothing is left zero, so its row can be solid
        // (`SolidPaletteRows`).
        if alpha == 0 {
            continue;
        }
        texels[index * 4..index * 4 + 4].copy_from_slice(&[
            color_channel_to_u8(color.r),
            color_channel_to_u8(color.g),
            color_channel_to_u8(color.b),
            alpha,
        ]);
    }
    texels
}

fn checked_pixel_len(width: u32, height: u32) -> Result<usize> {
    let pixels = (width as usize)
        .checked_mul(height as usize)
        .ok_or_else(|| anyhow::anyhow!("image dimensions overflow"))?;
    Ok(pixels)
}

fn color_channel_to_u8(channel: f32) -> u8 {
    (channel.clamp(0.0, 1.0) * 255.0).round() as u8
}
