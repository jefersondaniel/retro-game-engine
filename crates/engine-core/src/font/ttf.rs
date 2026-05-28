//! Parsed TrueType font payloads.
//!
//! This module is the TTF-specific half of the public font facade. It keeps
//! `fontdue` details out of the bitmap font data model while preserving the
//! existing `TtfFontData::from_bytes` constructor and renderer call sites.

use std::fmt;
use std::sync::Arc;

use crate::Result;

#[derive(Clone)]
pub struct TtfFontData {
    font: Arc<fontdue::Font>,
}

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
