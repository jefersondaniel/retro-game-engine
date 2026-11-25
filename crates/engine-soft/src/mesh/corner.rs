//! A corner of a mesh triangle, placed in the frame once a mesh a frame, and
//! the test that says two triangles are the halves of one upright rectangle,
//! which is then drawn with no edge to test (`Triangle::new`, `boxed`).

use super::{snap, NEAR};

/// Corners farther than this are not drawn, and neither is a triangle that
/// has one. A vertex position is an `f32`, which at this distance is good
/// to 131,072 pixels: there is no shape left to draw exactly, and the
/// 128-bit test holds every corner nearer than this. Cutting such triangles
/// at a guard band instead was considered and left out: it is code that
/// almost never runs, and two triangles cut apart can disagree about the
/// edge they share.
pub(super) const FARTHEST: f64 = (1u64 << 40) as f64;

/// One corner of a triangle, as a mesh vertex gives it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Corner {
    /// Where it is, in steps of 1/256 of a frame pixel.
    pub(super) at: (i64, i64),
    pub(super) far: bool,
    /// What it shows, in texels of the part of the texture the mesh draws.
    pub(super) texel: (f64, f64),
    /// Its homogeneous weight, greater than 0.
    pub(super) w: f64,
    /// Its colour.
    pub colour: [f32; 4],
}

impl Corner {
    /// `at` in frame pixels. `None` for a corner that cannot be drawn: one
    /// that is not a number, is absurdly far away, or has no weight.
    pub(crate) fn new(at: (f64, f64), texel: (f64, f64), w: f64, colour: [f32; 4]) -> Option<Self> {
        // Written so that a value that is not a number fails it.
        let placed = at.0.abs() <= FARTHEST && at.1.abs() <= FARTHEST;
        let shown = texel.0.is_finite() && texel.1.is_finite() && w > 0.0 && w.is_finite();
        (placed && shown).then(|| Self {
            at: (snap(at.0), snap(at.1)),
            far: at.0.abs() > NEAR || at.1.abs() > NEAR,
            texel,
            w,
            colour,
        })
    }
}

/// Whether the triangles `first` and `second` are together an upright
/// rectangle drawn as one picture: `first` has a square corner with its two
/// sides along the frame's axes, `second` is the other half across the
/// diagonal, the corners they share show the same texel, and the fourth
/// corner shows the texel `first`'s mapping gives it, exactly. All six
/// corners have one weight and one colour.
///
/// Such a pair covers exactly the pixels whose centres are in the
/// rectangle, and every one of them is mapped as `first` maps it: it is
/// drawn as `first` with nothing cut at the diagonal
/// (`Triangle::new`'s `boxed`).
pub(crate) fn make_a_rectangle(first: [&Corner; 3], second: [&Corner; 3]) -> bool {
    let like = |corner: &Corner| corner.w == first[0].w && corner.colour == first[0].colour;
    if !first.iter().chain(&second).all(|corner| like(corner)) {
        return false;
    }
    // The square corner, and the two ends of the diagonal: one straight up
    // or down from it, one straight across.
    let square = (0..3).find_map(|corner| {
        let (at, one, other) = (
            first[corner].at,
            first[(corner + 1) % 3],
            first[(corner + 2) % 3],
        );
        let upright = |up: &Corner, across: &Corner| {
            up.at.0 == at.0 && across.at.1 == at.1 && up.at.1 != at.1 && across.at.0 != at.0
        };
        if upright(one, other) {
            Some((first[corner], one, other))
        } else if upright(other, one) {
            Some((first[corner], other, one))
        } else {
            None
        }
    });
    let Some((square, up, across)) = square else {
        return false;
    };
    let fourth = (across.at.0, up.at.1);
    // What `first`'s mapping shows there: across and up from its square
    // corner by as much as its sides go. It must be that and nothing near
    // it: a difference too small to see in the numbers can still put a
    // pixel in the next texel. A coordinate that changes along one side
    // only, which is every rectangle not sheared in its texture, is compared
    // with the corner it must equal, with no arithmetic to round.
    let agrees = |of: &dyn Fn(&Corner) -> f64, fourth: f64| {
        let (square, up, across) = (of(square), of(up), of(across));
        if up == square {
            return fourth == across;
        }
        if across == square {
            return fourth == up;
        }
        // Sheared in its texture: `up + across - square`, and only when
        // neither step rounded, which each is shown by undoing it. A large
        // number can swallow a small one and leave a sum that looks right.
        let sum = up + across;
        let shown = sum - square;
        let exactly = sum - up == across && sum - across == up;
        exactly && shown + square == sum && sum - shown == square && fourth == shown
    };
    let mut found = [false; 3];
    for corner in second {
        if corner.at == up.at && corner.texel == up.texel {
            found[0] = true;
        } else if corner.at == across.at && corner.texel == across.texel {
            found[1] = true;
        } else if corner.at == fourth
            && agrees(&|corner| corner.texel.0, corner.texel.0)
            && agrees(&|corner| corner.texel.1, corner.texel.1)
        {
            found[2] = true;
        }
    }
    found == [true; 3]
}
