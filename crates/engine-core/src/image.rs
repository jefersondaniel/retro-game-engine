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
//!
//! An image's pixels carry how they are drawn: whether their colors are
//! already multiplied by their alpha (`AlphaMode`, ADR 0062), and how they
//! are sampled between texels (`TextureFilter`). Both default to what a
//! decoded picture is: straight colors, sampled nearest.

use std::fmt;
use std::sync::Arc;

use glam::UVec2;

use crate::grey_texels::{is_opaque_grey, FEWEST_GREY_TEXELS};
use crate::{PixelSource, RendererBackendCaps, TextureChanges, TextureFilter, TexturePixels};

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

/// The full-color texels of one texture, for hosts to upload: an image's own
/// texture or a page of an `Atlas`. `revision` changes when an atlas page
/// gains an image; a texture of one image keeps revision 0.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageSnapshot {
    pub id: u64,
    pub revision: u64,
    pub width: u32,
    pub height: u32,
    /// Read them only to upload or copy them: they may have to be made
    /// (`TexturePixels::read`).
    pub pixels: TexturePixels,
    /// The rectangles written since earlier revisions, so hosts can upload
    /// only those (ADR 0045); empty for textures that never change.
    pub changes: TextureChanges,
}

/// How a full-color texture's red, green and blue relate to its alpha (ADR
/// 0062).
///
/// The renderer blends premultiplied color whatever the texture holds (ADR
/// 0032): a straight texel is multiplied by its alpha as it is drawn, and a
/// premultiplied one is drawn as it is. Every blend mode, tint and color
/// transform gives the same result for either, where the colors agree.
///
/// What differs is sampling between texels. A linear sample of
/// premultiplied texels weighs each texel's color by its alpha, so a
/// transparent texel adds nothing; a sample of straight texels mixes in the
/// color a transparent texel happens to hold, and a fringe of it shows
/// around a smoothly scaled sprite. Godot's premultiplied-alpha import and
/// blend mode, Bevy's `AlphaMode::Premultiplied` and SDL's
/// `SDL_BLENDMODE_BLEND_PREMULTIPLIED` are the same idea.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum AlphaMode {
    /// Colors as they are seen, independent of alpha: what PNG and most
    /// image files hold.
    #[default]
    Straight,
    /// Colors already multiplied by their alpha, so no channel exceeds its
    /// alpha and a fully transparent texel is all zero.
    Premultiplied,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImageData {
    Rgba8 {
        width: u32,
        height: u32,
        pixels: Arc<[u8]>,
        /// Whether `pixels` are straight or premultiplied.
        alpha: AlphaMode,
        /// How sprites and meshes of the image sample it.
        filter: TextureFilter,
        /// How to make `pixels` again, for an image that needn't keep them.
        source: Option<PixelSource>,
    },
}

impl ImageData {
    /// Straight-alpha RGBA8 pixels, sampled nearest: what a decoded PNG is.
    pub fn rgba8(width: u32, height: u32, pixels: Vec<u8>) -> Result<Self> {
        Self::with_alpha(width, height, pixels, AlphaMode::Straight)
    }

    /// RGBA8 pixels whose colors are already multiplied by their alpha
    /// (`AlphaMode::Premultiplied`), sampled nearest. The engine doesn't
    /// convert them: the game multiplies, rounding as it needs.
    pub fn premultiplied_rgba8(width: u32, height: u32, pixels: Vec<u8>) -> Result<Self> {
        Self::with_alpha(width, height, pixels, AlphaMode::Premultiplied)
    }

    fn with_alpha(width: u32, height: u32, pixels: Vec<u8>, alpha: AlphaMode) -> Result<Self> {
        validate_rgba8(width, height, pixels.len())?;
        Ok(Self::Rgba8 {
            width,
            height,
            pixels: Arc::from(pixels.into_boxed_slice()),
            alpha,
            filter: TextureFilter::Nearest,
            source: None,
        })
    }

    /// The same pixels, sampled with `filter` wherever the image is drawn.
    /// `TextureFilter::Linear` smooths a scaled or fractionally placed
    /// sprite; images in one atlas may use different filters.
    pub fn with_filter(self, filter: TextureFilter) -> Self {
        match self {
            Self::Rgba8 {
                width,
                height,
                pixels,
                alpha,
                source,
                ..
            } => Self::Rgba8 {
                width,
                height,
                pixels,
                alpha,
                filter,
                source,
            },
        }
    }

    /// The same image, whose pixels `make` can make again: the same bytes, by
    /// decoding a file once more for example, or `None` when it can't. The
    /// image is then transparent, which under `BlendMode::None` clears what is
    /// behind it, until the engine needs its pixels again.
    ///
    /// The engine holds an image's pixels in memory because the GPU's copy
    /// can go: to stay in the texture budget, or with a lost graphics
    /// context. An image with a texture of its own that has `make` holds them
    /// only until the engine first uses them, to upload them as a rule. Every
    /// time it needs them after that it calls `make`, during that frame, so
    /// `make` should be quick enough for one. The image then takes half the
    /// memory. A host that draws on the CPU keeps the pixels, as does an image
    /// packed in an `Atlas` page.
    ///
    /// Two kinds of image draw from copies the engine makes and holds in
    /// memory, in the image's place: one larger than the GPU's largest texture
    /// draws from tiles, and a linearly filtered one that a mesh repeats draws
    /// from a copy for the axes it repeats along. Making a copy uses the pixels
    /// too, whether or not the mesh is on screen, so an image used both plainly
    /// and repeated calls `make` even when the GPU lost nothing.
    ///
    /// A PlayStation Vita greys pictures on the CPU, and raises their alpha for
    /// a tint whose alpha is above 1. Drawing the image so there is a use
    /// too, and keeps the pixels until a second after the last such frame.
    pub fn made_again_by(
        mut self,
        make: impl Fn() -> Option<Vec<u8>> + Send + Sync + 'static,
    ) -> Self {
        let Self::Rgba8 { source, .. } = &mut self;
        *source = Some(PixelSource::new(make));
        self
    }

    /// Whether the pixels' colors are straight or already multiplied by
    /// their alpha. Every sprite and mesh of the image reads them so.
    pub fn alpha_mode(&self) -> AlphaMode {
        match self {
            Self::Rgba8 { alpha, .. } => *alpha,
        }
    }

    /// How sprites and meshes of the image sample it between texels:
    /// `TextureFilter::Nearest` unless `with_filter` chose otherwise.
    pub fn filter(&self) -> TextureFilter {
        match self {
            Self::Rgba8 { filter, .. } => *filter,
        }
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

    #[cfg(test)]
    pub(crate) fn pixels_arc(&self) -> Arc<[u8]> {
        match self {
            Self::Rgba8 { pixels, .. } => pixels.clone(),
        }
    }

    /// The pixels as the image's own texture holds them: only how to make
    /// them again where the host uploads textures and the game gave it, and at
    /// one byte each where the host can draw an opaque grey picture so.
    pub(crate) fn into_texture_pixels(self, caps: RendererBackendCaps) -> TexturePixels {
        let one_byte = caps.grey_textures && self.is_worth_one_byte(caps.max_texture_size);
        let Self::Rgba8 { pixels, source, .. } = self;
        let source = source.filter(|_| caps.uploads_textures);
        match source {
            source if one_byte => TexturePixels::opaque_grey(&pixels, source),
            Some(source) => TexturePixels::made_again(pixels, source),
            None => pixels.into(),
        }
    }

    /// Whether a texture of its own at one byte per texel shows the image
    /// exactly and saves something. One larger than the GPU's largest texture
    /// has none: it draws from RGBA8 tiles.
    fn is_worth_one_byte(&self, max_texture_size: UVec2) -> bool {
        let (width, height) = self.dimensions();
        width <= max_texture_size.x
            && height <= max_texture_size.y
            && width as usize * height as usize >= FEWEST_GREY_TEXELS
            && is_opaque_grey(self.pixels())
    }

    /// A copy no wider or taller than `max_side`, keeping the aspect ratio.
    ///
    /// An image that already fits is returned as is, without copying pixels.
    /// The engine never shrinks images by itself; call this when an image
    /// must fit a size, such as `ctx.renderer.max_texture_size()` for an
    /// image a mesh draws, then pass the result to `create_image`. Shrinking
    /// a large image takes a moment; do it on a loading screen. A copy that
    /// was shrunk loses its [`made_again_by`](Self::made_again_by), which makes
    /// pixels of the old size: call that after shrinking.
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
            ShrinkFilter::Average => {
                shrink::average_rgba8(self.pixels(), size, target, self.alpha_mode())
            }
            ShrinkFilter::Nearest => shrink::nearest(self.pixels(), 4, size, target),
        };
        Ok(
            Self::with_alpha(target.0, target.1, pixels, self.alpha_mode())?
                .with_filter(self.filter()),
        )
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
