//! The texel and the colour of each pixel of a triangle, from what
//! `Triangle::new` set up: `run` says how a run of pixels finds its texels
//! (stepped in fixed point, or a pixel at a time), `each_texel` finds them a
//! pixel at a time, and `tints` gives each pixel's colour when the corners'
//! differ. Everything is counted from the triangle's origin, never from
//! where a run begins, so a clip does not change what a pixel shows.

use super::{Map, Plane, Run, Sampling, Triangle, Weighed, CENTRE, STEPPED_BELOW, STEPS};
use crate::quad::{step_to_fixed, to_fixed};
use crate::source::Fixed;

impl Triangle {
    /// How the run of pixels from `(x, y)` finds its texels.
    pub(crate) fn run(&self, x: i32, y: i32) -> Run {
        let (right, down) = (x - self.origin.0, y - self.origin.1);
        let from = |at: Fixed, across: Fixed, below: Fixed| {
            at.wrapping_add(across.wrapping_mul(right as Fixed))
                .wrapping_add(below.wrapping_mul(down as Fixed))
        };
        match &self.map {
            Map::Stepped {
                at,
                right: across,
                down: below,
            } => Run::Stepped {
                at: (from(at.0, across.0, below.0), from(at.1, across.1, below.1)),
                step: *across,
            },
            // One `w` for the whole row: the row is flat, at that weight.
            // It is stepped from the field's first column, as a flat
            // triangle is, and not from where this run begins, which a clip
            // decides. Divided, and not multiplied by one over the weight:
            // a coordinate that is the same at every corner then comes out
            // as exactly that.
            Map::Planes {
                u,
                v,
                over_w: Some(over_w),
                shared,
            } if over_w.dx == 0.0 => {
                let down = down as f64;
                let w = over_w.at(0.0, down);
                let along = |plane: &Plane, shared: bool| match shared {
                    true => (plane.at, 0.0),
                    false => (plane.at(0.0, down) / w, plane.dx / w),
                };
                let (u, v) = (along(u, shared.0), along(v, shared.1));
                let (start, step) = ((u.0, v.0), (u.1, v.1));
                let reach = self.wide as f64;
                let small = |start: f64, step: f64| {
                    start.abs() < STEPPED_BELOW && (start + step * reach).abs() < STEPPED_BELOW
                };
                match small(start.0, step.0) && small(start.1, step.1) {
                    true => {
                        let step = (step_to_fixed(step.0), step_to_fixed(step.1));
                        Run::Stepped {
                            at: (
                                from(to_fixed(start.0), step.0, 0),
                                from(to_fixed(start.1), step.1, 0),
                            ),
                            step,
                        }
                    }
                    false => Run::Each,
                }
            }
            Map::Planes { .. } | Map::Corners(_) => Run::Each,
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
    /// `weighed` is what `Triangle::new` added to.
    pub(crate) fn each_texel(
        &self,
        sampling: &Sampling,
        weighed: &[Weighed],
        (x, y, count): (i32, i32, usize),
        mut put: impl FnMut(usize, usize, usize),
    ) {
        let (u, v, over_w, shared) = match &self.map {
            Map::Planes {
                u,
                v,
                over_w,
                shared,
            } => (u, v, over_w, shared),
            Map::Corners(index) => {
                let Some(Weighed {
                    shared,
                    texel,
                    over_w,
                    ..
                }) = weighed.get(*index as usize)
                else {
                    return;
                };
                for pixel in 0..count {
                    let inside = self.inside(x + pixel as i32, y);
                    let sum = |of: &dyn Fn(usize) -> f64| {
                        (0..3)
                            .map(|corner| inside[corner] * of(corner))
                            .sum::<f64>()
                    };
                    let w = sum(&|corner| over_w[corner]);
                    let u = shared
                        .0
                        .unwrap_or_else(|| sum(&|corner| texel[corner].0) / w);
                    let v = shared
                        .1
                        .unwrap_or_else(|| sum(&|corner| texel[corner].1) / w);
                    put(pixel, sampling.column(u), sampling.row(v));
                }
                return;
            }
            Map::Stepped { .. } => return,
        };
        let (right, down) = ((x - self.origin.0) as f64, (y - self.origin.1) as f64);
        // Divided, as in `run`, unless every corner has the same; which is
        // asked once, and not at every pixel.
        let divided = match over_w {
            Some(over_w) => (
                Some(over_w).filter(|_| !shared.0),
                Some(over_w).filter(|_| !shared.1),
            ),
            None => (None, None),
        };
        match divided {
            (Some(over_w), Some(_)) => {
                for pixel in 0..count {
                    let right = right + pixel as f64;
                    let w = over_w.at(right, down);
                    put(
                        pixel,
                        sampling.column(u.at(right, down) / w),
                        sampling.row(v.at(right, down) / w),
                    );
                }
            }
            _ => {
                let of = |plane: &Plane, over_w: Option<&Plane>, right: f64| match over_w {
                    Some(over_w) => plane.at(right, down) / over_w.at(right, down),
                    None => plane.at(right, down),
                };
                for pixel in 0..count {
                    let right = right + pixel as f64;
                    put(
                        pixel,
                        sampling.column(of(u, divided.0, right)),
                        sampling.row(of(v, divided.1, right)),
                    );
                }
            }
        }
    }

    /// The colour of each of the `count` pixels from `(x, y)`, interpolated
    /// from the corners' through `planes`, as `tint(pixel)`'s result.
    /// `weighed` is what `Triangle::new` added to.
    pub(crate) fn tints<'a>(
        &'a self,
        planes: &'a [Plane; 4],
        weighed: &'a [Weighed],
        (x, y): (i32, i32),
    ) -> impl Fn(usize) -> [f32; 4] + 'a {
        let (right, down) = ((x - self.origin.0) as f64, (y - self.origin.1) as f64);
        let corners = match self.map {
            Map::Corners(index) => weighed.get(index as usize),
            _ => None,
        };
        move |pixel| {
            if let Some(Weighed { colour, over_w, .. }) = corners {
                let inside = self.inside(x + pixel as i32, y);
                let sum = |of: &dyn Fn(usize) -> f64| {
                    (0..3)
                        .map(|corner| inside[corner] * of(corner))
                        .sum::<f64>()
                };
                let w = sum(&|corner| over_w[corner]);
                return [0, 1, 2, 3]
                    .map(|channel| (sum(&|corner| colour[corner][channel]) / w) as f32);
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
