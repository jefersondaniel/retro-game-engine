//! Parsed TrueType font payloads.
//!
//! This module is the TTF-specific half of the public font facade. It keeps
//! `fontdue` details out of the bitmap font data model while preserving the
//! existing `TtfFontData::from_bytes` constructor and renderer call sites.
//! TrueType collections (`.ttc`) hold several faces; `from_collection` picks
//! one, and the built-in loader takes the first.

use std::fmt;
use std::sync::Arc;

use crate::Result;

#[derive(Clone)]
pub struct TtfFontData {
    font: Arc<fontdue::Font>,
}

impl TtfFontData {
    /// Parse a TrueType font, or the first face of a TrueType collection.
    pub fn from_bytes(bytes: impl AsRef<[u8]>) -> Result<Self> {
        Self::from_collection(bytes, 0)
    }

    /// Parse face `face_index` (from 0) of a TrueType collection (`.ttc`).
    /// A plain `.ttf` file has only face 0.
    pub fn from_collection(bytes: impl AsRef<[u8]>, face_index: u32) -> Result<Self> {
        let settings = fontdue::FontSettings {
            collection_index: face_index,
            ..fontdue::FontSettings::default()
        };
        let font = fontdue::Font::from_bytes(bytes.as_ref(), settings).map_err(|error| {
            anyhow::anyhow!("failed to parse TrueType font face {face_index}: {error}")
        })?;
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
