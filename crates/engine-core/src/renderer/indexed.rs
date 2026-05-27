//! Indexed image and palette-variant renderer resources.
//!
//! Indexed images store source palette indices and are not drawable by
//! themselves. `PaletteVariant` converts one indexed source with one palette and
//! mask policy into an RGBA CPU mirror that renderer backends can upload like a
//! texture. This module stays pure Rust; backend texture objects live in host
//! crates.

use std::fmt;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use thunderdome::Index;

use crate::resources::{with_resources, StoreHandle};
use crate::{Color, ImageSnapshot, Result};

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct IndexedImage {
    index: Index,
}

impl IndexedImage {
    pub fn debug_id(self) -> u64 {
        self.index.to_bits()
    }

    pub(crate) fn is_alive(self) -> bool {
        with_resources(|stores| stores.indexed_image(self).is_some())
    }
}

impl fmt::Debug for IndexedImage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("IndexedImage")
            .field("debug_id", &self.debug_id())
            .finish_non_exhaustive()
    }
}

impl StoreHandle for IndexedImage {
    fn from_index(index: Index) -> Self {
        Self { index }
    }

    fn index(self) -> Index {
        self.index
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
    index: Index,
}

impl PaletteVariant {
    pub fn debug_id(self) -> u64 {
        self.index.to_bits()
    }

    pub(crate) fn is_alive(self) -> bool {
        with_resources(|stores| stores.palette_variant(self).is_some())
    }

    pub(crate) fn ready_snapshot(self) -> Option<(ImageSnapshot, u64)> {
        with_resources(|stores| {
            stores.palette_variant(self).and_then(|state| {
                state.payload.as_ref().map(|payload| {
                    (
                        ImageSnapshot {
                            id: self.debug_id(),
                            width: payload.width,
                            height: payload.height,
                            pixels: payload.pixels.clone(),
                        },
                        payload.revision,
                    )
                })
            })
        })
    }
}

impl fmt::Debug for PaletteVariant {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PaletteVariant")
            .field("debug_id", &self.debug_id())
            .finish_non_exhaustive()
    }
}

impl StoreHandle for PaletteVariant {
    fn from_index(index: Index) -> Self {
        Self { index }
    }

    fn index(self) -> Index {
        self.index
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

#[derive(Debug, Clone)]
pub(crate) struct IndexedImageState {
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) indices: Vec<u8>,
}

#[derive(Debug, Clone)]
pub(crate) struct PaletteVariantState {
    pub(crate) source: IndexedImage,
    pub(crate) palette: Palette,
    pub(crate) policy: MaskPolicy,
    pub(crate) cache_key: Option<PaletteVariantKey>,
    pub(crate) payload: Option<PaletteVariantPayload>,
}

#[derive(Debug, Clone)]
pub(crate) struct PaletteVariantPayload {
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) pixels: Arc<[u8]>,
    pub(crate) revision: u64,
}

pub(crate) fn convert_palette_variant(
    indexed: &IndexedImageState,
    palette: &Palette,
    policy: MaskPolicy,
    revision: u64,
) -> Result<PaletteVariantPayload> {
    let pixel_count = checked_pixel_len(indexed.width, indexed.height)?;
    let rgba_len = pixel_count
        .checked_mul(4)
        .ok_or_else(|| anyhow::anyhow!("converted palette variant byte length overflows"))?;
    let mut pixels = Vec::new();
    pixels.try_reserve_exact(rgba_len)?;
    pixels.resize(rgba_len, 0);

    for (offset, index) in indexed.indices.iter().copied().enumerate() {
        let base = offset * 4;
        if policy == MaskPolicy::Index0Transparent && index == 0 {
            continue;
        }
        let Some(color) = palette.colors.get(index as usize) else {
            anyhow::bail!(
                "indexed image references palette index {index}, but palette has {} colors",
                palette.len()
            );
        };
        pixels[base] = color_channel_to_u8(color.r);
        pixels[base + 1] = color_channel_to_u8(color.g);
        pixels[base + 2] = color_channel_to_u8(color.b);
        pixels[base + 3] = color_channel_to_u8(color.a);
    }

    Ok(PaletteVariantPayload {
        width: indexed.width,
        height: indexed.height,
        pixels: Arc::from(pixels.into_boxed_slice()),
        revision,
    })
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
