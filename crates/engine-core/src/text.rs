//! Retained text item API and glyph atlas helpers.
//!
//! This module owns text-specific public structs plus the internal glyph cache
//! records used by `Renderer`. It deliberately keeps glyph placement and atlas
//! page data independent from TTF so future bitmap fonts can feed the same
//! render-quad extraction path.

use glam::Vec2;
use std::cell::RefCell;

mod glyph_cache;
mod render;

pub(crate) use glyph_cache::TtfGlyphCache;
pub(crate) use render::{prepare_text_glyphs, render_text_primitives, TextRenderContext};

use crate::renderer::indexed::PaletteRow;
use crate::renderer::{
    BlendMode, Color, ColorTransform, ItemClip, LayerId, Palette, RendererOutputContext,
    TextureFilter,
};
use crate::{Font, FontPayload, Transform2D, TtfFontData};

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
    /// Default HUD-friendly behavior; currently the same as `Always`.
    Auto,
    /// Snap final glyph origins in physical output space after text position,
    /// layer transform, and viewport projection.
    Always,
    /// Preserve fractional final glyph origins for smooth or tweened text.
    Never,
    /// Snap as `Always` does while the scene is drawn with fewer pixels
    /// than the logical viewport on either axis, and keep exact positions,
    /// as `Never` does, at the logical size and above. Shrunk, letters
    /// left between pixels sample their art at different phases, so the
    /// same letter comes out different from one place to the next; at the
    /// logical size, text keeps the sub-pixel placement a game may rely on.
    WhenMinified,
}

impl TextSnap {
    /// Whether glyph origins snap when drawn through `output`. Decided per
    /// frame, so the layers that hold snapping text know whether they must
    /// be extracted with their final positions (`layer_needs_baking`).
    pub(crate) fn snaps_in(self, output: RendererOutputContext) -> bool {
        match self {
            Self::Auto | Self::Always => true,
            Self::Never => false,
            Self::WhenMinified => output.is_minified(),
        }
    }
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
    /// How letters from TrueType atlases and RGBA bitmap pages are sampled.
    /// Palette-lookup pages are always sampled nearest: interpolated indices
    /// mean nothing.
    pub filter: TextureFilter,
    /// How far letters from palette-lookup pages are moved from where the
    /// layout puts them, in layer units, after the text's scale. Letters
    /// from other pages stay where they are. See
    /// [`TextOptions::palette_lookup_offset`].
    pub palette_lookup_offset: Vec2,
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

    /// Move the letters of a font's palette-lookup pages by `offset`, in
    /// layer units, whatever the text's scale, and leave its RGBA pages'
    /// letters where the layout puts them. For a font holding both kinds of
    /// page whose letters meet the pixel grid differently, such as
    /// nearest-sampled pixel art beside linearly sampled artwork: one text
    /// then draws every letter of a line, in order, so where letters overlap
    /// the later one is on top whatever its kind. Zero by default.
    pub fn palette_lookup_offset(mut self, offset: Vec2) -> Self {
        self.palette_lookup_offset = offset;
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
            palette_lookup_offset: Vec2::ZERO,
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
    /// Stretch applied after layout, around `position`.
    pub scale: Vec2,
    pub color: Color,
    pub color_transform: ColorTransform,
    pub options: TextOptions,
    pub blend: BlendMode,
    pub clip: Option<ItemClip>,
    /// Whether the item draws. A hidden item keeps its place in the draw
    /// order and costs nothing to draw; showing it draws it there again.
    pub visible: bool,
    /// The palette a palette-lookup bitmap font is drawn with instead of
    /// its own (`BitmapFontColorMode::palette_lookup`). Other fonts ignore
    /// it.
    pub palette: Option<Palette>,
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
            scale: Vec2::ONE,
            color: Color::WHITE,
            color_transform: ColorTransform::identity(),
            options: TextOptions::default(),
            blend: BlendMode::Alpha,
            clip: None,
            visible: true,
            palette: None,
        }
    }

    pub fn text(mut self, text: impl Into<String>) -> Self {
        self.text = text.into();
        self
    }

    /// Draw a palette-lookup bitmap font with `palette` instead of its own,
    /// like a `PaletteVariant` of the font: one font serves every color set
    /// its letters come in. The font's mask applies, and the palette must
    /// cover every index the font draws. Other fonts ignore it.
    pub fn palette(mut self, palette: Palette) -> Self {
        self.palette = Some(palette);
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

    /// Stretch the laid-out text around `position`, independently on x and
    /// y; negative values mirror it. Wrapping (`max_width`) and alignment
    /// apply before the stretch. Glyphs are stretched, not re-rasterized, so
    /// for large crisp TrueType text raise `font_size_px` instead.
    pub fn scale(mut self, scale: Vec2) -> Self {
        self.scale = scale;
        self
    }

    /// The same stretch on both axes.
    pub fn scale_uniform(mut self, scale: f32) -> Self {
        self.scale = Vec2::splat(scale);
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

    pub fn visible(mut self, visible: bool) -> Self {
        self.visible = visible;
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
    pub(crate) scale: Option<Vec2>,
    pub(crate) color: Option<Color>,
    pub(crate) color_transform: Option<ColorTransform>,
    pub(crate) options: Option<TextOptions>,
    pub(crate) blend: Option<BlendMode>,
    pub(crate) clip: Option<Option<ItemClip>>,
    pub(crate) visible: Option<bool>,
    pub(crate) palette: Option<Option<Palette>>,
}

impl TextMutation {
    pub fn new() -> Self {
        Self::default()
    }

    /// See `TextInit::palette`.
    pub fn palette(mut self, palette: Palette) -> Self {
        self.palette = Some(Some(palette));
        self
    }

    /// Draw the font with its own palette again.
    pub fn clear_palette(mut self) -> Self {
        self.palette = Some(None);
        self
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

    /// See `TextInit::scale`.
    pub fn scale(mut self, scale: Vec2) -> Self {
        self.scale = Some(scale);
        self
    }

    /// The same stretch on both axes.
    pub fn scale_uniform(mut self, scale: f32) -> Self {
        self.scale = Some(Vec2::splat(scale));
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

    pub fn visible(mut self, visible: bool) -> Self {
        self.visible = Some(visible);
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
    pub(crate) scale: Vec2,
    pub(crate) color: Color,
    pub(crate) color_transform: ColorTransform,
    pub(crate) options: TextOptions,
    pub(crate) blend: BlendMode,
    pub(crate) clip: Option<ItemClip>,
    pub(crate) visible: bool,
    pub(crate) palette: Option<Palette>,
    /// The use of `palette`'s row this item holds, when its font is drawn by
    /// palette lookup (`renderer/palette_text.rs`). Released with the item.
    pub(crate) palette_row: Option<PaletteRow>,
    pub(crate) layout_revision: u64,
    pub(crate) layout_cache: RefCell<Option<TextLayoutCache>>,
    /// `(font debug id, character)` pairs already reported as missing from
    /// the font, so a changing text (a score, a timer) warns about each
    /// missing character once.
    pub(crate) warned_missing_glyphs: RefCell<Vec<(u64, char)>>,
}

impl TextItem {
    pub(crate) fn from_init(init: TextInit) -> Self {
        Self {
            text: init.text,
            font: init.font,
            font_size: init.font_size,
            layer: init.layer,
            z: init.z,
            position: init.position,
            scale: init.scale,
            color: init.color,
            color_transform: init.color_transform,
            options: init.options,
            blend: init.blend,
            clip: init.clip,
            visible: init.visible,
            palette: init.palette,
            palette_row: None,
            layout_revision: 0,
            layout_cache: RefCell::new(None),
            warned_missing_glyphs: RefCell::new(Vec::new()),
        }
    }

    pub(crate) fn mark_layout_dirty(&mut self) {
        self.layout_revision = self.layout_revision.wrapping_add(1);
    }

    /// Item space to layer space: the stretch around `position`.
    pub(crate) fn local_transform(&self) -> Transform2D {
        if self.scale == Vec2::ONE {
            return Transform2D::identity();
        }
        Transform2D::translation(self.position)
            * Transform2D::scale(self.scale)
            * Transform2D::translation(-self.position)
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
            self.warn_missing_glyphs(payload);
            // A text that changes every frame, such as a timer, reuses its
            // lines rather than allocating them again.
            let cache = cache.get_or_insert_with(|| TextLayoutCache {
                key: key.clone(),
                lines: Vec::new(),
            });
            cache.key = key;
            layout_text_into(
                payload,
                &self.text,
                self.font_size,
                self.options,
                &mut cache.lines,
            );
        }
        let lines = &cache
            .as_ref()
            .expect("text layout cache should be populated")
            .lines;
        f(lines)
    }

    /// Log characters the font cannot draw, once per font and character.
    /// Runs only when the layout is rebuilt, never on unchanged frames.
    fn warn_missing_glyphs(&self, payload: &FontPayload) {
        if !self.text.chars().any(|ch| font_lacks_glyph(payload, ch)) {
            return;
        }
        let font_id = self.font.debug_id();
        let mut warned = self.warned_missing_glyphs.borrow_mut();
        let mut missing = String::new();
        for ch in self.text.chars() {
            if font_lacks_glyph(payload, ch) && !warned.contains(&(font_id, ch)) {
                warned.push((font_id, ch));
                missing.push(ch);
            }
        }
        if missing.is_empty() {
            return;
        }
        let preview: String = self.text.chars().take(40).collect();
        log::warn!(
            "font {font_id} has no glyph for {missing:?} in text {preview:?}; those characters \
             draw as the font's placeholder glyph or as blank space"
        );
    }
}

/// Whether `ch` is a visible character the font has no glyph for.
fn font_lacks_glyph(payload: &FontPayload, ch: char) -> bool {
    if ch.is_whitespace() || ch.is_control() {
        return false;
    }
    match payload {
        FontPayload::Ttf(font_data) => !font_data.has_glyph(ch),
        FontPayload::Bitmap(font_data) => font_data.glyph(ch).is_none(),
    }
}

/// Vertical metrics shared by layout, measurement, and rendering.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct LineMetrics {
    /// Distance from the top of a line to its baseline (0 for bitmap fonts,
    /// whose glyph offsets are measured from the line top).
    pub(crate) ascent: f32,
    pub(crate) line_height: f32,
}

pub(crate) fn line_metrics(payload: &FontPayload, font_size: u32) -> LineMetrics {
    match payload {
        FontPayload::Ttf(font_data) => {
            let metrics = font_data.line_metrics(font_size as f32);
            LineMetrics {
                ascent: metrics.ascent,
                line_height: metrics.new_line_size,
            }
        }
        FontPayload::Bitmap(font_data) => {
            let scale = font_size as f32 / font_data.native_glyph_height_px() as f32;
            LineMetrics {
                ascent: 0.0,
                line_height: font_data.line_height_px() * scale,
            }
        }
    }
}

/// The public metrics of a font at `font_size`: the ones layout uses, with
/// the ascent a bitmap font's glyphs stand on.
pub(crate) fn font_metrics(payload: &FontPayload, font_size: u32) -> crate::FontMetrics {
    let LineMetrics { line_height, .. } = line_metrics(payload, font_size);
    match payload {
        FontPayload::Ttf(font_data) => {
            let metrics = font_data.line_metrics(font_size as f32);
            crate::FontMetrics {
                ascent: metrics.ascent,
                descent: metrics.descent,
                line_height,
            }
        }
        FontPayload::Bitmap(font_data) => {
            let scale = font_size as f32 / font_data.native_glyph_height_px() as f32;
            crate::FontMetrics {
                ascent: font_data.native_glyph_height_px() as f32 * scale,
                descent: 0.0,
                line_height,
            }
        }
    }
}

/// The unscaled box laid-out lines cover from the text position: the widest
/// line by the number of lines times the line height.
pub(crate) fn text_extent(payload: &FontPayload, lines: &[GlyphLine], font_size: u32) -> Vec2 {
    let width = lines.iter().map(|line| line.width).fold(0.0, f32::max);
    let height = lines.len() as f32 * line_metrics(payload, font_size).line_height;
    Vec2::new(width, height)
}

#[derive(Debug, Clone)]
pub(crate) struct GlyphLine {
    pub(crate) text: String,
    pub(crate) width: f32,
}

/// Lay out `text` into `lines`, reusing the lines and strings it holds.
pub(crate) fn layout_text_into(
    payload: &FontPayload,
    text: &str,
    font_size: u32,
    options: TextOptions,
    lines: &mut Vec<GlyphLine>,
) {
    let max_width = options.max_width.filter(|width| *width > 0.0);
    let mut written = LineWriter { lines, used: 0 };
    for paragraph in text.split('\n') {
        if let Some(max_width) = max_width {
            wrap_paragraph(payload, paragraph, font_size, max_width, &mut written);
        } else {
            written.push(paragraph, measure_line(payload, paragraph, font_size));
        }
    }
    if written.used == 0 {
        written.push("", 0.0);
    }
    let used = written.used;
    lines.truncate(used);
}

/// Writes laid-out lines over the ones a list already holds.
struct LineWriter<'a> {
    lines: &'a mut Vec<GlyphLine>,
    used: usize,
}

impl LineWriter<'_> {
    fn push(&mut self, text: &str, width: f32) {
        match self.lines.get_mut(self.used) {
            Some(line) => {
                line.text.clear();
                line.text.push_str(text);
                line.width = width;
            }
            None => self.lines.push(GlyphLine {
                text: text.to_string(),
                width,
            }),
        }
        self.used += 1;
    }
}

fn wrap_paragraph(
    payload: &FontPayload,
    paragraph: &str,
    font_size: u32,
    max_width: f32,
    lines: &mut LineWriter<'_>,
) {
    let mut current = String::new();
    for word in paragraph.split_whitespace() {
        let candidate = if current.is_empty() {
            word.to_string()
        } else {
            format!("{current} {word}")
        };
        let candidate_width = measure_line(payload, &candidate, font_size);
        if !current.is_empty() && candidate_width > max_width {
            let width = measure_line(payload, &current, font_size);
            lines.push(&current, width);
            current = word.to_string();
        } else {
            current = candidate;
        }
    }
    let width = measure_line(payload, &current, font_size);
    lines.push(&current, width);
}

pub(crate) fn measure_line(payload: &FontPayload, text: &str, font_size: u32) -> f32 {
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
            .and_then(|left| font_data.horizontal_kern(left, ch, font_size))
            .unwrap_or(0.0);
        width += kerning + font_data.advance_width(ch, font_size);
        last = Some(ch);
    }
    width
}
