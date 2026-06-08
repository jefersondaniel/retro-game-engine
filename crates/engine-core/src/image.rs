//! Copy image handles and CPU image payloads.
//!
//! Images are asset handles: copying an `Image` only copies a generational key.
//! Loading/ready/failed state is centralized in the resource store so renderer
//! internals can create, finish, unload, and query images without passing shared
//! per-handle state through game code.

use std::fmt;
use std::sync::Arc;

use thunderdome::Index;

use crate::resources::{with_resources, with_resources_mut, ImagePayload, ImageState, StoreHandle};
use crate::Result;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Image {
    index: Index,
}

impl Image {
    pub(crate) fn loading() -> Self {
        with_resources_mut(|stores| stores.insert_loading_image())
    }

    pub(crate) fn ready(data: ImageData) -> Self {
        with_resources_mut(|stores| stores.insert_ready_image(data))
    }

    #[deprecated(note = "use debug_id(); image identifiers are not stable or persistable")]
    pub fn id(&self) -> u64 {
        self.debug_id()
    }

    pub fn debug_id(self) -> u64 {
        self.index.to_bits()
    }

    #[deprecated(note = "use Renderer::image_status(image)? for owner-side readiness queries")]
    pub fn is_ready(&self) -> bool {
        self.is_ready_for_render()
    }

    pub(crate) fn is_ready_for_render(&self) -> bool {
        with_resources(|stores| matches!(stores.image(*self), Some(ImageState::Ready(_))))
    }

    #[deprecated(note = "use Renderer::image_dimensions(image)? for owner-side dimension queries")]
    pub fn dimensions(&self) -> Option<(u32, u32)> {
        self.resource_dimensions()
    }

    pub(crate) fn resource_dimensions(&self) -> Option<(u32, u32)> {
        with_resources(|stores| match stores.image(*self) {
            Some(ImageState::Installing(data)) => Some(data.dimensions()),
            Some(ImageState::Ready(payload)) => Some(payload.data.dimensions()),
            Some(ImageState::Loading | ImageState::Failed(_)) | None => None,
        })
    }

    pub(crate) fn ready_data(&self) -> Option<ImageData> {
        with_resources(|stores| match stores.image(*self) {
            Some(ImageState::Ready(payload)) => Some(payload.data.clone()),
            Some(ImageState::Loading | ImageState::Installing(_) | ImageState::Failed(_))
            | None => None,
        })
    }

    #[deprecated(note = "image snapshots are renderer internals; use Renderer APIs instead")]
    pub fn ready_snapshot(&self) -> Option<ImageSnapshot> {
        self.ready_snapshot_for_render()
    }

    pub(crate) fn ready_snapshot_for_render(&self) -> Option<ImageSnapshot> {
        with_resources(|stores| match stores.image(*self) {
            Some(ImageState::Ready(payload)) => Some(payload.snapshot.clone()),
            Some(ImageState::Loading | ImageState::Installing(_) | ImageState::Failed(_))
            | None => None,
        })
    }

    #[deprecated(note = "use Renderer::image_error(image)? for owner-side error queries")]
    pub fn error(&self) -> Option<String> {
        self.resource_error()
    }

    pub(crate) fn resource_error(&self) -> Option<String> {
        with_resources(|stores| match stores.image(*self) {
            Some(ImageState::Failed(error)) => Some(error.clone()),
            Some(ImageState::Loading | ImageState::Installing(_) | ImageState::Ready(_)) | None => {
                None
            }
        })
    }

    pub(crate) fn set_installing(&self, data: ImageData) {
        with_resources_mut(|stores| {
            if let Some(state) = stores.image_mut(*self) {
                *state = ImageState::Installing(data);
            }
        });
    }

    pub(crate) fn take_installing(&self) -> Option<ImageData> {
        with_resources_mut(|stores| {
            let state = stores.image_mut(*self)?;
            let ImageState::Installing(data) = &*state else {
                return None;
            };
            let data = data.clone();
            *state = ImageState::Loading;
            Some(data)
        })
    }

    pub(crate) fn set_ready(&self, data: ImageData) {
        with_resources_mut(|stores| {
            if let Some(state) = stores.image_mut(*self) {
                *state = ImageState::Ready(ImagePayload::new(self.debug_id(), data));
            }
        });
    }

    pub(crate) fn set_failed(&self, error: String) {
        with_resources_mut(|stores| {
            if let Some(state) = stores.image_mut(*self) {
                *state = ImageState::Failed(error);
            }
        });
    }

    pub(crate) fn is_alive(self) -> bool {
        with_resources(|stores| stores.image(self).is_some())
    }
}

impl fmt::Debug for Image {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Image")
            .field("debug_id", &self.debug_id())
            .finish_non_exhaustive()
    }
}

impl StoreHandle for Image {
    fn from_index(index: Index) -> Self {
        Self { index }
    }

    fn index(self) -> Index {
        self.index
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
        if width == 0 || height == 0 {
            anyhow::bail!("RGBA8 image dimensions must be non-zero, got {width}x{height}");
        }
        let expected_len = (width as usize)
            .checked_mul(height as usize)
            .and_then(|pixels| pixels.checked_mul(4))
            .ok_or_else(|| {
                anyhow::anyhow!("RGBA8 image byte length overflows for {width}x{height}")
            })?;
        if pixels.len() != expected_len {
            anyhow::bail!(
                "RGBA8 image buffer has {} bytes, expected {expected_len} for {width}x{height}",
                pixels.len()
            );
        }
        Ok(Self::Rgba8 {
            width,
            height,
            pixels: Arc::from(pixels.into_boxed_slice()),
        })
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
