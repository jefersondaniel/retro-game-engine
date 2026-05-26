//! Refcounted font handles and parsed TTF payloads.
//!
//! Fonts are loadable asset handles like images and sounds. Loaders parse TTF
//! bytes into pure Rust `TtfFontData`; the renderer installs those payloads and
//! later rasterizes glyphs into CPU-owned atlas pages for host renderers.

use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use crate::Result;

static NEXT_FONT_ID: AtomicU64 = AtomicU64::new(1);

#[derive(Clone)]
pub struct Font {
    id: u64,
    state: Arc<Mutex<FontState>>,
}

impl Font {
    pub(crate) fn loading() -> Self {
        Self {
            id: NEXT_FONT_ID.fetch_add(1, Ordering::Relaxed),
            state: Arc::new(Mutex::new(FontState::Loading)),
        }
    }

    pub(crate) fn ready(data: TtfFontData) -> Self {
        Self {
            id: NEXT_FONT_ID.fetch_add(1, Ordering::Relaxed),
            state: Arc::new(Mutex::new(FontState::Ready(data))),
        }
    }

    pub fn id(&self) -> u64 {
        self.id
    }

    pub fn is_ready(&self) -> bool {
        matches!(
            *self.state.lock().expect("font state lock poisoned"),
            FontState::Ready(_)
        )
    }

    pub fn is_loading(&self) -> bool {
        matches!(
            *self.state.lock().expect("font state lock poisoned"),
            FontState::Loading | FontState::Installing(_)
        )
    }

    pub fn error(&self) -> Option<String> {
        match &*self.state.lock().expect("font state lock poisoned") {
            FontState::Failed(error) => Some(error.clone()),
            FontState::Loading | FontState::Installing(_) | FontState::Ready(_) => None,
        }
    }

    pub(crate) fn ready_data(&self) -> Option<TtfFontData> {
        match &*self.state.lock().expect("font state lock poisoned") {
            FontState::Ready(data) => Some(data.clone()),
            FontState::Loading | FontState::Installing(_) | FontState::Failed(_) => None,
        }
    }

    pub(crate) fn set_installing(&self, data: TtfFontData) {
        *self.state.lock().expect("font state lock poisoned") = FontState::Installing(data);
    }

    pub(crate) fn take_installing(&self) -> Option<TtfFontData> {
        let mut state = self.state.lock().expect("font state lock poisoned");
        let FontState::Installing(data) = &*state else {
            return None;
        };
        let data = data.clone();
        *state = FontState::Loading;
        Some(data)
    }

    pub(crate) fn set_ready(&self, data: TtfFontData) {
        *self.state.lock().expect("font state lock poisoned") = FontState::Ready(data);
    }

    pub(crate) fn set_failed(&self, error: String) {
        *self.state.lock().expect("font state lock poisoned") = FontState::Failed(error);
    }
}

impl fmt::Debug for Font {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Font")
            .field("id", &self.id)
            .finish_non_exhaustive()
    }
}

#[derive(Clone)]
pub struct TtfFontData {
    font: Arc<fontdue::Font>,
}

pub type FontData = TtfFontData;

impl TtfFontData {
    pub fn from_bytes(bytes: impl AsRef<[u8]>) -> Result<Self> {
        let font = fontdue::Font::from_bytes(bytes.as_ref(), fontdue::FontSettings::default())
            .map_err(|error| anyhow::anyhow!("failed to parse TTF font: {error}"))?;
        Ok(Self {
            font: Arc::new(font),
        })
    }

    pub(crate) fn font(&self) -> &fontdue::Font {
        &self.font
    }
}

impl fmt::Debug for TtfFontData {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TtfFontData").finish_non_exhaustive()
    }
}

#[derive(Debug, Clone)]
enum FontState {
    Loading,
    Installing(TtfFontData),
    Ready(TtfFontData),
    Failed(String),
}
