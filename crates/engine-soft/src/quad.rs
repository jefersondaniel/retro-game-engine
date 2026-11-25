//! Which frame pixels a quad covers, and which texel each of them samples.
//!
//! A quad is a parallelogram: its texture coordinates change by a constant
//! amount per frame pixel, across the whole quad. So setup solves that mapping
//! once (`Quad::new`), and each scanline is one run of pixels with a starting
//! texel and a fixed step (`Quad::spans`): no per-pixel coverage test and no
//! division in the pixel loops.
//!
//! Coverage is decided by the quad's shape on the frame, never by which way
//! its texture runs: a pixel is covered when its centre is inside the quad,
//! with a centre exactly on an edge going to the quad on its right or below
//! (GL's top-left rule). Quads that share an edge therefore neither overlap
//! nor leave a gap, mirrored or not. Corners are first moved to the nearest
//! 1/256 of a pixel, as a GPU does: a corner the engine computed as 2.5000002
//! is the 2.5 the game meant, and the rule above then gives the pixel centred
//! there to the right quad instead of to whichever way the last bit fell.
//! A quad whose sides run along the frame's axes (upright, mirrored or turned
//! by quarter turns: nearly every sprite, tile and glyph) covers exactly its
//! bounding box (`Scan::Boxed`). A rotated or sheared quad solves each row in
//! `f64` and then settles the pixels at its ends with integer edge functions
//! (`Edges`), which are exact: on a grid, centres exactly on a slanted edge
//! are common, and the last bit of a division must not decide them.
//!
//! Sampling is nearest. A texel coordinate that falls exactly between two
//! texels takes the one further into the quad, so a mirrored quad shows the
//! same texels as the upright one, reversed. Coordinates step in 32.32 fixed
//! point: over a 4096-pixel span the error stays under a millionth of a texel,
//! where 16.16 moved a texel boundary by dozens of pixels on a long stretch.
//! A span whose end texels still round to outside the source says so
//! (`Span::inside`) and is read with clamping instead of being cut short.
//!
//! A scanline of a small sprite is only a few dozen pixels, so what is done
//! once a scanline matters as much as the pixel loops. A boxed quad covers
//! the same columns on every row and steps its texel row in integers, so a
//! row costs two additions. Nothing here divides or calls `floor`/`ceil` per
//! row: ARMv7 has no rounding instruction, so those are library calls, and
//! they measured most of 500 cycles a scanline on a Cortex-A7.

use crate::source::{Fixed, FIXED_ONE, FIXED_SHIFT};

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

impl Source {
    /// Whether the fixed-point texel `(u, v)` is one of these.
    fn holds(&self, u: Fixed, v: Fixed) -> bool {
        let (x, y) = (u >> FIXED_SHIFT, v >> FIXED_SHIFT);
        x >= self.x as i64
            && x < self.x as i64 + self.width as i64
            && y >= self.y as i64
            && y < self.y as i64 + self.height as i64
    }
}

/// One scanline's run of pixels: `count` of them from `(x, y)`, the first
/// sampling fixed-point texel `(u, v)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Span {
    pub x: i32,
    pub y: i32,
    pub count: usize,
    pub u: Fixed,
    pub v: Fixed,
    /// The first and the last texel are in the source, and so are all those
    /// between. When false, the reader must clamp each texel to the source.
    pub inside: bool,
}

/// A quad set up for scanning.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Quad {
    /// The pixels whose centre is in the corners' bounding box and the clip.
    area: Area,
    source: Source,
    /// Fixed-point texel step per pixel along a span.
    pub du: Fixed,
    pub dv: Fixed,
    scan: Scan,
}

/// How a quad's scanlines are found.
#[derive(Debug, Clone, Copy)]
enum Scan {
    /// Sides along the frame's axes: every pixel of `area` is covered. `u`
    /// and `v` are the texel of the area's first pixel, and each row down
    /// adds `u_row` and `v_row`.
    Boxed {
        u: Fixed,
        v: Fixed,
        u_row: Fixed,
        v_row: Fixed,
        inside: bool,
    },
    /// Each row is solved on its own.
    Rows(Slanted),
}

/// A rotated or sheared quad. Texel coordinates are affine in the pixel
/// centre: `u = u0 + (x + ½)·u_dx + (y + ½)·u_dy`, and the same for `v`.
#[derive(Debug, Clone, Copy)]
struct Slanted {
    u0: f64,
    u_dx: f64,
    u_dy: f64,
    v0: f64,
    v_dx: f64,
    v_dy: f64,
    /// `1 / u_dx` and `1 / v_dx`, or zero where the step is zero.
    u_dx_inverse: f64,
    v_dx_inverse: f64,
    /// The same mapping in fixed point, for sampling: the texel of pixel
    /// (0, 0), and the step per row. The step per pixel is `Quad::du`, `dv`.
    u_origin: Fixed,
    v_origin: Fixed,
    u_row: Fixed,
    v_row: Fixed,
    /// Exact coverage, when the corners are small enough for it.
    edges: Option<Edges>,
    /// Whether every texel coordinate over the quad fits fixed point; a span
    /// of a quad where one does not is never `inside`.
    bounded: bool,
}

/// A parallelogram's coverage in integers, in units of 1/256 pixel.
///
/// Two edge functions, each zero on one edge and `extent` (twice the area) on
/// the opposite one, linear in the pixel: `base + along·x + down·y`. A pixel
/// is covered when both are within their limits, which hold the top-left rule:
/// an edge that keeps the centres on it has limit 0 or `extent`, one that
/// gives them away has 1 or `extent − 1`.
#[derive(Debug, Clone, Copy)]
struct Edges {
    functions: [EdgeFunction; 2],
}

#[derive(Debug, Clone, Copy)]
struct EdgeFunction {
    base: i64,
    along: i64,
    down: i64,
    least: i64,
    most: i64,
}

impl Edges {
    /// `origin`, `a` and `b` are the quad's first corner and its two sides,
    /// in pixels on the subpixel grid. `None` when they are too large for
    /// the products to fit; the `f64` solution then stands.
    fn new(origin: (f64, f64), a: (f64, f64), b: (f64, f64)) -> Option<Self> {
        let small = |(x, y): (f64, f64)| x.abs() < SNAPPED_BELOW && y.abs() < SNAPPED_BELOW;
        // Every corner must be one that `snap` put on the grid, or a side
        // is not a whole number of subpixels and the cast below drops part.
        let corners = [
            origin,
            (origin.0 + a.0, origin.1 + a.1),
            (origin.0 + b.0, origin.1 + b.1),
        ];
        if !(corners.into_iter().all(small) && small(a) && small(b)) {
            return None;
        }
        let grid = |(x, y): (f64, f64)| ((x * SUBPIXELS) as i64, (y * SUBPIXELS) as i64);
        let (origin, a, b) = (grid(origin), grid(a), grid(b));
        let det = a.0 * b.1 - a.1 * b.0;
        if det == 0 {
            return None;
        }
        // Walk the corners clockwise on the frame, whichever way the texture
        // runs, so that the inside is where both functions are positive.
        let sign = det.signum();
        let keeps = |(x, y): (i64, i64)| y < 0 || (y == 0 && x > 0);
        let function = |side: (i64, i64), through: (i64, i64)| {
            let side = (side.0 * sign, side.1 * sign);
            // cross(side, centre − through) for the centre of pixel (x, y).
            let half = SUBPIXELS as i64 / 2;
            EdgeFunction {
                base: side.0 * (half - through.1) - side.1 * (half - through.0),
                along: -side.1 * SUBPIXELS as i64,
                down: side.0 * SUBPIXELS as i64,
                least: !keeps(side) as i64,
                most: det.abs() - !keeps((-side.0, -side.1)) as i64,
            }
        };
        Some(Self {
            functions: [
                function(a, origin),
                function(b, (origin.0 + a.0, origin.1 + a.1)),
            ],
        })
    }

    /// Correct `first..end`, an estimate of the covered pixels of row `y`
    /// that is at most a pixel out at each end, within `low..high`.
    fn settle(&self, y: i32, (low, high): (i32, i32), first: &mut i32, end: &mut i32) {
        let rows = self
            .functions
            .map(|function| function.base + function.down * y as i64);
        let covered = |x: i32| {
            (0..2).all(|index| {
                let function = &self.functions[index];
                let value = rows[index] + function.along * x as i64;
                value >= function.least && value <= function.most
            })
        };
        *first = (*first).clamp(low, high);
        *end = (*end).clamp(*first, high);
        // The covered pixels of a row are one run, so each end is found by
        // stepping it out while pixels are covered, then in while they are not.
        while *first > low && covered(*first - 1) {
            *first -= 1;
        }
        while *end < high && covered(*end) {
            *end += 1;
        }
        while *first < *end && !covered(*first) {
            *first += 1;
        }
        while *end > *first && !covered(*end - 1) {
            *end -= 1;
        }
        if *first >= *end {
            // The steps above start from the estimate, and find a run only
            // if it touches the estimate. An estimate that came out empty
            // may lie beside a run it missed (a sliver of a quad far from
            // the frame's origin loses that much precision), so here the
            // run is solved outright.
            (*first, *end) = self.solve(rows, (low, high));
        }
    }

    /// The pixels `first..end` of `low..high` that both functions hold in a
    /// row, from their values `rows` at pixel 0: each bounds `x` from both
    /// sides, by division. Exact, and only for the rows `settle` cannot step
    /// to: four 64-bit divisions are a few hundred cycles on ARMv7.
    fn solve(&self, rows: [i64; 2], (low, high): (i32, i32)) -> (i32, i32) {
        let (mut first, mut last) = (low as i64, high as i64 - 1);
        for (function, row) in self.functions.iter().zip(rows) {
            // least <= row + along * x <= most
            let (least, most) = (function.least - row, function.most - row);
            match function.along {
                0 if least > 0 || most < 0 => return (low, low),
                0 => {}
                along if along > 0 => {
                    first =
                        first.max(least.div_euclid(along) + (least.rem_euclid(along) != 0) as i64);
                    last = last.min(most.div_euclid(along));
                }
                along => {
                    // Dividing by a negative turns the bounds round.
                    let (least, most, along) = (-most, -least, -along);
                    first =
                        first.max(least.div_euclid(along) + (least.rem_euclid(along) != 0) as i64);
                    last = last.min(most.div_euclid(along));
                }
            }
        }
        if first > last {
            (low, low)
        } else {
            (first as i32, last as i32 + 1)
        }
    }
}

impl Quad {
    /// `corners` are the quad's top-left, top-right and bottom-left in frame
    /// pixels (the fourth follows). `None` when nothing can be drawn.
    pub(crate) fn new(corners: [(f64, f64); 3], source: Source, clip: Area) -> Option<Self> {
        Self::build(corners, source, clip, true)
    }

    /// `boxed` false solves every quad row by row, for the tests that compare
    /// the two.
    fn build(corners: [(f64, f64); 3], source: Source, clip: Area, boxed: bool) -> Option<Self> {
        let [(x0, y0), (x1, y1), (x2, y2)] = corners.map(|(x, y)| (snap(x), snap(y)));
        let (ax, ay) = (x1 - x0, y1 - y0); // along the texture's u axis
        let (bx, by) = (x2 - x0, y2 - y0); // along its v axis
        let det = ax * by - ay * bx;
        if source.width == 0 || source.height == 0 || !det.is_finite() || det.abs() < 1e-9 {
            return None;
        }
        let (x3, y3) = (x1 + bx, y1 + by);
        let low = |a: f64, b: f64, c: f64, d: f64| a.min(b).min(c).min(d);
        let high = |a: f64, b: f64, c: f64, d: f64| a.max(b).max(c).max(d);
        // Pixels whose centre is in the corners' bounding box, the low edges
        // included and the high ones not.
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
        let (w, h) = (source.width as f64, source.height as f64);
        let upright = ay == 0.0 && bx == 0.0;
        let turned = ax == 0.0 && by == 0.0;
        // Texels per pixel along and down the frame. Multiply before
        // dividing: an unscaled quad then steps exactly one texel.
        let (u_dx, u_dy, v_dx, v_dy) = if boxed && upright {
            let (columns, rows) = ((area.x0, area.x1), (area.y0, area.y1));
            (
                boxed_step(w, ax, x0, columns),
                0.0,
                0.0,
                boxed_step(h, by, y0, rows),
            )
        } else if boxed && turned {
            let (columns, rows) = ((area.x0, area.x1), (area.y0, area.y1));
            (
                0.0,
                boxed_step(w, ay, y0, rows),
                boxed_step(h, bx, x0, columns),
                0.0,
            )
        } else {
            (by * w / det, -bx * w / det, -ay * h / det, ax * h / det)
        };
        // A coordinate exactly between two texels takes the lower one, which
        // is the one further into the quad when the coordinate rises across
        // it. Where it falls, the smallest step back makes that true too.
        let falls = |dx: f64, dy: f64| (dx < 0.0 || (dx == 0.0 && dy < 0.0)) as Fixed;
        // The texel coordinate of the centre of pixel (x, y).
        let at = |x: i32, y: i32| {
            let (cx, cy) = (x as f64 + 0.5 - x0, y as f64 + 0.5 - y0);
            (
                to_fixed(source.x as f64 + cx * u_dx + cy * u_dy).saturating_sub(falls(u_dx, u_dy)),
                to_fixed(source.y as f64 + cx * v_dx + cy * v_dy).saturating_sub(falls(v_dx, v_dy)),
            )
        };
        if boxed && (upright || turned) {
            let (u, v) = at(area.x0, area.y0);
            let (du, dv) = (step_to_fixed(u_dx), step_to_fixed(v_dx));
            let (u_row, v_row) = (step_to_fixed(u_dy), step_to_fixed(v_dy));
            // Each coordinate changes along one axis only, and steadily, so
            // the first and the last pixel sample its extremes.
            let across = (area.x1 - area.x0 - 1) as Fixed;
            let down = (area.y1 - area.y0 - 1) as Fixed;
            let last = |first: Fixed, along: Fixed, per_row: Fixed| {
                let step = if along != 0 {
                    along.saturating_mul(across)
                } else {
                    per_row.saturating_mul(down)
                };
                first.saturating_add(step)
            };
            let inside = source.holds(u, v) && source.holds(last(u, du, u_row), last(v, dv, v_row));
            return Some(Self {
                area,
                source,
                du,
                dv,
                scan: Scan::Boxed {
                    u,
                    v,
                    u_row,
                    v_row,
                    inside,
                },
            });
        }
        let inverse = |step: f64| if step == 0.0 { 0.0 } else { 1.0 / step };
        // Whether every texel coordinate over the quad's pixels fits the
        // fixed-point form with room to step: true of any quad worth the
        // name. One it is not true of is drawn a clamped texel at a time.
        let fits = |origin: f64, dx: f64, dy: f64| {
            let (wide, high) = ((area.x1 - area.x0) as f64, (area.y1 - area.y0) as f64);
            let start =
                origin + (area.x0 as f64 + 0.5 - x0) * dx + (area.y0 as f64 + 0.5 - y0) * dy;
            let reach = start.abs() + (wide * dx).abs() + (high * dy).abs();
            reach < (1u64 << 30) as f64
        };
        let bounded = fits(source.x as f64, u_dx, u_dy) && fits(source.y as f64, v_dx, v_dy);
        // The mapping is anchored at the corner of the quad's own pixels,
        // not of the frame: for a sliver of a quad with thousands of texels
        // to the pixel, the coordinate at the frame's corner does not fit.
        let (u_origin, v_origin) = at(area.x0, area.y0);
        Some(Self {
            area,
            source,
            du: step_to_fixed(u_dx),
            dv: step_to_fixed(v_dx),
            scan: Scan::Rows(Slanted {
                u0: source.x as f64 - x0 * u_dx - y0 * u_dy,
                u_dx,
                u_dy,
                v0: source.y as f64 - x0 * v_dx - y0 * v_dy,
                v_dx,
                v_dy,
                u_dx_inverse: inverse(u_dx),
                v_dx_inverse: inverse(v_dx),
                u_origin,
                v_origin,
                u_row: step_to_fixed(u_dy),
                v_row: step_to_fixed(v_dy),
                edges: Edges::new((x0, y0), (ax, ay), (bx, by)),
                bounded,
            }),
        })
    }

    /// The pixels of the frame the quad may touch: at least those it covers.
    pub(crate) fn pixels(&self) -> i64 {
        (self.area.x1 - self.area.x0) as i64 * (self.area.y1 - self.area.y0) as i64
    }

    /// Whether the quad covers every pixel of the frame rows `rows` of a
    /// frame `width` pixels wide.
    pub(crate) fn covers(&self, rows: (i32, i32), width: i32) -> bool {
        let area = self.area;
        matches!(self.scan, Scan::Boxed { .. })
            && area.x0 <= 0
            && area.x1 >= width
            && area.y0 <= rows.0
            && area.y1 >= rows.1
    }

    /// The frame rows the quad may touch, as a half-open range.
    pub(crate) fn rows(&self) -> (i32, i32) {
        (self.area.y0, self.area.y1)
    }

    pub(crate) fn source(&self) -> Source {
        self.source
    }

    /// Whether every span is `inside` and starts at the same column, so that
    /// a quad stepping one texel a pixel can read texture rows where they are.
    pub(crate) fn is_boxed_inside(&self) -> bool {
        matches!(self.scan, Scan::Boxed { inside: true, .. })
    }

    /// Call `draw` for the span of each scanline in the half-open range
    /// `rows`, top to bottom.
    #[inline(always)]
    pub(crate) fn spans(&self, rows: (i32, i32), mut draw: impl FnMut(Span)) {
        let (first, end) = (self.area.y0.max(rows.0), self.area.y1.min(rows.1));
        if first >= end {
            return;
        }
        match self.scan {
            Scan::Boxed {
                u,
                v,
                u_row,
                v_row,
                inside,
            } => {
                let down = (first - self.area.y0) as Fixed;
                let mut u = u.wrapping_add(u_row.wrapping_mul(down));
                let mut v = v.wrapping_add(v_row.wrapping_mul(down));
                let (x, count) = (self.area.x0, (self.area.x1 - self.area.x0) as usize);
                for y in first..end {
                    draw(Span {
                        x,
                        y,
                        count,
                        u,
                        v,
                        inside,
                    });
                    u = u.wrapping_add(u_row);
                    v = v.wrapping_add(v_row);
                }
            }
            Scan::Rows(ref slanted) => {
                for y in first..end {
                    if let Some(span) = self.row(slanted, y) {
                        draw(span);
                    }
                }
            }
        }
    }

    /// The span of row `y` of a slanted quad.
    #[inline(never)]
    fn row(&self, slanted: &Slanted, y: i32) -> Option<Span> {
        let centre_y = y as f64 + 0.5;
        let u_line = slanted.u0 + centre_y * slanted.u_dy;
        let v_line = slanted.v0 + centre_y * slanted.v_dy;
        let (u_low, u_high) = (
            self.source.x as f64,
            (self.source.x + self.source.width) as f64,
        );
        let (v_low, v_high) = (
            self.source.y as f64,
            (self.source.y + self.source.height) as f64,
        );
        let (mut first, mut end) = (self.area.x0, self.area.x1);
        within(
            u_line,
            (slanted.u_dx, slanted.u_dx_inverse, slanted.u_dy > 0.0),
            (u_low, u_high),
            &mut first,
            &mut end,
        );
        within(
            v_line,
            (slanted.v_dx, slanted.v_dx_inverse, slanted.v_dy > 0.0),
            (v_low, v_high),
            &mut first,
            &mut end,
        );
        if let Some(edges) = &slanted.edges {
            edges.settle(y, (self.area.x0, self.area.x1), &mut first, &mut end);
        }
        if first >= end {
            return None;
        }
        let count = (end - first) as usize;
        let steps = count as Fixed - 1;
        // From the corner the origin is the coordinate of.
        let (x, y_wide) = ((first - self.area.x0) as Fixed, (y - self.area.y0) as Fixed);
        let u = slanted
            .u_origin
            .wrapping_add(self.du.wrapping_mul(x))
            .wrapping_add(slanted.u_row.wrapping_mul(y_wide));
        let v = slanted
            .v_origin
            .wrapping_add(self.dv.wrapping_mul(x))
            .wrapping_add(slanted.v_row.wrapping_mul(y_wide));
        // Where the fixed-point walk cannot be trusted, the first pixel's
        // texel is worked out directly: such a span is a pixel or two of a
        // sliver, and this is the texel under its centre.
        let (u, v) = match slanted.bounded {
            true => (u, v),
            false => {
                let centre_x = first as f64 + 0.5;
                // With the tie rule of setup: where a coordinate falls, one
                // exactly on a texel's edge is the texel below's.
                let falls = |dx: f64, dy: f64| (dx < 0.0 || (dx == 0.0 && dy < 0.0)) as Fixed;
                (
                    to_fixed(u_line + centre_x * slanted.u_dx)
                        .saturating_sub(falls(slanted.u_dx, slanted.u_dy)),
                    to_fixed(v_line + centre_x * slanted.v_dx)
                        .saturating_sub(falls(slanted.v_dx, slanted.v_dy)),
                )
            }
        };
        let inside = slanted.bounded
            && self.source.holds(u, v)
            && self.source.holds(
                u.saturating_add(self.du.saturating_mul(steps)),
                v.saturating_add(self.dv.saturating_mul(steps)),
            );
        Some(Span {
            x: first,
            y,
            count,
            u,
            v,
            inside,
        })
    }
}

/// The first pixel whose centre is at or after `edge`.
fn first_centre_at_or_after(edge: f64) -> i32 {
    ceil(edge - 0.5)
}

/// `value` rounded up, limited to what an `i32` holds; zero for a NaN. The
/// cast truncates and saturates in one instruction where `f64::ceil` is a
/// library call on ARMv7.
fn ceil(value: f64) -> i32 {
    let truncated = value as i32;
    truncated.saturating_add(((truncated as f64) < value) as i32)
}

/// A texel coordinate in fixed point, rounded down; saturating.
///
/// Whole part and fraction are converted apart, each with a 32-bit cast that
/// is one instruction: a cast between `f64` and `i64` is a library call on
/// ARMv7, and setup makes six of these a quad.
pub(crate) fn to_fixed(texels: f64) -> Fixed {
    const LIMIT: f64 = (1u64 << 31) as f64;
    if texels.is_nan() {
        return 0;
    }
    if texels < -LIMIT {
        return Fixed::MIN;
    }
    if texels >= LIMIT {
        return Fixed::MAX;
    }
    let truncated = texels as i32;
    let whole = truncated - (truncated as f64 > texels) as i32;
    // In 0..1, so the cast keeps the 32 bits below the point.
    let fraction = ((texels - whole as f64) * FIXED_ONE as f64) as u32;
    ((whole as Fixed) << FIXED_SHIFT) | fraction as Fixed
}

/// A texel step in fixed point, rounded to nearest so that its error does not
/// lean one way along a span; saturating.
pub(crate) fn step_to_fixed(texels: f64) -> Fixed {
    to_fixed(texels + 0.5 / FIXED_ONE as f64)
}

/// A corner coordinate moved to the nearest 1/256 of a pixel.
fn snap(pixels: f64) -> f64 {
    // Past what the cast holds the coordinate is left alone: such a quad is
    // clipped to nothing or to an edge that the last bits do not move.
    if pixels.abs() < SNAPPED_BELOW {
        let scaled = pixels * SUBPIXELS + 0.5;
        let truncated = scaled as i32;
        (truncated - (truncated as f64 > scaled) as i32) as f64 / SUBPIXELS
    } else {
        pixels
    }
}

const SUBPIXELS: f64 = 256.0;

/// Coordinates below this are snapped, and are then whole subpixels that an
/// `i32` holds; the exact edge arithmetic is for quads all inside it.
const SNAPPED_BELOW: f64 = 4_000_000.0;

/// The texel step of a boxed quad that shows `texels` texels along `pixels`
/// frame pixels (negative when mirrored), from the corner at `corner`, over
/// the pixels `first..end` that are drawn.
///
/// A side within one subpixel of the texel count steps exactly one texel
/// where that shows the same texels. Corners arrive as `f32` sums, so a
/// sprite drawn at its own size at a fractional position can snap to 32
/// pixels and 1/256 as easily as to 32; it must still take the paths that
/// read texture rows where they are.
///
/// "Where that shows the same texels" is checked at the first and the last
/// pixel: the difference between the true coordinate and the unit one grows
/// steadily along the side, so if both ends pick the same texel either way,
/// every pixel between does. It fails only for a sprite whose pixel centres
/// fall on texel boundaries (one placed at a half pixel), where a whole row
/// can turn on the last bit; that one keeps its true step and is fetched.
fn boxed_step(texels: f64, pixels: f64, corner: f64, (first, end): (i32, i32)) -> f64 {
    let unit = 1f64.copysign(pixels);
    if pixels.abs() == texels {
        return unit;
    }
    let exact = texels / pixels;
    if (pixels.abs() - texels).abs() > 1.0 / SUBPIXELS {
        return exact;
    }
    // The texel, from the source's first, that a pixel shows under a step:
    // the coordinate rounded down, or by the tie rule of `falls` where it
    // falls. Whole numbers of at most a few thousand, exact in `f64`.
    let texel = |pixel: i32, step: f64| {
        let at = (pixel as f64 + 0.5 - corner) * step;
        match step < 0.0 {
            true => at.ceil() - 1.0,
            false => at.floor(),
        }
    };
    let same = |pixel: i32| texel(pixel, exact) == texel(pixel, unit);
    match same(first) && same(end - 1) {
        true => unit,
        false => exact,
    }
}

/// Narrow `first..end` to the pixels of a row whose centre is between the two
/// edges of the quad where the value `line + (x + ½)·step` is `low` and
/// `high`. `step` is `(step, 1 / step, whether the value rises down the
/// frame)`. A centre exactly on an edge belongs to the quad when the edge is
/// its left one, or its top one where the edges are level.
fn within(line: f64, step: (f64, f64, bool), range: (f64, f64), first: &mut i32, end: &mut i32) {
    let (step, inverse, rises_down) = step;
    let (low, high) = range;
    if step == 0.0 {
        let held = if rises_down {
            line >= low && line < high
        } else {
            line > low && line <= high
        };
        if !held {
            *end = *first;
        }
        return;
    }
    // Where the centre crosses each edge; the quad is between the two.
    let (at_low, at_high) = ((low - line) * inverse - 0.5, (high - line) * inverse - 0.5);
    let (left, right) = if step > 0.0 {
        (at_low, at_high)
    } else {
        (at_high, at_low)
    };
    *first = (*first).max(ceil(left));
    *end = (*end).min(ceil(right));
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

    /// The texel of the span's pixel `index`.
    fn texel(quad: &Quad, span: &Span, index: usize) -> (i64, i64) {
        (
            (span.u + index as Fixed * quad.du) >> FIXED_SHIFT,
            (span.v + index as Fixed * quad.dv) >> FIXED_SHIFT,
        )
    }

    /// The texel columns a one-row span reads, left to right.
    fn columns(quad: Option<Quad>) -> (i32, Vec<i64>) {
        let quad = quad.unwrap();
        let spans = collect(Some(quad));
        assert!(spans[0].inside);
        let texels = (0..spans[0].count)
            .map(|index| texel(&quad, &spans[0], index).0)
            .collect();
        (spans[0].x, texels)
    }

    #[test]
    fn an_unscaled_quad_covers_its_pixels_and_steps_one_texel() {
        let quad = Quad::new(
            [(10.0, 20.0), (14.0, 20.0), (10.0, 23.0)],
            source(4, 3),
            WHOLE,
        )
        .unwrap();
        assert_eq!((quad.du, quad.dv), (FIXED_ONE, 0));
        assert!(quad.is_boxed_inside());
        let spans = collect(Some(quad));
        assert_eq!(spans.len(), 3);
        for (row, span) in spans.iter().enumerate() {
            assert_eq!((span.x, span.y, span.count), (10, 20 + row as i32, 4));
            assert_eq!(texel(&quad, span, 0), (0, row as i64));
        }
    }

    /// A sprite at a fractional position whose corners, summed in `f32`, come
    /// out a hair off its size still steps exactly one texel.
    #[test]
    fn a_size_a_hair_off_still_steps_one_texel() {
        let (left, top) = (10.3f32, 20.7f32);
        let corners = [
            (left as f64, top as f64),
            ((left + 32.0) as f64, top as f64),
            (left as f64, (top + 32.0) as f64),
        ];
        assert_ne!(corners[1].0 - corners[0].0, 32.0);
        let quad = Quad::new(corners, source(32, 32), WHOLE).unwrap();
        assert_eq!((quad.du, quad.dv), (FIXED_ONE, 0));
        let spans = collect(Some(quad));
        assert_eq!(spans.len(), 32);
        assert_eq!(texel(&quad, &spans[31], 31), (31, 31));
    }

    #[test]
    fn a_source_rectangle_offsets_the_texels() {
        let from = Source {
            x: 8,
            y: 16,
            width: 2,
            height: 2,
        };
        let quad = Quad::new([(0.0, 0.0), (2.0, 0.0), (0.0, 2.0)], from, WHOLE).unwrap();
        let spans = collect(Some(quad));
        assert_eq!(texel(&quad, &spans[0], 0), (8, 16));
        assert_eq!(texel(&quad, &spans[1], 0), (8, 17));
    }

    #[test]
    fn a_mirrored_quad_steps_backwards_from_the_last_texel() {
        // Top-left corner on the right: the quad's u axis points left.
        let quad = Quad::new([(14.0, 0.0), (10.0, 0.0), (14.0, 2.0)], source(4, 2), WHOLE);
        assert_eq!(quad.unwrap().du, -FIXED_ONE);
        assert_eq!(columns(quad), (10, vec![3, 2, 1, 0]));
    }

    #[test]
    fn a_quad_scaled_by_two_shows_each_texel_twice() {
        let quad = Quad::new([(0.0, 0.0), (8.0, 0.0), (0.0, 4.0)], source(4, 2), WHOLE).unwrap();
        let spans = collect(Some(quad));
        assert_eq!(spans.len(), 4);
        let texels: Vec<i64> = (0..8).map(|i| texel(&quad, &spans[0], i).0).collect();
        assert_eq!(texels, [0, 0, 1, 1, 2, 2, 3, 3]);
        let rows: Vec<i64> = spans.iter().map(|span| texel(&quad, span, 0).1).collect();
        assert_eq!(rows, [0, 0, 1, 1]);
    }

    /// Two texels stretched over 3000 pixels change at the middle pixel, not
    /// dozens of pixels later as a 16.16 step made them.
    #[test]
    fn a_long_stretch_changes_texel_where_it_should() {
        let clip = Area { x1: 3000, ..WHOLE };
        let quad = Quad::new([(0.0, 0.0), (3000.0, 0.0), (0.0, 1.0)], source(2, 1), clip).unwrap();
        let spans = collect(Some(quad));
        assert_eq!(spans[0].count, 3000);
        assert_eq!(texel(&quad, &spans[0], 1499).0, 0);
        assert_eq!(texel(&quad, &spans[0], 1500).0, 1);
        assert_eq!(texel(&quad, &spans[0], 2999).0, 1);
    }

    /// A whole texture row squeezed into a sixteenth of a pixel: one pixel,
    /// one texel, and no arithmetic that overflows on the way.
    #[test]
    fn an_extreme_squeeze_draws_one_texel() {
        let corners = [(10.46875, 0.0), (10.53125, 0.0), (10.46875, 1.0)];
        let quad = Quad::new(corners, source(4096, 1), WHOLE).unwrap();
        let spans = collect(Some(quad));
        assert_eq!((spans[0].x, spans[0].count), (10, 1));
        assert_eq!(texel(&quad, &spans[0], 0), (2048, 0));
        // Narrower than the subpixel grid: nothing.
        let corners = [(10.5 - 1e-7, 0.0), (10.5 + 1e-7, 0.0), (10.5 - 1e-7, 1.0)];
        assert!(Quad::new(corners, source(4096, 1), WHOLE).is_none());
        // A sliver along a diagonal, one grid step thick: its texel step is
        // far more than fixed point holds, and saturates.
        let grid = 1.0 / 256.0;
        let corners = [(0.0, 0.0), (4000.0, 4000.0 + grid), (4000.0 - grid, 4000.0)];
        let quad = Quad::new(corners, source(4096, 4096), WHOLE).unwrap();
        assert_eq!(quad.du, Fixed::MAX);
        for span in collect(Some(quad)) {
            assert!(span.count == 1 || !span.inside);
        }
    }

    #[test]
    fn the_clip_cuts_spans_and_keeps_their_texels() {
        let clip = Area {
            x0: 12,
            y0: 21,
            x1: 13,
            y1: 100,
        };
        let quad = Quad::new(
            [(10.0, 20.0), (14.0, 20.0), (10.0, 23.0)],
            source(4, 3),
            clip,
        )
        .unwrap();
        let spans = collect(Some(quad));
        assert_eq!(spans.len(), 2);
        assert_eq!((spans[0].x, spans[0].y, spans[0].count), (12, 21, 1));
        assert_eq!(texel(&quad, &spans[0], 0), (2, 1));
    }

    #[test]
    fn a_band_of_rows_gets_the_spans_the_whole_quad_would() {
        let boxed = [(10.0, 20.0), (14.0, 20.0), (10.0, 26.0)];
        let turned = [(10.0, 20.0), (13.0, 24.0), (4.0, 24.5)];
        for corners in [boxed, turned] {
            let quad = Quad::new(corners, source(4, 6), WHOLE).unwrap();
            let whole = collect(Some(quad));
            let mut banded = Vec::new();
            for band in [(0, 16), (16, 22), (22, 24), (24, 40)] {
                quad.spans(band, |span| banded.push(span));
            }
            assert_eq!(banded, whole);
        }
    }

    /// Quads meeting at x = 10.5, the centre of pixel 10: it goes to the quad
    /// on its right, and to that one only, whichever way each quad's texture
    /// runs. A mirrored quad shows its texels in reverse, all of them.
    #[test]
    fn quads_that_share_an_edge_cover_each_pixel_once_mirrored_or_not() {
        let upright = |left: f64| [(left, 0.0), (left + 4.0, 0.0), (left, 1.0)];
        let mirrored = |left: f64| [(left + 4.0, 0.0), (left, 0.0), (left + 4.0, 1.0)];
        for left_quad in [upright(6.5), mirrored(6.5)] {
            for right_quad in [upright(10.5), mirrored(10.5)] {
                let (left, _) = columns(Quad::new(left_quad, source(4, 1), WHOLE));
                let (right, _) = columns(Quad::new(right_quad, source(4, 1), WHOLE));
                assert_eq!((left, right), (6, 10));
            }
        }
        let forwards = columns(Quad::new(upright(6.5), source(4, 1), WHOLE)).1;
        let backwards = columns(Quad::new(mirrored(6.5), source(4, 1), WHOLE)).1;
        assert_eq!(forwards, [0, 1, 2, 3]);
        assert_eq!(backwards, [3, 2, 1, 0]);
    }

    /// The same, down the frame and for quarter turns: a 4 by 2 quad standing
    /// on end at (6.5, 2.5) covers columns 6 and 7, rows 2 to 5, whichever
    /// way it is turned or flipped, and shows every texel once.
    #[test]
    fn quarter_turns_cover_the_same_pixels_and_show_every_texel() {
        let (left, top, right, bottom) = (6.5, 2.5, 8.5, 6.5);
        let turns = [
            // u down, v left; u up, v right; and both mirrored.
            [(right, top), (right, bottom), (left, top)],
            [(left, bottom), (left, top), (right, bottom)],
            [(left, top), (left, bottom), (right, top)],
            [(right, bottom), (right, top), (left, bottom)],
        ];
        for corners in turns {
            let quad = Quad::new(corners, source(4, 2), WHOLE).unwrap();
            assert!(quad.is_boxed_inside(), "{corners:?}");
            let spans = collect(Some(quad));
            let mut seen = Vec::new();
            for span in &spans {
                assert_eq!((span.x, span.count), (6, 2), "{corners:?}");
                seen.extend((0..2).map(|index| texel(&quad, span, index)));
            }
            assert_eq!(spans.iter().map(|s| s.y).collect::<Vec<_>>(), [2, 3, 4, 5]);
            seen.sort();
            let all: Vec<(i64, i64)> = (0..4).flat_map(|u| (0..2).map(move |v| (u, v))).collect();
            assert_eq!(seen, all, "{corners:?}");
        }
    }

    #[test]
    fn a_quarter_turn_reads_columns_as_rows() {
        // u axis pointing down, v axis pointing left: rotated 90 degrees.
        let quad = Quad::new([(4.0, 0.0), (4.0, 2.0), (0.0, 0.0)], source(2, 4), WHOLE).unwrap();
        assert_eq!((quad.du, quad.dv), (0, -FIXED_ONE));
        let spans = collect(Some(quad));
        assert_eq!(spans.len(), 2);
        assert_eq!(spans[0].count, 4);
        assert_eq!(texel(&quad, &spans[0], 0), (0, 3));
        assert_eq!(texel(&quad, &spans[1], 0).0, 1);
    }

    #[test]
    fn a_rotated_quad_never_claims_a_span_is_inside_when_it_is_not() {
        let (width, height) = (16u32, 8u32);
        let mut clamped = 0;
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
                clamped += !span.inside as u32;
                for index in 0..span.count {
                    let (u, v) = texel(&quad, &span, index);
                    let held = (0..width as i64).contains(&u) && (0..height as i64).contains(&v);
                    assert!(held || !span.inside);
                    // Rounding may put an end texel one outside, no further.
                    assert!((-1..=width as i64).contains(&u) && (-1..=height as i64).contains(&v));
                }
            });
            // Its area is 24 x 6 pixels whatever the angle.
            assert!(
                (132..=156).contains(&pixels),
                "angle {angle}: {pixels} pixels"
            );
        }
        assert_eq!(clamped, 0, "none of these has a centre on an edge");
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
            assert_eq!(ceil(value), value.ceil() as i32, "ceil({value})");
            let fixed = (value * FIXED_ONE as f64).floor() as Fixed;
            assert_eq!(to_fixed(value), fixed, "to_fixed({value})");
            let small = value / 1024.0 / 1024.0 / 4096.0;
            let fixed = (small * FIXED_ONE as f64).floor() as Fixed;
            assert_eq!(to_fixed(small), fixed, "to_fixed({small})");
        }
        assert_eq!((ceil(1e300), ceil(-1e300)), (i32::MAX, i32::MIN));
        assert_eq!(ceil(f64::NAN), 0);
        assert_eq!(
            (to_fixed(1e300), to_fixed(-1e300)),
            (Fixed::MAX, Fixed::MIN)
        );
        assert_eq!(
            (to_fixed(2147483648.0), to_fixed(-2147483649.0)),
            (Fixed::MAX, Fixed::MIN)
        );
        assert_eq!(to_fixed(-2147483648.0), Fixed::MIN);
        assert_eq!(to_fixed(2147483647.5), Fixed::MAX - (FIXED_ONE / 2 - 1));
        assert_eq!(to_fixed(f64::NAN), 0);
    }

    /// A boxed quad takes the shortcut; the same quad solved row by row must
    /// cover the same pixels and read the same texels, at every position,
    /// scale and direction. Several of these put pixel centres exactly on an
    /// edge, where the row-by-row arithmetic may land a texel just outside
    /// the source and rely on the reader's clamp, so texels are compared as
    /// the reader sees them.
    #[test]
    fn the_boxed_shortcut_matches_solving_each_row() {
        for (x, y) in [(10.0, 20.0), (10.5, 20.5), (1.25, 91.75), (10.49, 20.51)] {
            // Steps a binary fraction can hold, or with no centre exactly
            // between two texels: there the two would have to agree on which
            // way a step that is not exact had drifted.
            for (width, height) in [(4.0, 3.0), (-4.0, 3.0), (16.0, -6.0), (2.2, 9.9)] {
                let upright = ([(x, y), (x + width, y), (x, y + height)], source(4, 3));
                let turned = ([(x, y), (x, y + height), (x + width, y)], source(3, 4));
                for (corners, from) in [upright, turned] {
                    // On the subpixel grid, so both see the same corners.
                    let corners = corners.map(|(x, y)| (snap(x), snap(y)));
                    let quad = Quad::build(corners, from, WHOLE, true).unwrap();
                    let by_row = Quad::build(corners, from, WHOLE, false).unwrap();
                    assert!(matches!(quad.scan, Scan::Boxed { .. }));
                    assert!(matches!(by_row.scan, Scan::Rows(_)));
                    let describe = |quad: &Quad| -> Vec<_> {
                        collect(Some(*quad))
                            .iter()
                            .map(|span| {
                                let ends = [0, span.count - 1].map(|index| {
                                    let (u, v) = texel(quad, span, index);
                                    (
                                        u.clamp(0, from.width as i64 - 1),
                                        v.clamp(0, from.height as i64 - 1),
                                    )
                                });
                                (span.x, span.y, span.count, ends)
                            })
                            .collect()
                    };
                    assert_eq!(describe(&quad), describe(&by_row), "{corners:?}");
                }
            }
        }
    }

    /// Two diamonds (squares on a corner) sharing an edge that runs through
    /// pixel centres: every pixel of their union is covered once, by the
    /// exact edge functions, whichever way each one's texture runs.
    #[test]
    fn slanted_quads_that_share_an_edge_cover_each_pixel_once() {
        // Corners of the two diamonds; (14.5, 10.5) to (10.5, 14.5) is shared
        // and passes through the centres of pixels (13, 11), (12, 12), (11, 13).
        let (top, left, right, bottom) = ((10.5, 6.5), (6.5, 10.5), (14.5, 10.5), (10.5, 14.5));
        let far = (18.5, 14.5);
        let first = [
            [top, right, left],
            [right, top, bottom],
            [left, bottom, top],
            [bottom, left, right],
        ];
        let second = [
            [right, far, bottom],
            [bottom, right, (14.5, 18.5)],
            [far, right, (14.5, 18.5)],
        ];
        let cover = |corners: [(f64, f64); 3], counts: &mut [[u8; 32]; 32]| {
            let quad = Quad::new(corners, source(8, 8), WHOLE).unwrap();
            assert!(matches!(quad.scan, Scan::Rows(_)));
            quad.spans(ALL_ROWS, |span| {
                for x in span.x..span.x + span.count as i32 {
                    counts[span.y as usize][x as usize] += 1;
                }
            });
        };
        let mut expected = None;
        for one in first {
            for two in second {
                let mut counts = [[0u8; 32]; 32];
                cover(one, &mut counts);
                cover(two, &mut counts);
                assert!(
                    counts.iter().flatten().all(|&count| count <= 1),
                    "{one:?} {two:?}"
                );
                // The pixels on the shared edge are covered, by one of them.
                assert_eq!((counts[11][13], counts[12][12], counts[13][11]), (1, 1, 1));
                let total: u32 = counts.iter().flatten().map(|&count| count as u32).sum();
                assert_eq!(*expected.get_or_insert(total), total);
            }
        }
        // Each diamond has an area of 32 pixels.
        assert_eq!(expected, Some(64));
    }

    /// A corner the engine's rotation left a hair off the grid is the grid
    /// point: the pixel centred on the edge goes to the quad on its right.
    #[test]
    fn corners_a_hair_off_the_grid_are_snapped_to_it() {
        let hair = 2.4e-7;
        let corners = [(2.5 + hair, 0.0), (4.5 + hair, 0.0), (2.5 + hair, 1.0)];
        assert_eq!(
            columns(Quad::new(corners, source(2, 1), WHOLE)),
            (2, vec![0, 1])
        );
        let corners = [(2.5 - hair, 0.0), (4.5 - hair, 0.0), (2.5 - hair, 1.0)];
        assert_eq!(
            columns(Quad::new(corners, source(2, 1), WHOLE)),
            (2, vec![0, 1])
        );
        assert_eq!(snap(-0.5), -0.5);
        assert_eq!(snap(-3.0 - hair), -3.0);
        assert_eq!(snap(1.0 / 512.0), 1.0 / 256.0);
        assert_eq!(snap(1e12), 1e12);
        assert!(snap(f64::NAN).is_nan());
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
        let nan = f64::NAN;
        assert!(Quad::new([(nan, 0.0), (4.0, 0.0), (0.0, 4.0)], source(4, 4), WHOLE).is_none());
    }

    /// A sliver of a quad with thousands of texels to the pixel has texel
    /// coordinates that fixed point does not hold. It is drawn a clamped
    /// texel at a time, and never read past its source.
    #[test]
    fn a_sliver_with_texels_beyond_fixed_point_draws_clamped() {
        let clip = Area {
            x0: 0,
            y0: 0,
            x1: 8,
            y1: 3004,
        };
        let thin = 1.0 / 256.0;
        let corners = [(4.5, 3000.5), (4.5, 3000.5 + thin), (6.5, 3001.5)];
        let mut spans = Vec::new();
        if let Some(quad) = Quad::new(corners, source(4096, 1), clip) {
            quad.spans((0, 3004), |span| spans.push(span));
        }
        assert!(spans.iter().all(|span| !span.inside), "{spans:?}");
    }

    /// A corner too far out to be snapped leaves the exact edges unused: the
    /// quad is solved in floating point, and is not lost.
    #[test]
    fn a_corner_beyond_the_snapped_range_is_solved_in_floating_point() {
        let origin = (3_999_999.0, 0.0);
        let (a, b) = ((1.5, 1e-4), (0.0, 2.0));
        assert!(Edges::new(origin, a, b).is_none());
        // Sides whose integer area is nothing have no inside to test.
        assert!(Edges::new((0.0, 0.0), (4.0, 0.0), (8.0, 0.0)).is_none());
    }

    /// The run of a row solved outright is the pixels the edge functions
    /// hold, for quads of every slant and either winding.
    #[test]
    fn solving_a_row_gives_the_pixels_its_edges_hold() {
        let mut seed = 0x2545_f491u32;
        let mut random = |range: u32| {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            (seed % range) as f64
        };
        let (low, high) = (0, 40);
        let mut runs = 0;
        for _ in 0..400 {
            let grid = |value: f64| value / SUBPIXELS;
            let origin = (grid(random(40 * 256)), grid(random(40 * 256)));
            let a = (grid(random(5000) - 2500.0), grid(random(5000) - 2500.0));
            let b = (grid(random(5000) - 2500.0), grid(random(5000) - 2500.0));
            let Some(edges) = Edges::new(origin, a, b) else {
                continue;
            };
            for y in 0..40 {
                let rows = edges
                    .functions
                    .map(|function| function.base + function.down * y as i64);
                let held: Vec<i32> = (low..high)
                    .filter(|&x| {
                        (0..2).all(|index| {
                            let function = &edges.functions[index];
                            let value = rows[index] + function.along * x as i64;
                            value >= function.least && value <= function.most
                        })
                    })
                    .collect();
                let (first, end) = edges.solve(rows, (low, high));
                assert_eq!(
                    (first..end).collect::<Vec<_>>(),
                    held,
                    "{origin:?} {a:?} {b:?} row {y}"
                );
                runs += !held.is_empty() as u32;
                // And `settle` reaches the same run from an estimate that
                // is empty and nowhere near it.
                let (mut first, mut end) = (high, high);
                edges.settle(y, (low, high), &mut first, &mut end);
                assert_eq!((first..end).collect::<Vec<_>>(), held);
            }
        }
        assert!(runs > 1000);
    }

    /// A sprite a subpixel wider than its texels keeps the unit step only
    /// where that shows the same texels. At a half-pixel position every
    /// pixel centre is on a texel boundary and the true mapping shows each
    /// texel a pixel later; a quarter pixel along, nothing changes.
    #[test]
    fn a_near_unit_side_steps_one_texel_only_where_that_changes_nothing() {
        let wider = 32.0 + 1.0 / 256.0;
        let on_boundaries = [(0.5, 0.0), (0.5 + wider, 0.0), (0.5, 1.0)];
        let quad = Quad::new(on_boundaries, source(32, 1), WHOLE).unwrap();
        assert_ne!(quad.du, FIXED_ONE);
        let (first, texels) = columns(Some(quad));
        let expected: Vec<i64> = (0..33).map(|pixel: i64| (pixel - 1).max(0)).collect();
        assert_eq!((first, texels), (0, expected));

        let between = [(0.25, 0.0), (0.25 + wider, 0.0), (0.25, 1.0)];
        let quad = Quad::new(between, source(32, 1), WHOLE).unwrap();
        assert_eq!(quad.du, FIXED_ONE);
        assert_eq!(columns(Some(quad)), (0, (0..32).collect()));
        // Mirrored, the same.
        let mirrored = [(0.25 + wider, 0.0), (0.25, 0.0), (0.25 + wider, 1.0)];
        let quad = Quad::new(mirrored, source(32, 1), WHOLE).unwrap();
        assert_eq!(quad.du, -FIXED_ONE);
        assert_eq!(columns(Some(quad)), (0, (0..32).rev().collect()));
    }

    /// The pixel in the middle of a sliver far too steep for fixed point
    /// shows the texel in the middle of its source, not one from an end.
    #[test]
    fn a_sliver_shows_the_texel_under_its_pixel() {
        let clip = Area {
            x0: 0,
            y0: 0,
            x1: 1026,
            y1: 1026,
        };
        let origin = (0.0, 1025.0 - 1.0 / 256.0);
        let corners = [
            origin,
            (origin.0 + 1.0, origin.1 - 1.0),
            (origin.0 + 1024.0, origin.1 - 1024.0 + 1.0 / 128.0),
        ];
        // 4095 texels put the pixel's centre at 2047.5; 4096 put it exactly
        // on the edge between 2047 and 2048, and the coordinate falls along
        // the row, so the tie is 2047's.
        for width in [4095, 4096] {
            let quad = Quad::new(corners, source(width, 1), clip).unwrap();
            let mut middle = None;
            quad.spans((0, 1026), |span| {
                if span.y == 512 && span.x <= 512 && span.x + span.count as i32 > 512 {
                    middle = Some(span);
                }
            });
            let span = middle.expect("the centre pixel is covered");
            assert_eq!((span.x, span.count, span.inside), (512, 1, false));
            assert_eq!(span.u >> FIXED_SHIFT, 2047, "{width} texels");
        }
    }
}
