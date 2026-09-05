//! Copy image handles and CPU image payloads.
//!
//! Images are asset handles: copying an `Image` only copies an owner-tagged
//! generational key. Loading/ready/failed state lives in the runtime store so
//! renderer internals can create, finish, unload, and query images without passing shared
//! per-handle state through game code.

use std::fmt;
use std::sync::Arc;

use crate::resources::{OwnedIndex, ResourceOwnerId, StoreHandle};
use crate::Result;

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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageSnapshot {
    pub id: u64,
    pub width: u32,
    pub height: u32,
    pub pixels: Arc<[u8]>,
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
