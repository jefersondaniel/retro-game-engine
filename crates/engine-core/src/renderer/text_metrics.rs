//! Text measurement queries on `Renderer`.
//!
//! `measure_text` sizes a string before any item exists, for laying out
//! boxes, menus, and columns; `text_size` reads back a retained `Text` item
//! with its wrapping and scale; `font_metrics` gives a font's ascent,
//! descent and line height, for placing text by its baseline. All use the
//! layout rules the renderer draws with (`crate::text`), and all answer
//! `None` until the font has loaded.

use glam::Vec2;

use crate::resources::FontState;
use crate::text::{font_metrics, line_metrics, measure_line, text_extent};
use crate::{Font, HandleKind, Result, StaleHandle};

use super::{ItemId, Renderer};

/// A font's vertical measurements at one size, in logical pixels.
///
/// A text item's position is the top of its first line; its baseline, the
/// line letters stand on, is `ascent` below that.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FontMetrics {
    /// From the top of a line to its baseline. For a bitmap font, the height
    /// of its glyphs at this size: a glyph without an offset stands with its
    /// bottom row on the baseline.
    pub ascent: f32,
    /// From the baseline to the bottom of the lowest letters, negative below
    /// the baseline, as TrueType fonts give it. Always 0 for bitmap fonts.
    pub descent: f32,
    /// From the top of one line to the top of the next.
    pub line_height: f32,
}

impl Renderer {
    /// The box `text` covers when drawn with `font` at `font_size_px` and no
    /// wrapping: the widest line by the line count times the line height,
    /// in logical units, before any `scale`. Lines break at `\n`. `None`
    /// while the font is loading or after it failed.
    ///
    /// This does not allocate, so a game can measure every frame.
    pub fn measure_text(&self, font: Font, font_size_px: u32, text: &str) -> Result<Option<Vec2>> {
        if font_size_px == 0 {
            anyhow::bail!("text font size must be non-zero");
        }
        self.ensure_font_owner(font)?;
        self.owner.with_store(|stores| match stores.font(font) {
            Some(FontState::Ready(payload) | FontState::Installing(payload)) => {
                let mut width = 0.0f32;
                let mut lines = 0;
                for line in text.split('\n') {
                    width = width.max(measure_line(payload, line, font_size_px));
                    lines += 1;
                }
                let height = lines as f32 * line_metrics(payload, font_size_px).line_height;
                Ok(Some(Vec2::new(width, height)))
            }
            Some(FontState::Loading | FontState::Failed(_)) => Ok(None),
            None => Err(StaleHandle {
                kind: HandleKind::Font,
                id: font.debug_id(),
            }
            .into()),
        })
    }

    /// `font`'s ascent, descent and line height at `font_size_px`, in
    /// logical units, before any `scale`. `None` while the font is loading
    /// or after it failed.
    pub fn font_metrics(&self, font: Font, font_size_px: u32) -> Result<Option<FontMetrics>> {
        if font_size_px == 0 {
            anyhow::bail!("text font size must be non-zero");
        }
        self.ensure_font_owner(font)?;
        self.owner.with_store(|stores| match stores.font(font) {
            Some(FontState::Ready(payload) | FontState::Installing(payload)) => {
                Ok(Some(font_metrics(payload, font_size_px)))
            }
            Some(FontState::Loading | FontState::Failed(_)) => Ok(None),
            None => Err(StaleHandle {
                kind: HandleKind::Font,
                id: font.debug_id(),
            }
            .into()),
        })
    }

    /// The box a retained `Text` item covers from its position, after
    /// wrapping at `max_width` and its `scale` (as magnitudes; a mirrored
    /// item extends the other way). `None` while its font is loading or
    /// after it failed.
    pub fn text_size(&self, item: ItemId) -> Result<Option<Vec2>> {
        self.ensure_item_owner(item)?;
        let text = self.texts.get(&item).ok_or(StaleHandle {
            kind: HandleKind::Item,
            id: item.raw(),
        })?;
        self.owner
            .with_store(|stores| match stores.font(text.font) {
                Some(FontState::Ready(payload) | FontState::Installing(payload)) => {
                    let extent = text.with_layout_lines(payload, |lines| {
                        text_extent(payload, lines, text.font_size)
                    });
                    Ok(Some(extent * text.scale.abs()))
                }
                Some(FontState::Loading | FontState::Failed(_)) => Ok(None),
                None => Err(StaleHandle {
                    kind: HandleKind::Font,
                    id: text.font.debug_id(),
                }
                .into()),
            })
    }
}
