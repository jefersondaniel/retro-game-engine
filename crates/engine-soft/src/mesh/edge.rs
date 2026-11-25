//! The exact test of one row of pixels against one edge of a triangle, in
//! integers: what `Triangle::spans` falls back on when where the edge
//! crosses the row is too close to a pixel's centre to call, or too far off
//! to hold in fixed point. 64 bits for corners near the frame, 128 for the
//! rest.

use super::{CENTRE, STEPS};

/// Whether an edge that runs `(dx, dy)` with the inside on its positive side
/// owns the pixel centres exactly on it: a left edge, which runs up the
/// frame, or a top edge, which runs right.
pub(super) fn owns_ties(dx: i64, dy: i64) -> bool {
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
pub(super) fn within(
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
pub(super) fn within_far(
    from: (i64, i64),
    to: (i64, i64),
    y: i32,
    (low, high): (i32, i32),
) -> (i32, i32) {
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
