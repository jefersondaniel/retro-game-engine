//! Copy font handles and parsed font payload facades.
//!
//! Fonts are loadable asset handles like images and sounds. The public `Font`
//! is a small owner-tagged generational key; parsed TTF and bitmap payloads live
//! behind a private enum so game code keeps one retained `Text` path.

use std::fmt;

use crate::resources::{OwnedIndex, ResourceOwnerId, StoreHandle};
mod bitmap;
mod ttf;

pub use bitmap::{
    BitmapFontColorMode, BitmapFontData, BitmapFontDataBuilder, BitmapFontMetrics,
    BitmapFontPageData, BitmapFontPageId, BitmapGlyph, BitmapGlyphRect, DuplicateGlyphPolicy,
    PaletteTextModulation,
};
pub use ttf::{FontSmoothing, TtfFontData};

#[derive(Debug, Clone)]
pub(crate) enum FontPayload {
    Ttf(TtfFontData),
    Bitmap(BitmapFontData),
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Font {
    owned: OwnedIndex,
}

impl Font {
    #[deprecated(note = "use debug_id(); font identifiers are not stable or persistable")]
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

impl fmt::Debug for Font {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Font")
            .field("owner", &self.owner().debug_fingerprint())
            .field("debug_id", &self.debug_id())
            .finish_non_exhaustive()
    }
}

impl StoreHandle for Font {
    fn from_owned_index(owned: OwnedIndex) -> Self {
        Self { owned }
    }

    fn owned_index(self) -> OwnedIndex {
        self.owned
    }
}
