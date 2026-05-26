//! Refcounted image handles and CPU image payloads.
//!
//! Images are asset handles: cloning is cheap and readiness changes are shared
//! through internal state. Renderer internals may create or finish images, but
//! game code only observes readiness, dimensions, pixels, and errors.

use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use crate::Result;

static NEXT_IMAGE_ID: AtomicU64 = AtomicU64::new(1);

#[derive(Clone)]
pub struct Image {
    id: u64,
    state: Arc<Mutex<ImageState>>,
}

impl Image {
    pub(crate) fn loading() -> Self {
        Self {
            id: NEXT_IMAGE_ID.fetch_add(1, Ordering::Relaxed),
            state: Arc::new(Mutex::new(ImageState::Loading)),
        }
    }

    pub(crate) fn ready(data: ImageData) -> Self {
        let id = NEXT_IMAGE_ID.fetch_add(1, Ordering::Relaxed);
        Self {
            id,
            state: Arc::new(Mutex::new(ImageState::Ready(ImagePayload::new(id, data)))),
        }
    }

    pub fn id(&self) -> u64 {
        self.id
    }

    pub fn is_ready(&self) -> bool {
        matches!(
            *self.state.lock().expect("image state lock poisoned"),
            ImageState::Ready(_)
        )
    }

    pub fn dimensions(&self) -> Option<(u32, u32)> {
        match &*self.state.lock().expect("image state lock poisoned") {
            ImageState::Installing(data) => Some(data.dimensions()),
            ImageState::Ready(payload) => Some(payload.data.dimensions()),
            ImageState::Loading | ImageState::Failed(_) => None,
        }
    }

    pub(crate) fn ready_data(&self) -> Option<ImageData> {
        match &*self.state.lock().expect("image state lock poisoned") {
            ImageState::Ready(payload) => Some(payload.data.clone()),
            ImageState::Loading | ImageState::Installing(_) | ImageState::Failed(_) => None,
        }
    }

    pub fn ready_snapshot(&self) -> Option<ImageSnapshot> {
        match &*self.state.lock().expect("image state lock poisoned") {
            ImageState::Ready(payload) => Some(payload.snapshot.clone()),
            ImageState::Loading | ImageState::Installing(_) | ImageState::Failed(_) => None,
        }
    }

    pub fn error(&self) -> Option<String> {
        match &*self.state.lock().expect("image state lock poisoned") {
            ImageState::Failed(error) => Some(error.clone()),
            ImageState::Loading | ImageState::Installing(_) | ImageState::Ready(_) => None,
        }
    }

    pub(crate) fn set_installing(&self, data: ImageData) {
        *self.state.lock().expect("image state lock poisoned") = ImageState::Installing(data);
    }

    pub(crate) fn finish_installing(&self) {
        let mut state = self.state.lock().expect("image state lock poisoned");
        let previous = std::mem::replace(&mut *state, ImageState::Loading);
        *state = match previous {
            ImageState::Installing(data) => ImageState::Ready(ImagePayload::new(self.id, data)),
            other => other,
        };
    }

    pub(crate) fn set_failed(&self, error: String) {
        *self.state.lock().expect("image state lock poisoned") = ImageState::Failed(error);
    }
}

impl fmt::Debug for Image {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Image")
            .field("id", &self.id)
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum ImageState {
    Loading,
    Installing(ImageData),
    Ready(ImagePayload),
    Failed(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ImagePayload {
    data: ImageData,
    snapshot: ImageSnapshot,
}

impl ImagePayload {
    fn new(id: u64, data: ImageData) -> Self {
        let (width, height) = data.dimensions();
        let pixels = Arc::from(data.pixels().to_vec().into_boxed_slice());
        Self {
            data,
            snapshot: ImageSnapshot {
                id,
                width,
                height,
                pixels,
            },
        }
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
        pixels: Vec<u8>,
    },
}

impl ImageData {
    pub fn rgba8(width: u32, height: u32, pixels: Vec<u8>) -> Result<Self> {
        let expected_len = width as usize * height as usize * 4;
        if pixels.len() != expected_len {
            anyhow::bail!(
                "RGBA8 image buffer has {} bytes, expected {expected_len} for {width}x{height}",
                pixels.len()
            );
        }
        Ok(Self::Rgba8 {
            width,
            height,
            pixels,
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
}
