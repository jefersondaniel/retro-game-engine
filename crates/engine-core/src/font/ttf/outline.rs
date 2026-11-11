//! A glyph's outline, read from the font file when the glyph is drawn, and
//! the coverage of its pixels.
//!
//! The outline is scaled without hinting, so letters keep the shapes and
//! widths their design gives at any size. Its pixels span the glyph's box in
//! the font, each side rounded outwards to a whole pixel, and each pixel
//! holds how much of it the outline covers.

use ab_glyph_rasterizer::{point, Point, Rasterizer};
use skrifa::instance::{LocationRef, Size};
use skrifa::outline::{DrawSettings, OutlinePen};
use skrifa::{FontRef, GlyphId, MetadataProvider};

use super::GlyphMetrics;

/// The whole pixels a glyph's box covers at a scale.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct PixelBox {
    /// The left and bottom of its pixels, y upwards.
    xmin: i32,
    ymin: i32,
    width: usize,
    height: usize,
}

impl PixelBox {
    pub(super) fn metrics(self, advance_width: f32) -> GlyphMetrics {
        GlyphMetrics {
            xmin: self.xmin,
            ymin: self.ymin,
            width: self.width,
            height: self.height,
            advance_width,
        }
    }
}

/// The whole pixels glyph `id`'s box covers at `scale` pixels a font unit:
/// none for a glyph without an outline.
pub(super) fn pixel_box(font: &FontRef<'_>, id: GlyphId, scale: f32) -> Option<PixelBox> {
    let bounds = font
        .glyph_metrics(Size::unscaled(), LocationRef::default())
        .bounds(id)?;
    let (left, right) = (bounds.x_min * scale, bounds.x_max * scale);
    let (bottom, top) = (bounds.y_min * scale, bounds.y_max * scale);
    if left >= right || bottom >= top {
        return None;
    }
    let xmin = left.floor() as i32;
    let ymin = bottom.floor() as i32;
    Some(PixelBox {
        xmin,
        ymin,
        width: (right.ceil() as i32 - xmin) as usize,
        height: (top.ceil() as i32 - ymin) as usize,
    })
}

/// Glyph `id` drawn at `scale` pixels a font unit: its pixels, and how much
/// of each its outline covers, from 0 to 255, row by row from the top.
pub(super) fn rasterize(
    font: &FontRef<'_>,
    id: GlyphId,
    scale: f32,
) -> Option<(PixelBox, Vec<u8>)> {
    let pixels = pixel_box(font, id, scale)?;
    let glyph = font.outline_glyphs().get(id)?;
    let mut pen = CoveragePen {
        rasterizer: Rasterizer::new(pixels.width, pixels.height),
        // Outline points come in font units, y upwards: the pen moves them
        // into the box's pixels, y downwards from its top row.
        scale,
        left: pixels.xmin as f32,
        top: pixels.ymin as f32 + pixels.height as f32,
        start: point(0.0, 0.0),
        last: point(0.0, 0.0),
    };
    glyph
        .draw(
            DrawSettings::unhinted(Size::unscaled(), LocationRef::default()),
            &mut pen,
        )
        .ok()?;
    let mut coverage = vec![0; pixels.width * pixels.height];
    pen.rasterizer.for_each_pixel(|index, covered| {
        coverage[index] = (covered.clamp(0.0, 1.0) * f32::from(u8::MAX)).round() as u8;
    });
    Some((pixels, coverage))
}

/// Draws an outline's curves into a rasterizer, which adds up how much of
/// each pixel they enclose.
struct CoveragePen {
    rasterizer: Rasterizer,
    scale: f32,
    left: f32,
    top: f32,
    /// Where the current contour began, and where the pen is.
    start: Point,
    last: Point,
}

impl CoveragePen {
    fn pixel(&self, x: f32, y: f32) -> Point {
        point(x * self.scale - self.left, self.top - y * self.scale)
    }
}

impl OutlinePen for CoveragePen {
    fn move_to(&mut self, x: f32, y: f32) {
        self.start = self.pixel(x, y);
        self.last = self.start;
    }

    fn line_to(&mut self, x: f32, y: f32) {
        let to = self.pixel(x, y);
        self.rasterizer.draw_line(self.last, to);
        self.last = to;
    }

    fn quad_to(&mut self, control_x: f32, control_y: f32, x: f32, y: f32) {
        let control = self.pixel(control_x, control_y);
        let to = self.pixel(x, y);
        self.rasterizer.draw_quad(self.last, control, to);
        self.last = to;
    }

    fn curve_to(
        &mut self,
        first_control_x: f32,
        first_control_y: f32,
        second_control_x: f32,
        second_control_y: f32,
        x: f32,
        y: f32,
    ) {
        let first = self.pixel(first_control_x, first_control_y);
        let second = self.pixel(second_control_x, second_control_y);
        let to = self.pixel(x, y);
        self.rasterizer.draw_cubic(self.last, first, second, to);
        self.last = to;
    }

    fn close(&mut self) {
        if self.last != self.start {
            self.rasterizer.draw_line(self.last, self.start);
        }
        self.last = self.start;
    }
}
