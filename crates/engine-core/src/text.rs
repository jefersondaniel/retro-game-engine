//! Retained text item API and glyph atlas helpers.
//!
//! This module owns text-specific public structs plus the internal glyph cache
//! records used by `Renderer`. It deliberately keeps glyph placement and atlas
//! page data independent from TTF so future bitmap fonts can feed the same
//! render-quad extraction path.

use std::cell::RefCell;
use std::sync::Arc;

use glam::Vec2;

mod render;

pub(crate) use render::{prepare_text_glyphs, render_text_primitives};

use crate::renderer::{
    AtlasRegionRect, BlendMode, Color, ColorTransform, GlyphAtlasTexture, ItemClip, LayerId,
    TextureFilter,
};
use crate::{Font, FontPayload, TtfFontData};

pub(crate) const GLYPH_ATLAS_SIZE: u32 = 512;
// Leave transparent texels around glyph bitmaps so linear filtering cannot sample neighboring glyph coverage.
pub(super) const GLYPH_PADDING: u32 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextAlign {
    Left,
    Center,
    Right,
}

impl Default for TextAlign {
    fn default() -> Self {
        Self::Left
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextSnap {
    Auto,
    Always,
    Never,
}

impl Default for TextSnap {
    fn default() -> Self {
        Self::Auto
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextOptions {
    pub align: TextAlign,
    pub max_width: Option<f32>,
    pub snap: TextSnap,
    pub filter: TextureFilter,
}

impl TextOptions {
    pub fn align(mut self, align: TextAlign) -> Self {
        self.align = align;
        self
    }

    pub fn max_width(mut self, max_width: f32) -> Self {
        self.max_width = Some(max_width);
        self
    }

    pub fn no_max_width(mut self) -> Self {
        self.max_width = None;
        self
    }

    pub fn snap(mut self, snap: TextSnap) -> Self {
        self.snap = snap;
        self
    }

    pub fn filter(mut self, filter: TextureFilter) -> Self {
        self.filter = filter;
        self
    }
}

impl Default for TextOptions {
    fn default() -> Self {
        Self {
            align: TextAlign::Left,
            max_width: None,
            snap: TextSnap::Auto,
            filter: TextureFilter::Nearest,
        }
    }
}

#[derive(Debug, Clone)]
pub struct TextInit {
    pub text: String,
    pub font: Font,
    pub font_size: u32,
    pub layer: LayerId,
    pub z: i32,
    pub position: Vec2,
    pub color: Color,
    pub color_transform: ColorTransform,
    pub options: TextOptions,
    pub blend: BlendMode,
    pub clip: Option<ItemClip>,
}

impl TextInit {
    pub fn new(font: Font, layer: LayerId) -> Self {
        Self {
            text: String::new(),
            font,
            font_size: 16,
            layer,
            z: 0,
            position: Vec2::ZERO,
            color: Color::WHITE,
            color_transform: ColorTransform::identity(),
            options: TextOptions::default(),
            blend: BlendMode::Alpha,
            clip: None,
        }
    }

    pub fn text(mut self, text: impl Into<String>) -> Self {
        self.text = text.into();
        self
    }

    pub fn font_size_px(mut self, font_size: u32) -> Self {
        self.font_size = font_size;
        self
    }

    pub fn z(mut self, z: i32) -> Self {
        self.z = z;
        self
    }

    pub fn position(mut self, position: Vec2) -> Self {
        self.position = position;
        self
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = color;
        self
    }

    pub fn color_transform(mut self, color_transform: ColorTransform) -> Self {
        self.color_transform = color_transform;
        self
    }

    pub fn clear_color_transform(mut self) -> Self {
        self.color_transform = ColorTransform::identity();
        self
    }

    pub fn options(mut self, options: TextOptions) -> Self {
        self.options = options;
        self
    }

    pub fn blend(mut self, blend: BlendMode) -> Self {
        self.blend = blend;
        self
    }

    pub fn clip(mut self, clip: ItemClip) -> Self {
        self.clip = Some(clip);
        self
    }

    pub fn clear_clip(mut self) -> Self {
        self.clip = None;
        self
    }
}

#[derive(Debug, Default, Clone)]
pub struct TextMutation {
    pub(crate) text: Option<String>,
    pub(crate) font: Option<Font>,
    pub(crate) font_size: Option<u32>,
    pub(crate) z: Option<i32>,
    pub(crate) position: Option<Vec2>,
    pub(crate) color: Option<Color>,
    pub(crate) color_transform: Option<ColorTransform>,
    pub(crate) options: Option<TextOptions>,
    pub(crate) blend: Option<BlendMode>,
    pub(crate) clip: Option<Option<ItemClip>>,
}

impl TextMutation {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn text(mut self, text: impl Into<String>) -> Self {
        self.text = Some(text.into());
        self
    }

    pub fn font(mut self, font: Font) -> Self {
        self.font = Some(font);
        self
    }

    pub fn font_size_px(mut self, font_size: u32) -> Self {
        self.font_size = Some(font_size);
        self
    }

    pub fn z(mut self, z: i32) -> Self {
        self.z = Some(z);
        self
    }

    pub fn position(mut self, position: Vec2) -> Self {
        self.position = Some(position);
        self
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    pub fn color_transform(mut self, color_transform: ColorTransform) -> Self {
        self.color_transform = Some(color_transform);
        self
    }

    pub fn clear_color_transform(mut self) -> Self {
        self.color_transform = Some(ColorTransform::identity());
        self
    }

    pub fn options(mut self, options: TextOptions) -> Self {
        self.options = Some(options);
        self
    }

    pub fn blend(mut self, blend: BlendMode) -> Self {
        self.blend = Some(blend);
        self
    }

    pub fn clip(mut self, clip: ItemClip) -> Self {
        self.clip = Some(Some(clip));
        self
    }

    pub fn clear_clip(mut self) -> Self {
        self.clip = Some(None);
        self
    }
}

#[derive(Debug, Clone)]
pub(crate) struct TextItem {
    pub(crate) text: String,
    pub(crate) font: Font,
    pub(crate) font_size: u32,
    pub(crate) layer: LayerId,
    pub(crate) z: i32,
    pub(crate) position: Vec2,
    pub(crate) color: Color,
    pub(crate) color_transform: ColorTransform,
    pub(crate) options: TextOptions,
    pub(crate) blend: BlendMode,
    pub(crate) clip: Option<ItemClip>,
    pub(crate) insertion_order: u64,
    pub(crate) layout_revision: u64,
    pub(crate) layout_cache: RefCell<Option<TextLayoutCache>>,
}

impl TextItem {
    pub(crate) fn from_init(init: TextInit, insertion_order: u64) -> Self {
        Self {
            text: init.text,
            font: init.font,
            font_size: init.font_size,
            layer: init.layer,
            z: init.z,
            position: init.position,
            color: init.color,
            color_transform: init.color_transform,
            options: init.options,
            blend: init.blend,
            clip: init.clip,
            insertion_order,
            layout_revision: 0,
            layout_cache: RefCell::new(None),
        }
    }

    pub(crate) fn mark_layout_dirty(&mut self) {
        self.layout_revision = self.layout_revision.wrapping_add(1);
    }
}

#[derive(Debug, Clone)]
pub(crate) struct TextLayoutCache {
    key: TextLayoutKey,
    lines: Vec<GlyphLine>,
}

#[derive(Debug, Clone, PartialEq)]
struct TextLayoutKey {
    layout_revision: u64,
    font_id: u64,
    font_size: u32,
    font_revision: u64,
}

impl TextItem {
    pub(crate) fn with_layout_lines<R>(
        &self,
        payload: &FontPayload,
        f: impl FnOnce(&[GlyphLine]) -> R,
    ) -> R {
        let key = TextLayoutKey {
            layout_revision: self.layout_revision,
            font_id: self.font.debug_id(),
            font_size: self.font_size,
            font_revision: match payload {
                FontPayload::Ttf(_) => 0,
                FontPayload::Bitmap(data) => data.revision(),
            },
        };
        let mut cache = self.layout_cache.borrow_mut();
        let cache_hit = cache.as_ref().is_some_and(|cache| cache.key == key);
        if !cache_hit {
            *cache = Some(TextLayoutCache {
                key,
                lines: layout_text(payload, &self.text, self.font_size, self.options),
            });
        }
        let lines = &cache
            .as_ref()
            .expect("text layout cache should be populated")
            .lines;
        f(lines)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct GlyphKey {
    pub(crate) font_id: u64,
    pub(crate) font_size: u32,
    pub(crate) ch: char,
}

#[derive(Debug, Clone)]
pub(crate) struct CachedGlyph {
    pub(crate) advance_width: f32,
    pub(crate) xmin: i32,
    pub(crate) ymin: i32,
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) page_index: usize,
    pub(crate) rect: Option<AtlasRegionRect>,
}

#[derive(Debug, Clone)]
pub(crate) struct GlyphLine {
    pub(crate) text: String,
    pub(crate) width: f32,
}

#[derive(Debug, Clone)]
pub(crate) struct GlyphAtlasPage {
    id: u64,
    width: u32,
    height: u32,
    cursor_x: u32,
    cursor_y: u32,
    row_height: u32,
    version: u64,
    dirty: bool,
    pixels: Vec<u8>,
    snapshot: Arc<[u8]>,
}

impl GlyphAtlasPage {
    pub(crate) fn new(id: u64, width: u32, height: u32) -> Self {
        let mut pixels = vec![0; width as usize * height as usize * 4];
        for pixel in pixels.chunks_exact_mut(4) {
            pixel[0] = 255;
            pixel[1] = 255;
            pixel[2] = 255;
        }
        let snapshot = Arc::from(pixels.clone().into_boxed_slice());
        Self {
            id,
            width,
            height,
            cursor_x: GLYPH_PADDING,
            cursor_y: GLYPH_PADDING,
            row_height: 0,
            version: 0,
            dirty: false,
            pixels,
            snapshot,
        }
    }

    pub(crate) fn allocate(&mut self, width: u32, height: u32) -> Option<AtlasRegionRect> {
        let padded_width = width.checked_add(GLYPH_PADDING * 2)?;
        let padded_height = height.checked_add(GLYPH_PADDING * 2)?;
        if padded_width > self.width || padded_height > self.height {
            return None;
        }

        if self.cursor_x + padded_width > self.width {
            self.cursor_x = GLYPH_PADDING;
            self.cursor_y += self.row_height + GLYPH_PADDING;
            self.row_height = 0;
        }
        if self.cursor_y + padded_height > self.height {
            return None;
        }

        let rect = AtlasRegionRect {
            x: self.cursor_x,
            y: self.cursor_y,
            width,
            height,
        };
        self.cursor_x += padded_width;
        self.row_height = self.row_height.max(padded_height);
        Some(rect)
    }

    pub(crate) fn write_alpha_rect(&mut self, rect: AtlasRegionRect, alpha: &[u8]) {
        for row in 0..rect.height as usize {
            for col in 0..rect.width as usize {
                let src = row * rect.width as usize + col;
                let dst =
                    ((rect.y as usize + row) * self.width as usize + rect.x as usize + col) * 4;
                let coverage = alpha[src];
                self.pixels[dst] = 255;
                self.pixels[dst + 1] = 255;
                self.pixels[dst + 2] = 255;
                self.pixels[dst + 3] = coverage;
            }
        }
        self.dirty = true;
    }

    pub(crate) fn finish_snapshot(&mut self) {
        if !self.dirty {
            return;
        }
        self.version += 1;
        self.snapshot = Arc::from(self.pixels.clone().into_boxed_slice());
        self.dirty = false;
    }

    pub(crate) fn texture(&self) -> GlyphAtlasTexture {
        GlyphAtlasTexture {
            id: self.id,
            version: self.version,
            width: self.width,
            height: self.height,
            pixels: Arc::clone(&self.snapshot),
        }
    }
}

pub(crate) fn layout_text(
    payload: &FontPayload,
    text: &str,
    font_size: u32,
    options: TextOptions,
) -> Vec<GlyphLine> {
    let max_width = options.max_width.filter(|width| *width > 0.0);
    let mut lines = Vec::new();
    for paragraph in text.split('\n') {
        if let Some(max_width) = max_width {
            wrap_paragraph(payload, paragraph, font_size, max_width, &mut lines);
        } else {
            lines.push(GlyphLine {
                text: paragraph.to_string(),
                width: measure_text(payload, paragraph, font_size),
            });
        }
    }
    if lines.is_empty() {
        lines.push(GlyphLine {
            text: String::new(),
            width: 0.0,
        });
    }
    lines
}

fn wrap_paragraph(
    payload: &FontPayload,
    paragraph: &str,
    font_size: u32,
    max_width: f32,
    lines: &mut Vec<GlyphLine>,
) {
    let mut current = String::new();
    for word in paragraph.split_whitespace() {
        let candidate = if current.is_empty() {
            word.to_string()
        } else {
            format!("{current} {word}")
        };
        let candidate_width = measure_text(payload, &candidate, font_size);
        if !current.is_empty() && candidate_width > max_width {
            let width = measure_text(payload, &current, font_size);
            lines.push(GlyphLine {
                text: current,
                width,
            });
            current = word.to_string();
        } else {
            current = candidate;
        }
    }
    let width = measure_text(payload, &current, font_size);
    lines.push(GlyphLine {
        text: current,
        width,
    });
}

fn measure_text(payload: &FontPayload, text: &str, font_size: u32) -> f32 {
    match payload {
        FontPayload::Ttf(font_data) => measure_ttf_text(font_data, text, font_size),
        FontPayload::Bitmap(font_data) => {
            let scale = font_size as f32 / font_data.native_glyph_height_px() as f32;
            text.chars()
                .map(|ch| {
                    (if ch == ' ' {
                        font_data.space_advance_px()
                    } else {
                        font_data
                            .glyph(ch)
                            .map(|glyph| glyph.advance())
                            .unwrap_or_else(|| font_data.default_advance_px())
                    }) * scale
                })
                .sum()
        }
    }
}

fn measure_ttf_text(font_data: &TtfFontData, text: &str, font_size: u32) -> f32 {
    let font_size = font_size as f32;
    let mut last = None;
    let mut width = 0.0;
    for ch in text.chars() {
        let kerning = last
            .and_then(|left| font_data.font().horizontal_kern(left, ch, font_size))
            .unwrap_or(0.0);
        width += kerning + font_data.font().metrics(ch, font_size).advance_width;
        last = Some(ch);
    }
    width
}
