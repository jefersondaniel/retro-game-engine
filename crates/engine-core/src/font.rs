//! Copy font handles and parsed font payload facades.
//!
//! Fonts are loadable asset handles like images and sounds. The public `Font`
//! is a small generational key; parsed TTF and bitmap payloads live behind a
//! private enum so game code keeps one retained `Text` path.

use std::fmt;

use thunderdome::Index;

use crate::resources::{with_resources, with_resources_mut, FontState, StoreHandle};
mod bitmap;
mod ttf;

pub use bitmap::{
    BitmapFontColorMode, BitmapFontData, BitmapFontDataBuilder, BitmapFontMetrics,
    BitmapFontPageData, BitmapFontPageId, BitmapGlyph, BitmapGlyphRect, DuplicateGlyphPolicy,
    PaletteTextModulation,
};
pub use ttf::TtfFontData;

#[derive(Debug, Clone)]
pub(crate) enum FontPayload {
    Ttf(TtfFontData),
    Bitmap(BitmapFontData),
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Font {
    index: Index,
}

impl Font {
    pub(crate) fn loading() -> Self {
        with_resources_mut(|stores| stores.insert_loading_font())
    }

    pub(crate) fn ready_ttf(data: TtfFontData) -> Self {
        with_resources_mut(|stores| stores.insert_ready_font(FontPayload::Ttf(data)))
    }

    pub(crate) fn ready_bitmap(data: BitmapFontData) -> Self {
        with_resources_mut(|stores| stores.insert_ready_font(FontPayload::Bitmap(data)))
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

    pub(crate) fn with_ready_payload<R>(&self, f: impl FnOnce(&FontPayload) -> R) -> Option<R> {
        with_resources(|stores| match stores.font(*self) {
            Some(FontState::Ready(payload)) => Some(f(payload)),
            Some(FontState::Loading | FontState::Installing(_) | FontState::Failed(_)) | None => {
                None
            }
        })
    }

    pub(crate) fn set_installing(&self, data: TtfFontData) {
        self.set_installing_payload(FontPayload::Ttf(data));
    }

    pub(crate) fn set_installing_payload(&self, payload: FontPayload) {
        with_resources_mut(|stores| {
            if let Some(state) = stores.font_mut(*self) {
                *state = FontState::Installing(payload);
            }
        });
    }

    pub(crate) fn take_installing(&self) -> Option<FontPayload> {
        with_resources_mut(|stores| {
            let state = stores.font_mut(*self)?;
            let FontState::Installing(payload) = &*state else {
                return None;
            };
            let payload = payload.clone();
            *state = FontState::Loading;
            Some(payload)
        })
    }

    pub(crate) fn set_ready(&self, payload: FontPayload) {
        with_resources_mut(|stores| {
            if let Some(state) = stores.font_mut(*self) {
                *state = FontState::Ready(payload);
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
