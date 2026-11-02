//! Indexed image and palette-variant renderer resources.
//!
//! Indexed images store source palette indices and are not drawable by
//! themselves. A `PaletteVariant` pairs one indexed source with one palette and
//! mask policy, held as a row of the renderer's palette pages
//! (`palette_rows.rs`); hosts draw it with a palette lookup on the GPU (ADR
//! 0030), so nothing here converts pixels to RGBA. This module stays pure
//! Rust; backend texture objects live in host crates.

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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexedImageData {
    width: u32,
    height: u32,
    indices: Vec<u8>,
}

impl IndexedImageData {
    pub fn new(width: u32, height: u32, indices: Vec<u8>) -> Result<Self> {
        if width == 0 || height == 0 {
            anyhow::bail!("indexed image width and height must be non-zero");
        }
        let expected_len = checked_pixel_len(width, height)?;
        if indices.len() != expected_len {
            anyhow::bail!(
                "indexed image buffer has {} bytes, expected {expected_len} for {width}x{height}",
                indices.len()
            );
        }
        Ok(Self {
            width,
            height,
            indices,
        })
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
    /// images by itself.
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
        Self::new(target.0, target.1, indices)
    }

    pub(crate) fn into_parts(self) -> (u32, u32, Vec<u8>) {
        (self.width, self.height, self.indices)
    }
}

#[derive(Clone, PartialEq)]
pub struct Palette {
    colors: Vec<Color>,
    key: Vec<[u32; 4]>,
}

impl Palette {
    pub fn from_colors(colors: impl Into<Vec<Color>>) -> Result<Self> {
        let colors = colors.into();
        if colors.is_empty() || colors.len() > 256 {
            anyhow::bail!("palette must contain between 1 and 256 colors");
        }
        let mut key = Vec::new();
        key.try_reserve_exact(colors.len())?;
        for color in &colors {
            if !color.r.is_finite()
                || !color.g.is_finite()
                || !color.b.is_finite()
                || !color.a.is_finite()
            {
                anyhow::bail!("palette colors must be finite");
            }
            key.push([
                color.r.to_bits(),
                color.g.to_bits(),
                color.b.to_bits(),
                color.a.to_bits(),
            ]);
        }
        Ok(Self { colors, key })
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
}

impl fmt::Debug for Palette {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Palette")
            .field("len", &self.colors.len())
            .finish_non_exhaustive()
    }
}

impl Eq for Palette {}

impl Hash for Palette {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.key.hash(state);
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

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct PaletteVariantKey {
    source: IndexedImage,
    palette: Palette,
    policy: MaskPolicy,
}

impl PaletteVariantKey {
    pub(crate) fn new(source: IndexedImage, palette: Palette, policy: MaskPolicy) -> Self {
        Self {
            source,
            palette,
            policy,
        }
    }

    pub(crate) fn palette(&self) -> &Palette {
        &self.palette
    }

    pub(crate) fn policy(&self) -> MaskPolicy {
        self.policy
    }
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
    /// Largest index in the image, so palette checks don't rescan pixels.
    pub(crate) max_index: u8,
    pub(crate) storage: IndexStorage,
    /// The atlas the image belongs to and is freed with, if any. An image
    /// too large for an atlas page still belongs to it with storage `Own`.
    pub(crate) atlas: Option<Atlas>,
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
    pub(crate) palette: Palette,
    pub(crate) policy: MaskPolicy,
    pub(crate) cache_key: Option<PaletteVariantKey>,
    /// The variant's row in the renderer's palette pages.
    pub(crate) row: PaletteRow,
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
/// applied, then transparent black up to 256 entries (never sampled, since
/// `check_palette_indices` rejects indices past the palette).
pub(crate) fn palette_row_texels(palette: &Palette, policy: MaskPolicy) -> [u8; 1024] {
    let mut texels = [0u8; 1024];
    for (index, color) in palette.colors.iter().enumerate() {
        if policy == MaskPolicy::Index0Transparent && index == 0 {
            continue;
        }
        texels[index * 4..index * 4 + 4].copy_from_slice(&[
            color_channel_to_u8(color.r),
            color_channel_to_u8(color.g),
            color_channel_to_u8(color.b),
            color_channel_to_u8(color.a),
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
