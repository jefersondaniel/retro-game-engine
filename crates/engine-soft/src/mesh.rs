//! One triangle of a mesh: the pixels it covers, and the texel each shows.
//!
//! `Triangle::new` does what happens once a triangle a frame; `spans` then
//! gives the runs of pixels it covers in some rows, and `run` says how a run
//! finds its texels. Reading them, colouring them and blending them is
//! `meshes.rs`'s. A triangle's corners, and when two triangles are one
//! rectangle, are `mesh/corner.rs`'s; which texel a coordinate shows is
//! `mesh/sampling.rs`'s.
//!
//! Coverage follows the rule GPUs use, so a mesh looks the same on every
//! host, and triangles that share an edge share no pixel and leave none out:
//! corners are snapped to 1/256 of a pixel (as a quad's are, `quad.rs`), a
//! pixel is covered when its centre is inside, and a centre exactly on an
//! edge belongs to the triangle whose top or left edge that is. The test is
//! made in integers, where it is exact: 64 bits for corners near the frame,
//! 128 for the rest.
//!
//! Texels are found as the shader finds them (`engine-gl`'s `shader.rs`):
//! texture coordinates are interpolated across the triangle, weighted by
//! each corner's `1 / w` when those differ (ADR 0058), and the texel is the
//! one the coordinate at the pixel's centre is in, rounding down. That is
//! GL's rule for nearest sampling and not the one quads have for a
//! coordinate exactly between two texels; the two differ only there.
//!
//! What it costs. A triangle whose corners share one `w`, which is every
//! flat mesh, steps through the texture in fixed point, as a quad does. One
//! seen in perspective whose `1 / w` does not change along a row (a floor, a
//! card turned about a horizontal axis) divides once a row and then steps
//! the same way. Any other divides at every pixel, in floating point:
//! exact, and slow.

use crate::quad::{step_to_fixed, to_fixed, Area};
use crate::source::{Fixed, FIXED_ONE, FIXED_SHIFT};

mod corner;
mod sampling;

pub(crate) use corner::{make_a_rectangle, Corner};
pub(crate) use sampling::Sampling;

/// Steps a pixel that corners are snapped to, and the centre of a pixel.
const STEPS: i64 = 256;
const CENTRE: i64 = STEPS / 2;
/// Corners within this many pixels of the frame's origin are tested in
/// 64-bit integers, which is every mesh on or near the screen.
const NEAR: f64 = (1u32 << 22) as f64;
/// Texel coordinates below this are stepped in fixed point; a triangle that
/// reaches further is worked out a pixel at a time in floating point.
const STEPPED_BELOW: f64 = (1u32 << 30) as f64;
/// What a stepped coordinate is raised by, in units of 2^-32 texel: more
/// than its steps can have lost by the end of the longest row and the last
/// row of the tallest triangle (under 2^-20 texel).
///
/// A coordinate that is exactly on a texel's edge, which is every third
/// pixel of a picture enlarged three times and placed on a half pixel, is
/// the texel above's, as rounding down makes it. Stepped, it arrives a few
/// units short and would be the texel below's, or not, by where the steps
/// began, which a clip moves. Raised by this it is always the texel above's,
/// at the cost of a coordinate within a quarter of a millionth of a texel
/// below an edge counting as on it.
const TIE: Fixed = 1 << 14;
/// Corners whose weights differ by more than this many times are
/// interpolated from the edge tests' own integers (`Map::Weighed`): through
/// planes, the small weights would be lost in the rounding of the large.
const WEIGHTS_APART: f64 = (1u32 << 20) as f64;

/// A value that changes steadily across the frame: `at` at the centre of a
/// triangle's first pixel (the top left of its area), `dx` more a pixel to
/// the right, `dy` more a pixel down.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Plane {
    at: f64,
    dx: f64,
    dy: f64,
}

impl Plane {
    fn at(&self, right: f64, down: f64) -> f64 {
        self.at + self.dx * right + self.dy * down
    }
}

/// Where an edge crosses a row's centre line, in fixed point: nearly
/// always enough to say which pixels are inside the edge, and much less work
/// than the exact test, which is several 64-bit multiplications and, on a
/// Cortex-A7, some hundreds of cycles a row.
///
/// A row's crossing is `at_first_row + a_row * rows`, in columns from the
/// area's first with 32 bits below the point, right to within `doubt` of
/// those. When it is further than `doubt` from every pixel centre, the
/// pixels on either side of it are decided; only when it is not does the
/// exact test run.
#[derive(Debug, Clone, Copy)]
struct Crossing {
    at_first_row: Fixed,
    a_row: Fixed,
    doubt: u32,
    how: Edge,
}

/// What an edge does to a row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Edge {
    /// Nothing: a horizontal edge bounds the rows, which the area has done.
    /// Its top edge owns the centres on it and its bottom edge does not,
    /// which is how the area's rows are counted.
    Level,
    /// The inside is the columns before the crossing.
    Ends,
    /// The inside is the columns after it.
    Starts,
    /// Too steep or too far for fixed point: every row takes the exact test.
    Exact,
}

/// How a triangle's pixels find their texels.
#[derive(Debug, Clone)]
enum Map {
    /// In fixed point: the coordinate at the first pixel, and its change a
    /// pixel right and a pixel down. A flat triangle whose coordinates are
    /// of ordinary size.
    Stepped {
        at: (Fixed, Fixed),
        right: (Fixed, Fixed),
        down: (Fixed, Fixed),
    },
    /// In floating point: the coordinates, divided by `w` when the corners'
    /// weights differ, with `over_w` holding `1 / w`.
    Planes {
        u: Plane,
        v: Plane,
        over_w: Option<Plane>,
    },
    /// For weights very far apart: each corner's coordinates and colour
    /// divided by its weight, and one over its weight, in the order of
    /// `Triangle::at`. A pixel weighs them by how far it is inside the edge
    /// opposite each corner, which the exact edge test gives as an integer:
    /// on an edge, the corner across from it counts for exactly nothing.
    ///
    /// Kept apart from the triangle: it is the rarest of them and the
    /// largest, and inside, it made every triangle a hundred bytes longer,
    /// which a thousand of them paid for in each band they were drawn in.
    Weighed(Box<Weighed>),
}

/// What `Map::Weighed` holds.
#[derive(Debug, Clone)]
struct Weighed {
    texel: [(f64, f64); 3],
    colour: [[f64; 4]; 3],
    over_w: [f64; 3],
}

/// How a run of pixels finds its texels.
pub(crate) enum Run {
    /// The first pixel's coordinate, in the sampled part and in fixed point,
    /// and the step a pixel.
    Stepped {
        at: (Fixed, Fixed),
        step: (Fixed, Fixed),
    },
    /// A pixel at a time, with `Triangle::each_texel`.
    Each,
}

/// A triangle set up for scanning.
#[derive(Debug, Clone)]
pub(crate) struct Triangle {
    /// The pixels that may be covered: those whose centre is in the corners'
    /// bounding box and the clip.
    area: Area,
    /// The snapped corners, in an order that puts the inside on the positive
    /// side of each edge from one to the next.
    at: [(i64, i64); 3],
    /// For each edge, for corners that are near: the column where it crosses
    /// the centre line of the area's first row, counted from the area's
    /// first column; how far that moves a row; and how far off the two can
    /// put a crossing (`Crossing`).
    crossing: [Crossing; 3],
    /// Whether the edge tests need 128 bits.
    far: bool,
    /// Every pixel of the area is covered: the triangle stands for an
    /// upright rectangle (`make_a_rectangle`), and no edge is tested.
    boxed: bool,
    map: Map,
}

impl Triangle {
    /// `None` when the triangle covers no pixel centre inside `clip` or has
    /// no area. With `coloured`, the second value is the corners' colours as
    /// planes, for `tints`. With `boxed`, the triangle is half of an upright
    /// rectangle and what is set up draws the whole of it.
    pub(crate) fn new(
        corners: [&Corner; 3],
        clip: Area,
        sampling: &Sampling,
        coloured: bool,
        boxed: bool,
    ) -> Option<(Self, Option<[Plane; 4]>)> {
        let mut at = corners.map(|corner| corner.at);
        let far = corners.iter().any(|corner| corner.far);
        let across = at.map(|corner| corner.0);
        let down = at.map(|corner| corner.1);
        // The first pixel whose centre is at or after a coordinate. It bounds
        // both ends: a centre at the largest coordinate is on a right or a
        // bottom edge, or at the corner between two, which own no ties.
        let first = |low: i64| (low - CENTRE + STEPS - 1) >> 8;
        let bound = |value: i64, low: i32, high: i32| value.clamp(low as i64, high as i64) as i32;
        let area = Area {
            x0: bound(
                first(across[0].min(across[1]).min(across[2])),
                clip.x0,
                clip.x1,
            ),
            y0: bound(first(down[0].min(down[1]).min(down[2])), clip.y0, clip.y1),
            x1: bound(
                first(across[0].max(across[1]).max(across[2])),
                clip.x0,
                clip.x1,
            ),
            y1: bound(first(down[0].max(down[1]).max(down[2])), clip.y0, clip.y1),
        };
        if area.is_empty() {
            return None;
        }
        // Twice the triangle's area in steps, exactly: its sign is which way
        // the corners turn, and it divides every plane below.
        let cross = |from: (i64, i64), to: (i64, i64), point: (i64, i64)| {
            (to.0 - from.0) as i128 * (point.1 - from.1) as i128
                - (to.1 - from.1) as i128 * (point.0 - from.0) as i128
        };
        let doubled_area = match far {
            true => cross(at[0], at[1], at[2]),
            // Near corners differ by less than 2^31 steps: it fits 64 bits.
            false => {
                let (ab, ac) = (
                    (at[1].0 - at[0].0, at[1].1 - at[0].1),
                    (at[2].0 - at[0].0, at[2].1 - at[0].1),
                );
                (ab.0 * ac.1 - ab.1 * ac.0) as i128
            }
        };
        if doubled_area == 0 {
            return None;
        }

        // Everything interpolated is a plane through its three corner values
        // over the snapped positions, so a texel moves with its pixel. The
        // positions are taken from the centre of the area's first pixel, so
        // that what is added along the way stays small.
        let anchor = (
            area.x0 as i64 * STEPS + CENTRE,
            area.y0 as i64 * STEPS + CENTRE,
        );
        let steps = STEPS as f64;
        let from_anchor = |corner: (i64, i64)| match far {
            true => (
                (corner.0 - anchor.0) as f64 / steps,
                (corner.1 - anchor.1) as f64 / steps,
            ),
            // In 32 bits, where the cast is one instruction on ARMv7.
            false => (
                (corner.0 - anchor.0) as i32 as f64 / steps,
                (corner.1 - anchor.1) as i32 as f64 / steps,
            ),
        };
        let [a, b, c] = at.map(from_anchor);
        let (abx, aby, acx, acy) = (b.0 - a.0, b.1 - a.1, c.0 - a.0, c.1 - a.1);
        // The 128-bit conversion is a library call, and is kept out of the
        // way of triangles that do not need it.
        #[cold]
        #[inline(never)]
        fn wide(value: i128) -> f64 {
            value as f64
        }
        let per_area = (steps * steps)
            / match far {
                true => wide(doubled_area),
                false => doubled_area as i64 as f64,
            };
        let plane = |values: [f64; 3]| {
            let (to_b, to_c) = (values[1] - values[0], values[2] - values[0]);
            let dx = (to_b * acy - to_c * aby) * per_area;
            let dy = (to_c * abx - to_b * acx) * per_area;
            Plane {
                at: values[0] - dx * a.0 - dy * a.1,
                dx,
                dy,
            }
        };
        let flat = corners[0].w == corners[1].w && corners[1].w == corners[2].w;
        // Interpolated divided by `w`, and divided back at each pixel. Only
        // the weights' ratios matter, so they are taken against the least:
        // none of these can then be too large or too small to hold.
        let least = corners[0].w.min(corners[1].w).min(corners[2].w);
        let over_w = |corner: &Corner| match flat {
            true => 1.0,
            false => least / corner.w,
        };
        let each = |value: &dyn Fn(&Corner) -> f64| {
            plane(corners.map(|corner| value(corner) * over_w(corner)))
        };
        let mut u = each(&|corner| corner.texel.0);
        let mut v = each(&|corner| corner.texel.1);
        let greatest = corners[0].w.max(corners[1].w).max(corners[2].w);
        // In the order `at` will have once it is turned to face one way.
        let turned = match doubled_area < 0 {
            true => [corners[0], corners[2], corners[1]],
            false => corners,
        };
        let weighed = (greatest > least * WEIGHTS_APART).then(|| {
            Map::Weighed(Box::new(Weighed {
                texel: turned.map(|corner| {
                    let over_w = over_w(corner);
                    (corner.texel.0 * over_w, corner.texel.1 * over_w)
                }),
                colour: turned
                    .map(|corner| corner.colour.map(|channel| channel as f64 * over_w(corner))),
                over_w: turned.map(over_w),
            }))
        });
        let colours = coloured
            .then(|| [0, 1, 2, 3].map(|channel| each(&|corner| corner.colour[channel] as f64)));

        let reach = (
            (area.x1 - area.x0 - 1) as f64,
            (area.y1 - area.y0 - 1) as f64,
        );
        let map = match (weighed, flat) {
            (Some(weighed), _) => weighed,
            (None, true) => {
                // A repeating coordinate is the same a whole number of
                // repeats away: taken near zero, where fixed point holds it.
                let near_zero = |plane: &mut Plane, size: u32, repeats: bool| {
                    let size = size as f64;
                    if repeats && !(0.0..size).contains(&plane.at) {
                        plane.at -= (plane.at / size).floor() * size;
                    }
                };
                near_zero(&mut u, sampling.width, sampling.repeats.0);
                near_zero(&mut v, sampling.height, sampling.repeats.1);
                // A plane is largest at a corner of the area.
                let small = |plane: &Plane| {
                    [(0.0, 0.0), (reach.0, 0.0), (0.0, reach.1), reach]
                        .iter()
                        .all(|&(right, down)| plane.at(right, down).abs() < STEPPED_BELOW)
                };
                match small(&u) && small(&v) {
                    true => Map::Stepped {
                        at: (to_fixed(u.at) + TIE, to_fixed(v.at) + TIE),
                        right: (step_to_fixed(u.dx), step_to_fixed(v.dx)),
                        down: (step_to_fixed(u.dy), step_to_fixed(v.dy)),
                    },
                    false => Map::Planes { u, v, over_w: None },
                }
            }
            (None, false) => Map::Planes {
                u,
                v,
                over_w: Some(plane(corners.map(over_w))),
            },
        };

        // The inside on the positive side of every edge.
        if doubled_area < 0 {
            at.swap(1, 2);
        }
        let rows = (area.y1 - area.y0) as f64;
        let crossing = [0, 1, 2].map(|edge| {
            let (start, end) = (at[edge], at[(edge + 1) % 3]);
            let (from, to) = (from_anchor(start), from_anchor(end));
            let how = match end.1 - start.1 {
                0 => Edge::Level,
                down if down > 0 => Edge::Ends,
                _ => Edge::Starts,
            };
            let a_row = match how {
                Edge::Level => 0.0,
                _ => (to.0 - from.0) / (to.1 - from.1),
            };
            let at_first_row = from.0 - from.1 * a_row;
            // Each of the three terms is right to a part in 2^52, and this
            // allows sixteen times that for what is added up; then what
            // fixed point drops, from the start and from each row's step.
            let size = from.0.abs() + (from.1 * a_row).abs() + (a_row * rows).abs();
            let doubt = (size / (1u64 << 48) as f64) * FIXED_ONE as f64 + rows + 2.0;
            let held = at_first_row.abs() + (a_row * rows).abs() < (1u32 << 29) as f64;
            let sure = far || !held || doubt.is_nan() || doubt >= (1u32 << 30) as f64;
            Crossing {
                at_first_row: to_fixed(at_first_row),
                a_row: step_to_fixed(a_row),
                doubt: doubt.min((1u32 << 30) as f64) as u32,
                how: match (how, sure) {
                    (Edge::Level, _) => Edge::Level,
                    (_, true) => Edge::Exact,
                    (how, false) => how,
                },
            }
        });
        let triangle = Self {
            area,
            at,
            crossing,
            far,
            boxed,
            map,
        };
        Some((triangle, colours))
    }

    /// The frame rows the triangle may touch, as a half-open range.
    pub(crate) fn rows(&self) -> (i32, i32) {
        (self.area.y0, self.area.y1)
    }

    /// Call `draw(x, y, count)` for each run of pixels the triangle covers in
    /// the frame rows `rows`, top to bottom.
    pub(crate) fn spans(&self, rows: (i32, i32), mut draw: impl FnMut(i32, i32, usize)) {
        let (first, end) = (rows.0.max(self.area.y0), rows.1.min(self.area.y1));
        if self.boxed {
            let count = (self.area.x1 - self.area.x0) as usize;
            for y in first..end {
                draw(self.area.x0, y, count);
            }
            return;
        }
        for y in first..end {
            let mut run = (self.area.x0, self.area.x1);
            for edge in 0..3 {
                let crossing = &self.crossing[edge];
                if crossing.how == Edge::Level {
                    continue;
                }
                let down = (y - self.area.y0) as Fixed;
                let crosses = crossing
                    .at_first_row
                    .wrapping_add(crossing.a_row.wrapping_mul(down));
                // The column the crossing is in, and how far into it.
                let column = self.area.x0.saturating_add((crosses >> FIXED_SHIFT) as i32);
                let past = crosses as u32;
                let decided = past > crossing.doubt && past < u32::MAX - crossing.doubt;
                run = match crossing.how {
                    // Inside up to the column the crossing is in.
                    Edge::Ends if decided => {
                        (run.0, run.1.min(column.saturating_add(1)).max(run.0))
                    }
                    // Inside from the column after it.
                    Edge::Starts if decided => {
                        (run.0.max(column.saturating_add(1)).min(run.1), run.1)
                    }
                    how => {
                        let (from, to) = (self.at[edge], self.at[(edge + 1) % 3]);
                        match (self.far, how) {
                            (false, Edge::Ends | Edge::Starts) => within(from, to, y, column, run),
                            _ => within_far(from, to, y, run),
                        }
                    }
                };
                if run.0 >= run.1 {
                    break;
                }
            }
            if run.0 < run.1 {
                draw(run.0, y, (run.1 - run.0) as usize);
            }
        }
    }

    /// How the run of `count` pixels from `(x, y)` finds its texels.
    pub(crate) fn run(&self, x: i32, y: i32, count: usize) -> Run {
        let (right, down) = (x - self.area.x0, y - self.area.y0);
        match &self.map {
            Map::Stepped {
                at,
                right: across,
                down: below,
            } => {
                let from = |at: Fixed, across: Fixed, below: Fixed| {
                    at.wrapping_add(across.wrapping_mul(right as Fixed))
                        .wrapping_add(below.wrapping_mul(down as Fixed))
                };
                Run::Stepped {
                    at: (from(at.0, across.0, below.0), from(at.1, across.1, below.1)),
                    step: *across,
                }
            }
            // One `w` for the whole row: the row is flat, at that weight.
            Map::Planes {
                u,
                v,
                over_w: Some(over_w),
            } if over_w.dx == 0.0 => {
                let (right, down) = (right as f64, down as f64);
                let w = 1.0 / over_w.at(right, down);
                let reach = (count - 1) as f64;
                let start = (u.at(right, down) * w, v.at(right, down) * w);
                let step = (u.dx * w, v.dx * w);
                let small = |start: f64, step: f64| {
                    start.abs() < STEPPED_BELOW && (start + step * reach).abs() < STEPPED_BELOW
                };
                match small(start.0, step.0) && small(start.1, step.1) {
                    true => Run::Stepped {
                        at: (to_fixed(start.0) + TIE, to_fixed(start.1) + TIE),
                        step: (step_to_fixed(step.0), step_to_fixed(step.1)),
                    },
                    false => Run::Each,
                }
            }
            Map::Planes { .. } | Map::Weighed(_) => Run::Each,
        }
    }

    /// How far the centre of pixel `(x, y)` is inside the edge opposite each
    /// corner, as the exact edge test counts it: the weights a pixel gives
    /// the three corners, before they are made to add up to one.
    fn inside(&self, x: i32, y: i32) -> [f64; 3] {
        let centre = (
            x as i128 * STEPS as i128 + CENTRE as i128,
            y as i128 * STEPS as i128 + CENTRE as i128,
        );
        [0, 1, 2].map(|corner| {
            let (from, to) = (self.at[(corner + 1) % 3], self.at[(corner + 2) % 3]);
            let cross = (to.0 - from.0) as i128 * (centre.1 - from.1 as i128)
                - (to.1 - from.1) as i128 * (centre.0 - from.0 as i128);
            cross as f64
        })
    }

    /// The texel of each of the `count` pixels from `(x, y)`, as
    /// `put(pixel, column, row)` in the sampled part: for `Run::Each`.
    pub(crate) fn each_texel(
        &self,
        sampling: &Sampling,
        (x, y, count): (i32, i32, usize),
        mut put: impl FnMut(usize, usize, usize),
    ) {
        let (u, v, over_w) = match &self.map {
            Map::Planes { u, v, over_w } => (u, v, over_w),
            Map::Weighed(weighed) => {
                let Weighed { texel, over_w, .. } = &**weighed;
                for pixel in 0..count {
                    let inside = self.inside(x + pixel as i32, y);
                    let sum = |of: &dyn Fn(usize) -> f64| {
                        (0..3)
                            .map(|corner| inside[corner] * of(corner))
                            .sum::<f64>()
                    };
                    let w = 1.0 / sum(&|corner| over_w[corner]);
                    put(
                        pixel,
                        sampling.column(sum(&|corner| texel[corner].0) * w),
                        sampling.row(sum(&|corner| texel[corner].1) * w),
                    );
                }
                return;
            }
            Map::Stepped { .. } => return,
        };
        let (right, down) = ((x - self.area.x0) as f64, (y - self.area.y0) as f64);
        for pixel in 0..count {
            let right = right + pixel as f64;
            let w = match over_w {
                Some(over_w) => 1.0 / over_w.at(right, down),
                None => 1.0,
            };
            put(
                pixel,
                sampling.column(u.at(right, down) * w),
                sampling.row(v.at(right, down) * w),
            );
        }
    }

    /// The colour of each of the `count` pixels from `(x, y)`, interpolated
    /// from the corners' through `planes`, as `tint(pixel)`'s result.
    pub(crate) fn tints<'a>(
        &'a self,
        planes: &'a [Plane; 4],
        (x, y): (i32, i32),
    ) -> impl Fn(usize) -> [f32; 4] + 'a {
        let (right, down) = ((x - self.area.x0) as f64, (y - self.area.y0) as f64);
        move |pixel| {
            if let Map::Weighed(weighed) = &self.map {
                let Weighed { colour, over_w, .. } = &**weighed;
                let inside = self.inside(x + pixel as i32, y);
                let sum = |of: &dyn Fn(usize) -> f64| {
                    (0..3)
                        .map(|corner| inside[corner] * of(corner))
                        .sum::<f64>()
                };
                let w = 1.0 / sum(&|corner| over_w[corner]);
                return [0, 1, 2, 3]
                    .map(|channel| (sum(&|corner| colour[corner][channel]) * w) as f32);
            }
            let right = right + pixel as f64;
            let w = match &self.map {
                Map::Planes {
                    over_w: Some(over_w),
                    ..
                } => 1.0 / over_w.at(right, down),
                _ => 1.0,
            };
            planes.map(|plane| (plane.at(right, down) * w) as f32)
        }
    }
}

/// A position in steps, rounded to the nearest.
fn snap(pixels: f64) -> i64 {
    let steps = pixels * STEPS as f64 + 0.5;
    if pixels.abs() > NEAR {
        return steps.floor() as i64;
    }
    // The same in 32 bits, where the cast is one instruction on ARMv7 and
    // not a library call; it truncates, so step down for a negative one.
    let truncated = steps as i32;
    (truncated - (truncated as f64 > steps) as i32) as i64
}

/// Whether an edge that runs `(dx, dy)` with the inside on its positive side
/// owns the pixel centres exactly on it: a left edge, which runs up the
/// frame, or a top edge, which runs right.
fn owns_ties(dx: i64, dy: i64) -> bool {
    dy < 0 || (dy == 0 && dx > 0)
}

/// The pixels of `run` (a half-open range of columns of row `y`) whose
/// centres are on the inside of the edge from `from` to `to`, or on it when
/// the edge owns its ties. `estimate` is about where the edge crosses the
/// row; the answer does not depend on it, only how fast it is found.
///
/// For corners within `NEAR`: every product fits 64 bits. This is the test
/// that decides; `Triangle::spans` calls it for the rows a crossing in
/// floating point leaves in doubt, and for horizontal edges.
#[inline(never)]
fn within(
    from: (i64, i64),
    to: (i64, i64),
    y: i32,
    estimate: i32,
    (low, high): (i32, i32),
) -> (i32, i32) {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let centre = y as i64 * STEPS + CENTRE;
    // Inside is `dx * (centre - from.1) - dy * (x - from.0) >= 0`, or `> 0`
    // for an edge that does not own its ties.
    let most = dx * (centre - from.1) - !owns_ties(dx, dy) as i64;
    if dy == 0 {
        return match most >= 0 {
            true => (low, high),
            false => (low, low),
        };
    }
    let inside = |x: i32| dy * (x as i64 * STEPS + CENTRE - from.0) <= most;
    if dy > 0 {
        // Inside up to some column.
        let mut last = estimate.clamp(low - 1, high - 1);
        while last + 1 < high && inside(last + 1) {
            last += 1;
        }
        while last >= low && !inside(last) {
            last -= 1;
        }
        (low, last + 1)
    } else {
        // Inside from some column on.
        let mut first = estimate.clamp(low, high);
        while first > low && inside(first - 1) {
            first -= 1;
        }
        while first < high && !inside(first) {
            first += 1;
        }
        (first, high)
    }
}

/// `within` for corners that are far: in 128 bits, and solved by division,
/// since no estimate in floating point is near enough to start from.
fn within_far(from: (i64, i64), to: (i64, i64), y: i32, (low, high): (i32, i32)) -> (i32, i32) {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let centre = y as i64 * STEPS + CENTRE;
    let most = dx as i128 * (centre - from.1) as i128 - !owns_ties(dx, dy) as i128;
    if dy == 0 {
        return match most >= 0 {
            true => (low, high),
            false => (low, low),
        };
    }
    // Inside is `dy * (x * STEPS + CENTRE - from.0) <= most`.
    let offset = (from.0 - CENTRE) as i128;
    let column = |steps: i128| steps.clamp(i32::MIN as i128, i32::MAX as i128) as i32;
    if dy > 0 {
        // Up to the last column at or before `most / dy`, rounded down.
        let last = (most.div_euclid(dy as i128) + offset).div_euclid(STEPS as i128);
        (low, column(last + 1).clamp(low, high))
    } else {
        // From the first column at or after `most / dy`, rounded up.
        let reach = -most.div_euclid(-dy as i128);
        let first = -(-(reach + offset)).div_euclid(STEPS as i128);
        (column(first).clamp(low, high), high)
    }
}

#[cfg(test)]
mod tests;
