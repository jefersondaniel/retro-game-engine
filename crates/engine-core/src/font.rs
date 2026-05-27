//! Copy font handles and parsed TTF payloads.
//!
//! Fonts are loadable asset handles like images and sounds. The public `Font`
//! is a small generational key; parsed TTF payloads and readiness state live in
//! the central resource store.

use std::fmt;
use std::sync::Arc;

use thunderdome::Index;

use crate::resources::{with_resources, with_resources_mut, FontState, StoreHandle};
use crate::Result;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Font {
    index: Index,
}

impl Font {
    pub(crate) fn loading() -> Self {
        with_resources_mut(|stores| stores.insert_loading_font())
    }

    pub(crate) fn ready(data: TtfFontData) -> Self {
        with_resources_mut(|stores| stores.insert_ready_font(data))
    }

    #[deprecated(note = "use debug_id(); font identifiers are not stable or persistable")]
    pub fn id(&self) -> u64 {
        self.debug_id()
    }

    pub fn debug_id(self) -> u64 {
        self.index.to_bits()
    }

    pub fn is_ready(&self) -> bool {
        with_resources(|stores| matches!(stores.font(*self), Some(FontState::Ready(_))))
    }

    pub fn is_loading(&self) -> bool {
        with_resources(|stores| {
            matches!(
                stores.font(*self),
                Some(FontState::Loading | FontState::Installing(_))
            )
        })
    }

    pub fn error(&self) -> Option<String> {
        with_resources(|stores| match stores.font(*self) {
            Some(FontState::Failed(error)) => Some(error.clone()),
            Some(FontState::Loading | FontState::Installing(_) | FontState::Ready(_)) | None => {
                None
            }
        })
    }

    pub(crate) fn ready_data(&self) -> Option<TtfFontData> {
        with_resources(|stores| match stores.font(*self) {
            Some(FontState::Ready(data)) => Some(data.clone()),
            Some(FontState::Loading | FontState::Installing(_) | FontState::Failed(_)) | None => {
                None
            }
        })
    }

    pub(crate) fn set_installing(&self, data: TtfFontData) {
        with_resources_mut(|stores| {
            if let Some(state) = stores.font_mut(*self) {
                *state = FontState::Installing(data);
            }
        });
    }

    pub(crate) fn take_installing(&self) -> Option<TtfFontData> {
        with_resources_mut(|stores| {
            let state = stores.font_mut(*self)?;
            let FontState::Installing(data) = &*state else {
                return None;
            };
            let data = data.clone();
            *state = FontState::Loading;
            Some(data)
        })
    }

    pub(crate) fn set_ready(&self, data: TtfFontData) {
        with_resources_mut(|stores| {
            if let Some(state) = stores.font_mut(*self) {
                *state = FontState::Ready(data);
            }
        });
    }

    pub(crate) fn set_failed(&self, error: String) {
        with_resources_mut(|stores| {
            if let Some(state) = stores.font_mut(*self) {
                *state = FontState::Failed(error);
            }
        });
    }

    pub(crate) fn is_alive(self) -> bool {
        with_resources(|stores| stores.font(self).is_some())
    }
}

impl fmt::Debug for Font {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Font")
            .field("debug_id", &self.debug_id())
            .finish_non_exhaustive()
    }
}

impl StoreHandle for Font {
    fn from_index(index: Index) -> Self {
        Self { index }
    }

    fn index(self) -> Index {
        self.index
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
