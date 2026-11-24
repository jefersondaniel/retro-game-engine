//! Which frame pixels a quad covers, and which texel each of them samples.
//!
//! A quad is a parallelogram: its texture coordinates change by a constant
//! amount per frame pixel, across the whole quad. So setup solves that mapping
//! once (`Quad::new`), and each scanline is one run of pixels with a starting
//! texel and a fixed step (`Quad::spans`): no per-pixel coverage test and no
//! division in the pixel loops.
//!
//! A pixel is covered when its centre is inside the quad, edges on the low
//! side of each texture axis included and the high side excluded, so quads that
//! share an edge neither overlap nor leave a gap. That is GL's rule for the
//! upright quads sprites and tiles are; a mirrored or rotated quad differs from
//! GL only on pixels whose centre is exactly on an edge.
//!
//! Setup is `f64` (hardware on the ARM targets: VFP with 32 double registers);
//! the step along a span is 16.16 fixed point.
//!
//! A scanline of a small sprite is only a few dozen pixels, so what is done
//! once a scanline matters as much as the pixel loops. Two things keep it
//! short. A quad that is not rotated or sheared covers the same columns on
//! every row, so those are solved once (`Scan::Upright`) and a row costs one
//! multiply. And nothing here divides or calls `floor`/`ceil` per row: ARMv7
//! has no rounding instruction, so those are library calls, and they measured
//! most of 500 cycles a scanline on a Cortex-A7.

use crate::source::FIXED_ONE;

/// A half-open rectangle of frame pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Area {
    pub x0: i32,
    pub y0: i32,
    pub x1: i32,
    pub y1: i32,
}

impl Area {
    pub(crate) fn intersect(self, other: Self) -> Self {
        Self {
            x0: self.x0.max(other.x0),
            y0: self.y0.max(other.y0),
            x1: self.x1.min(other.x1),
            y1: self.y1.min(other.y1),
        }
    }

    pub(crate) fn is_empty(self) -> bool {
        self.x0 >= self.x1 || self.y0 >= self.y1
    }
}

/// The texels a quad draws from: a half-open rectangle inside its texture.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Source {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

/// One scanline's run of pixels: `count` of them from `(x, y)`, the first
/// sampling fixed-point texel `(u, v)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Span {
    pub x: i32,
    pub y: i32,
    pub count: usize,
    pub u: i32,
    pub v: i32,
}

/// A quad set up for scanning. Texel coordinates are affine in the pixel
/// centre: `u = u0 + (x + ½)·u_dx + (y + ½)·u_dy`, and the same for `v`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Quad {
    area: Area,
    source: Source,
    u0: f64,
    u_dx: f64,
    u_dy: f64,
    v0: f64,
    v_dx: f64,
    v_dy: f64,
    /// `1 / u_dx` and `1 / v_dx`, or zero where the step is zero.
    u_dx_inverse: f64,
    v_dx_inverse: f64,
    /// Fixed-point texel step per pixel along a span.
    pub du: i32,
    pub dv: i32,
    scan: Scan,
}

/// How a quad's scanlines are found.
#[derive(Debug, Clone, Copy)]
enum Scan {
    /// Not rotated or sheared: every row covers the same `count` columns
    /// from `x`, the first sampling texel column `u`. Only `v` changes.
    Upright { x: i32, count: usize, u: i32 },
    /// Upright, and no column is covered.
    Nothing,
    /// Each row is solved on its own.
    Rows,
}

impl Quad {
    /// `corners` are the quad's top-left, top-right and bottom-left in frame
    /// pixels (the fourth follows). `None` when nothing can be drawn.
    pub(crate) fn new(corners: [(f64, f64); 3], source: Source, clip: Area) -> Option<Self> {
        let [(x0, y0), (x1, y1), (x2, y2)] = corners;
        let (ax, ay) = (x1 - x0, y1 - y0); // along the texture's u axis
        let (bx, by) = (x2 - x0, y2 - y0); // along its v axis
        let det = ax * by - ay * bx;
        if source.width == 0 || source.height == 0 || !det.is_finite() || det.abs() < 1e-9 {
            return None;
        }
        let (x3, y3) = (x1 + bx, y1 + by);
        let low = |a: f64, b: f64, c: f64, d: f64| a.min(b).min(c).min(d);
        let high = |a: f64, b: f64, c: f64, d: f64| a.max(b).max(c).max(d);
        // Pixels whose centre can be inside the corners' bounding box.
        let area = Area {
            x0: first_centre_at_or_after(low(x0, x1, x2, x3)),
            y0: first_centre_at_or_after(low(y0, y1, y2, y3)),
            x1: first_centre_at_or_after(high(x0, x1, x2, x3)),
            y1: first_centre_at_or_after(high(y0, y1, y2, y3)),
        }
        .intersect(clip);
        if area.is_empty() {
            return None;
        }
        // Multiply before dividing: an unscaled quad then steps exactly one
        // texel per pixel, which is what selects the copying fast paths.
        let (w, h) = (source.width as f64, source.height as f64);
        let u_dx = by * w / det;
        let u_dy = -bx * w / det;
        let v_dx = -ay * h / det;
        let v_dy = ax * h / det;
        let inverse = |step: f64| if step == 0.0 { 0.0 } else { 1.0 / step };
        let mut quad = Self {
            area,
            source,
            u0: source.x as f64 - x0 * u_dx - y0 * u_dy,
            u_dx,
            u_dy,
            v0: source.y as f64 - x0 * v_dx - y0 * v_dy,
            v_dx,
            v_dy,
            u_dx_inverse: inverse(u_dx),
            v_dx_inverse: inverse(v_dx),
            du: to_fixed(u_dx),
            dv: to_fixed(v_dx),
            scan: Scan::Rows,
        };
        if u_dy == 0.0 && v_dx == 0.0 {
            // Any row inside the source gives the columns of all of them.
            let inside_v = source.y as f64 + h * 0.5;
            quad.scan = match quad.row(0, quad.u0, inside_v) {
                Some(span) => Scan::Upright {
                    x: span.x,
                    count: span.count,
                    u: span.u,
                },
                None => Scan::Nothing,
            };
        }
        Some(quad)
    }

    /// The frame rows the quad may touch, as a half-open range.
    pub(crate) fn rows(&self) -> (i32, i32) {
        (self.area.y0, self.area.y1)
    }

    /// Call `draw` for the span of each scanline in the half-open range
    /// `rows`, top to bottom.
    pub(crate) fn spans(&self, rows: (i32, i32), mut draw: impl FnMut(Span)) {
        let rows = self.area.y0.max(rows.0)..self.area.y1.min(rows.1);
        match self.scan {
            Scan::Nothing => {}
            Scan::Upright { x, count, u } => {
                let top = (self.source.y as i32) << 16;
                let bottom = ((self.source.y + self.source.height) as i32) << 16;
                for y in rows {
                    let v = to_fixed(self.v0 + (y as f64 + 0.5) * self.v_dy);
                    if v >= top && v < bottom {
                        draw(Span { x, y, count, u, v });
                    }
                }
            }
            Scan::Rows => {
                for y in rows {
                    let centre_y = y as f64 + 0.5;
                    let u_row = self.u0 + centre_y * self.u_dy;
                    let v_row = self.v0 + centre_y * self.v_dy;
                    if let Some(span) = self.row(y, u_row, v_row) {
                        draw(span);
                    }
                }
            }
        }
    }

    /// The span of row `y`, where a pixel centred at `x + ½` samples texel
    /// `(u_row + (x + ½)·u_dx, v_row + (x + ½)·v_dx)`.
    fn row(&self, y: i32, u_row: f64, v_row: f64) -> Option<Span> {
        let (u_low, u_high) = (
            self.source.x as f64,
            (self.source.x + self.source.width) as f64,
        );
        let (v_low, v_high) = (
            self.source.y as f64,
            (self.source.y + self.source.height) as f64,
        );
        let (mut first, mut end) = (self.area.x0, self.area.x1);
        inside(
            u_row,
            self.u_dx,
            self.u_dx_inverse,
            u_low,
            u_high,
            &mut first,
            &mut end,
        );
        inside(
            v_row,
            self.v_dx,
            self.v_dx_inverse,
            v_low,
            v_high,
            &mut first,
            &mut end,
        );
        if first >= end {
            return None;
        }
        let centre_x = first as f64 + 0.5;
        let mut span = Span {
            x: first,
            y,
            count: (end - first) as usize,
            u: to_fixed(u_row + centre_x * self.u_dx),
            v: to_fixed(v_row + centre_x * self.v_dx),
        };
        // Rounding can put an end texel just outside the source; the path
        // between the ends is straight, so trimming the ends is enough.
        while span.count > 0 && !self.holds(span.u, span.v) {
            span.x += 1;
            span.u += self.du;
            span.v += self.dv;
            span.count -= 1;
        }
        while span.count > 0 {
            let steps = span.count as i64 - 1;
            let u = span.u as i64 + steps * self.du as i64;
            let v = span.v as i64 + steps * self.dv as i64;
            if self.holds_wide(u, v) {
                break;
            }
            span.count -= 1;
        }
        (span.count > 0).then_some(span)
    }

    fn holds(&self, u: i32, v: i32) -> bool {
        self.holds_wide(u as i64, v as i64)
    }

    fn holds_wide(&self, u: i64, v: i64) -> bool {
        let (x, y) = (u >> 16, v >> 16);
        x >= self.source.x as i64
            && x < (self.source.x + self.source.width) as i64
            && y >= self.source.y as i64
            && y < (self.source.y + self.source.height) as i64
    }
}

/// The first pixel whose centre is at or after `edge`.
fn first_centre_at_or_after(edge: f64) -> i32 {
    ceil(edge - 0.5)
}

/// `value` rounded down, limited to what an `i32` holds; zero for a NaN.
/// The cast truncates and saturates in one instruction where `f64::floor` is
/// a library call on ARMv7.
fn floor(value: f64) -> i32 {
    let truncated = value as i32;
    truncated.saturating_sub((truncated as f64 > value) as i32)
}

/// `value` rounded up, as `floor` rounds down.
fn ceil(value: f64) -> i32 {
    let truncated = value as i32;
    truncated.saturating_add(((truncated as f64) < value) as i32)
}

fn to_fixed(texels: f64) -> i32 {
    floor(texels * FIXED_ONE as f64)
}

/// Narrow `first..end` to the pixels where `row + (x + ½)·step` is in
/// `low..high`. `inverse` is `1 / step`.
fn inside(row: f64, step: f64, inverse: f64, low: f64, high: f64, first: &mut i32, end: &mut i32) {
    if step == 0.0 {
        if !(row >= low && row < high) {
            *end = *first;
        }
        return;
    }
    let (enter, leave) = ((low - row) * inverse - 0.5, (high - row) * inverse - 0.5);
    let (from, to) = if step > 0.0 {
        // value >= low from `enter` on, value < high before `leave`
        (ceil(enter), ceil(leave))
    } else {
        // value < high after `leave`, value >= low up to `enter`
        (
            floor(leave).saturating_add(1),
            floor(enter).saturating_add(1),
        )
    };
    *first = (*first).max(from);
    *end = (*end).min(to);
}

#[cfg(test)]
mod tests {
    use super::*;

    const WHOLE: Area = Area {
        x0: 0,
        y0: 0,
        x1: 100,
        y1: 100,
    };

    const ALL_ROWS: (i32, i32) = (0, 100);

    fn collect(quad: Option<Quad>) -> Vec<Span> {
        let mut spans = Vec::new();
        if let Some(quad) = quad {
            quad.spans(ALL_ROWS, |span| spans.push(span));
        }
        spans
    }

    fn source(width: u32, height: u32) -> Source {
        Source {
            x: 0,
            y: 0,
            width,
            height,
        }
    }

    #[test]
    fn an_unscaled_quad_covers_its_pixels_and_steps_one_texel() {
        let quad = Quad::new(
            [(10.0, 20.0), (14.0, 20.0), (10.0, 23.0)],
            source(4, 3),
            WHOLE,
        );
        assert_eq!(quad.unwrap().du, FIXED_ONE);
        assert_eq!(quad.unwrap().dv, 0);
        let spans = collect(quad);
        assert_eq!(spans.len(), 3);
        for (row, span) in spans.iter().enumerate() {
            assert_eq!((span.x, span.y, span.count), (10, 20 + row as i32, 4));
            assert_eq!((span.u >> 16, span.v >> 16), (0, row as i32));
        }
    }

    #[test]
    fn a_source_rectangle_offsets_the_texels() {
        let from = Source {
            x: 8,
            y: 16,
            width: 2,
            height: 2,
        };
        let spans = collect(Quad::new([(0.0, 0.0), (2.0, 0.0), (0.0, 2.0)], from, WHOLE));
        assert_eq!((spans[0].u >> 16, spans[0].v >> 16), (8, 16));
        assert_eq!((spans[1].u >> 16, spans[1].v >> 16), (8, 17));
    }

    #[test]
    fn a_mirrored_quad_steps_backwards_from_the_last_texel() {
        // Top-left corner on the right: the quad's u axis points left.
        let quad = Quad::new([(14.0, 0.0), (10.0, 0.0), (14.0, 2.0)], source(4, 2), WHOLE).unwrap();
        assert_eq!(quad.du, -FIXED_ONE);
        let spans = collect(Some(quad));
        assert_eq!((spans[0].x, spans[0].count, spans[0].u >> 16), (10, 4, 3));
    }

    #[test]
    fn a_quad_scaled_by_two_shows_each_texel_twice() {
        let quad = Quad::new([(0.0, 0.0), (8.0, 0.0), (0.0, 4.0)], source(4, 2), WHOLE).unwrap();
        let spans = collect(Some(quad));
        assert_eq!(spans.len(), 4);
        let texels: Vec<i32> = (0..8).map(|i| (spans[0].u + i * quad.du) >> 16).collect();
        assert_eq!(texels, [0, 0, 1, 1, 2, 2, 3, 3]);
        assert_eq!(
            [spans[0].v >> 16, spans[1].v >> 16, spans[2].v >> 16],
            [0, 0, 1]
        );
    }

    #[test]
    fn the_clip_cuts_spans_and_keeps_their_texels() {
        let clip = Area {
            x0: 12,
            y0: 21,
            x1: 13,
            y1: 100,
        };
        let spans = collect(Quad::new(
            [(10.0, 20.0), (14.0, 20.0), (10.0, 23.0)],
            source(4, 3),
            clip,
        ));
        assert_eq!(spans.len(), 2);
        assert_eq!((spans[0].x, spans[0].y, spans[0].count), (12, 21, 1));
        assert_eq!((spans[0].u >> 16, spans[0].v >> 16), (2, 1));
    }

    #[test]
    fn a_band_of_rows_gets_the_spans_the_whole_quad_would() {
        let quad = Quad::new(
            [(10.0, 20.0), (14.0, 20.0), (10.0, 26.0)],
            source(4, 6),
            WHOLE,
        )
        .unwrap();
        assert_eq!(quad.rows(), (20, 26));
        let whole = collect(Some(quad));
        let mut banded = Vec::new();
        for band in [(0, 16), (16, 22), (22, 24), (24, 40)] {
            quad.spans(band, |span| banded.push(span));
        }
        assert_eq!(banded, whole);
    }

    #[test]
    fn quads_that_share_an_edge_cover_each_pixel_once() {
        // Two quads meeting at x = 10.5, the centre of pixel 10: it goes to
        // the quad that starts there, and to that one only.
        let left = collect(Quad::new(
            [(6.5, 0.0), (10.5, 0.0), (6.5, 1.0)],
            source(4, 1),
            WHOLE,
        ));
        let right = collect(Quad::new(
            [(10.5, 0.0), (14.5, 0.0), (10.5, 1.0)],
            source(4, 1),
            WHOLE,
        ));
        assert_eq!((left[0].x, left[0].count), (6, 4));
        assert_eq!((right[0].x, right[0].count), (10, 4));
    }

    #[test]
    fn a_quarter_turn_reads_columns_as_rows() {
        // u axis pointing down, v axis pointing left: rotated 90 degrees.
        let quad = Quad::new([(4.0, 0.0), (4.0, 2.0), (0.0, 0.0)], source(2, 4), WHOLE).unwrap();
        assert_eq!((quad.du, quad.dv), (0, -FIXED_ONE));
        let spans = collect(Some(quad));
        assert_eq!(spans.len(), 2);
        assert_eq!(
            (spans[0].count, spans[0].u >> 16, spans[0].v >> 16),
            (4, 0, 3)
        );
        assert_eq!(spans[1].u >> 16, 1);
    }

    #[test]
    fn a_rotated_quad_never_samples_outside_its_source() {
        let (width, height) = (16u32, 8u32);
        for step in 0..64 {
            let angle = step as f64 * 0.1;
            let (sin, cos) = angle.sin_cos();
            let origin = (50.3, 50.7);
            let across = (width as f64 * 1.5 * cos, width as f64 * 1.5 * sin);
            let down = (-(height as f64) * 0.75 * sin, height as f64 * 0.75 * cos);
            let corners = [
                origin,
                (origin.0 + across.0, origin.1 + across.1),
                (origin.0 + down.0, origin.1 + down.1),
            ];
            let quad = Quad::new(corners, source(width, height), WHOLE).unwrap();
            let mut pixels = 0usize;
            quad.spans(ALL_ROWS, |span| {
                pixels += span.count;
                for i in [0, span.count as i64 - 1] {
                    let u = (span.u as i64 + i * quad.du as i64) >> 16;
                    let v = (span.v as i64 + i * quad.dv as i64) >> 16;
                    assert!((0..width as i64).contains(&u) && (0..height as i64).contains(&v));
                }
            });
            // Its area is 24 x 6 pixels whatever the angle.
            assert!(
                (120..=168).contains(&pixels),
                "angle {angle}: {pixels} pixels"
            );
        }
    }

    #[test]
    fn rounding_matches_the_library_at_and_around_whole_numbers() {
        for value in [
            -3.0,
            -2.5,
            -2.0,
            -0.5,
            -0.0,
            0.0,
            0.25,
            1.0,
            1.5,
            7.999999,
            1e6 + 0.5,
        ] {
            assert_eq!(floor(value), value.floor() as i32, "floor({value})");
            assert_eq!(ceil(value), value.ceil() as i32, "ceil({value})");
        }
        assert_eq!((floor(1e300), ceil(1e300)), (i32::MAX, i32::MAX));
        assert_eq!((floor(-1e300), ceil(-1e300)), (i32::MIN, i32::MIN));
        assert_eq!((floor(f64::NAN), ceil(f64::NAN)), (0, 0));
    }

    /// An upright quad takes the shortcut; the same quad solved row by row
    /// must give the same spans, at every position and scale.
    #[test]
    fn the_upright_shortcut_matches_solving_each_row() {
        for (x, y) in [(10.0, 20.0), (10.5, 20.5), (1.25, 91.75), (10.49, 20.51)] {
            for (width, height) in [(4.0, 3.0), (-4.0, 3.0), (10.0, -7.5), (2.2, 9.9)] {
                let corners = [(x, y), (x + width, y), (x, y + height)];
                let quad = Quad::new(corners, source(4, 3), WHOLE).unwrap();
                assert!(!matches!(quad.scan, Scan::Rows));
                let by_row = Quad {
                    scan: Scan::Rows,
                    ..quad
                };
                assert_eq!(
                    collect(Some(quad)),
                    collect(Some(by_row)),
                    "at ({x}, {y}), {width} by {height}"
                );
            }
        }
    }

    #[test]
    fn degenerate_quads_draw_nothing() {
        assert!(Quad::new([(0.0, 0.0), (0.0, 0.0), (0.0, 0.0)], source(4, 4), WHOLE).is_none());
        assert!(Quad::new([(0.0, 0.0), (4.0, 0.0), (0.0, 4.0)], source(0, 4), WHOLE).is_none());
        assert!(Quad::new(
            [(200.0, 0.0), (204.0, 0.0), (200.0, 4.0)],
            source(4, 4),
            WHOLE
        )
        .is_none());
    }
}
