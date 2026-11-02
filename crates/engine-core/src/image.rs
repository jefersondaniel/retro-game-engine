//! Copy image handles and CPU image payloads.
//!
//! Images are asset handles: copying an `Image` only copies an owner-tagged
//! generational key. Loading/ready/failed state lives in the runtime store so
//! renderer internals can create, finish, unload, and query images without passing shared
//! per-handle state through game code.
//!
//! `ImageData::shrunk_to_fit` lets a game shrink pixels before creating an
//! image, for example to fit the GPU's maximum texture size; the resampling
//! lives in `image/shrink.rs`.

use std::fmt;
use std::sync::Arc;

use crate::TextureChanges;

use crate::resources::{OwnedIndex, ResourceOwnerId, StoreHandle};
use crate::Result;

pub(crate) mod shrink;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Image {
    owned: OwnedIndex,
}

impl Image {
    #[deprecated(note = "use debug_id(); image identifiers are not stable or persistable")]
    pub fn id(&self) -> u64 {
        self.debug_id()
    }

    pub fn debug_id(self) -> u64 {
        self.owned.index().to_bits()
    }

    pub(crate) fn owner(self) -> ResourceOwnerId {
        self.owned.owner()
    }
}

impl fmt::Debug for Image {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Image")
            .field("owner", &self.owner().debug_fingerprint())
            .field("debug_id", &self.debug_id())
            .finish_non_exhaustive()
    }
}

impl StoreHandle for Image {
    fn from_owned_index(owned: OwnedIndex) -> Self {
        Self { owned }
    }

    fn owned_index(self) -> OwnedIndex {
        self.owned
    }
}

/// The RGBA8 texels of one texture, for hosts to upload: an image's own
/// texture or a page of an `Atlas`. `revision` changes when an atlas page
/// gains an image; a texture of one image keeps revision 0.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageSnapshot {
    pub id: u64,
    pub revision: u64,
    pub width: u32,
    pub height: u32,
    pub pixels: Arc<[u8]>,
    /// The rectangles written since earlier revisions, so hosts can upload
    /// only those (ADR 0045); empty for textures that never change.
    pub changes: TextureChanges,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImageData {
    Rgba8 {
        width: u32,
        height: u32,
        pixels: Arc<[u8]>,
    },
}

impl ImageData {
    pub fn rgba8(width: u32, height: u32, pixels: Vec<u8>) -> Result<Self> {
        validate_rgba8(width, height, pixels.len())?;
        Ok(Self::Rgba8 {
            width,
            height,
            pixels: Arc::from(pixels.into_boxed_slice()),
        })
    }

    pub(crate) fn validate(&self) -> Result<()> {
        let (width, height) = self.dimensions();
        validate_rgba8(width, height, self.pixels().len())
    }

    pub fn dimensions(&self) -> (u32, u32) {
        match self {
            Self::Rgba8 { width, height, .. } => (*width, *height),
        }
    }

    pub fn pixels(&self) -> &[u8] {
        match self {
            Self::Rgba8 { pixels, .. } => pixels,
        }
    }

    pub(crate) fn pixels_arc(&self) -> Arc<[u8]> {
        match self {
            Self::Rgba8 { pixels, .. } => pixels.clone(),
        }
    }

    /// A copy no wider or taller than `max_side`, keeping the aspect ratio.
    ///
    /// An image that already fits is returned as is, without copying pixels.
    /// The engine never shrinks images by itself; call this when an image
    /// must fit a size, such as `ctx.renderer.max_texture_size()` for an
    /// image a mesh draws, then pass the result to `create_image`. Shrinking
    /// a large image takes a moment; do it on a loading screen.
    pub fn shrunk_to_fit(&self, max_side: u32, filter: ShrinkFilter) -> Result<Self> {
        if max_side == 0 {
            anyhow::bail!("cannot shrink an image to fit a maximum side of 0");
        }
        let size = self.dimensions();
        let target = shrink::fitted_size(size.0, size.1, max_side);
        if target == size {
            return Ok(self.clone());
        }
        let pixels = match filter {
            ShrinkFilter::Average => shrink::average_rgba8(self.pixels(), size, target),
            ShrinkFilter::Nearest => shrink::nearest(self.pixels(), 4, size, target),
        };
        Self::rgba8(target.0, target.1, pixels)
    }
}

/// How `ImageData::shrunk_to_fit` turns several pixels into one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShrinkFilter {
    /// Each new pixel is the average of the pixels it covers. Smooth, and
    /// best for painted or photographic pictures.
    Average,
    /// Each new pixel copies the original pixel at its center. Keeps hard
    /// pixel-art edges and exact colors, but drops whole rows and columns.
    Nearest,
}

fn validate_rgba8(width: u32, height: u32, pixel_len: usize) -> Result<()> {
    if width == 0 || height == 0 {
        anyhow::bail!("RGBA8 image dimensions must be non-zero, got {width}x{height}");
    }
    let expected_len = (width as usize)
        .checked_mul(height as usize)
        .and_then(|pixels| pixels.checked_mul(4))
        .ok_or_else(|| anyhow::anyhow!("RGBA8 image byte length overflows for {width}x{height}"))?;
    if pixel_len != expected_len {
        anyhow::bail!(
            "RGBA8 image buffer has {} bytes, expected {expected_len} for {width}x{height}",
            pixel_len
        );
    }
    Ok(())
}
