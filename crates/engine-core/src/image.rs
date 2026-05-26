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
    state: Arc<Mutex<AssetState<ImageData>>>,
}

impl Image {
    pub(crate) fn loading() -> Self {
        Self {
            id: NEXT_IMAGE_ID.fetch_add(1, Ordering::Relaxed),
            state: Arc::new(Mutex::new(AssetState::Loading)),
        }
    }

    pub(crate) fn ready(data: ImageData) -> Self {
        Self {
            id: NEXT_IMAGE_ID.fetch_add(1, Ordering::Relaxed),
            state: Arc::new(Mutex::new(AssetState::Ready(data))),
        }
    }

    pub fn id(&self) -> u64 {
        self.id
    }

    pub fn is_ready(&self) -> bool {
        matches!(
            *self.state.lock().expect("image state lock poisoned"),
            AssetState::Ready(_)
        )
    }

    pub fn dimensions(&self) -> Option<(u32, u32)> {
        match &*self.state.lock().expect("image state lock poisoned") {
            AssetState::Installing(data) | AssetState::Ready(data) => Some(data.dimensions()),
            AssetState::Loading | AssetState::Failed(_) => None,
        }
    }

    pub(crate) fn ready_data(&self) -> Option<ImageData> {
        match &*self.state.lock().expect("image state lock poisoned") {
            AssetState::Ready(data) => Some(data.clone()),
            AssetState::Loading | AssetState::Installing(_) | AssetState::Failed(_) => None,
        }
    }

    pub fn error(&self) -> Option<String> {
        match &*self.state.lock().expect("image state lock poisoned") {
            AssetState::Failed(error) => Some(error.clone()),
            AssetState::Loading | AssetState::Installing(_) | AssetState::Ready(_) => None,
        }
    }

    pub(crate) fn set_installing(&self, data: ImageData) {
        *self.state.lock().expect("image state lock poisoned") = AssetState::Installing(data);
    }

    pub(crate) fn finish_installing(&self) {
        let mut state = self.state.lock().expect("image state lock poisoned");
        let AssetState::Installing(data) = &*state else {
            return;
        };
        *state = AssetState::Ready(data.clone());
    }

    pub(crate) fn set_failed(&self, error: String) {
        *self.state.lock().expect("image state lock poisoned") = AssetState::Failed(error);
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
enum AssetState<T> {
    Loading,
    Installing(T),
    Ready(T),
    Failed(String),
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
