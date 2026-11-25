//! A triangle's coverage and texels, against the rule tried a pixel at a
//! time and against the arithmetic the shader does.

use super::edge::owns_ties;
use super::*;

pub(super) const CLIP: Area = Area {
    x0: 0,
    y0: 0,
    x1: 64,
    y1: 48,
};

pub(super) fn random(seed: &mut u32, range: u32) -> u32 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 17;
    *seed ^= *seed << 5;
    *seed % range
}

pub(super) fn corner(at: (f64, f64), texel: (f64, f64), w: f64) -> Corner {
    Corner::new(at, texel, w, [1.0; 4]).unwrap()
}

pub(super) fn whole(size: (u32, u32), repeats: (bool, bool)) -> Sampling {
    Sampling::new((0.0, 0.0, 1.0, 1.0), size, repeats).unwrap()
}

pub(super) fn triangle(corners: [Corner; 3], sampling: &Sampling) -> Option<Triangle> {
    held(&corners, CLIP, sampling, false).map(|(triangle, ..)| triangle)
}

/// A triangle, its colours as planes when asked for, and what it needs when
/// it is worked out from its corners.
pub(super) fn held(
    corners: &[Corner; 3],
    clip: Area,
    sampling: &Sampling,
    coloured: bool,
) -> Option<(Triangle, Option<[Plane; 4]>, Vec<Weighed>)> {
    let [a, b, c] = corners;
    let mut weighed = Vec::new();
    let (triangle, colours) =
        Triangle::new([a, b, c], clip, sampling, coloured, false, &mut weighed)?;
    Some((triangle, colours, weighed))
}

/// The texel a pixel shows, by whichever way the triangle finds it; `None`
/// for a pixel it does not cover.
pub(super) fn shown(
    (triangle, _, weighed): &(Triangle, Option<[Plane; 4]>, Vec<Weighed>),
    sampling: &Sampling,
    pixel: (i32, i32),
) -> Option<(usize, usize)> {
    let mut found = None;
    triangle.spans((pixel.1, pixel.1 + 1), |x, y, count| {
        let along = pixel.0 - x;
        if along < 0 || along >= count as i32 {
            return;
        }
        match triangle.run(x, y) {
            Run::Stepped { at, step } => {
                let texel = |at: Fixed, step: Fixed, size: u32, repeats: bool| {
                    let texel = at.wrapping_add(step.wrapping_mul(along as Fixed)) >> FIXED_SHIFT;
                    match repeats {
                        true => texel.rem_euclid(size as i64) as usize,
                        false => texel.clamp(0, size as i64 - 1) as usize,
                    }
                };
                found = Some((
                    texel(at.0, step.0, sampling.width, sampling.repeats.0),
                    texel(at.1, step.1, sampling.height, sampling.repeats.1),
                ));
            }
            Run::Each => {
                triangle.each_texel(sampling, weighed, (x, y, count), |pixel, column, row| {
                    if pixel as i32 == along {
                        found = Some((column, row));
                    }
                });
            }
        }
    });
    found
}

fn covered(triangle: Option<&Triangle>, rows: (i32, i32), counts: &mut [u32]) {
    let Some(triangle) = triangle else {
        return;
    };
    triangle.spans(rows, |x, y, count| {
        for x in x..x + count as i32 {
            counts[(y * CLIP.x1 + x) as usize] += 1;
        }
    });
}

/// Triangles that share edges cover every pixel of what they tile once:
/// none twice, which a translucent mesh would show, and none left out.
/// And the test in 128 bits gives what the one in 64 does.
#[test]
fn triangles_that_share_edges_cover_each_pixel_once() {
    let mut seed = 0x1234_5678;
    let sampling = whole((4, 4), (false, false));
    for case in 0..400 {
        // A rectangle with a point inside it, joined to its corners;
        // on whole and half pixels as often as anywhere else.
        let mut place = |range: u32| match case % 3 {
            0 => random(&mut seed, range) as f64,
            1 => random(&mut seed, range * 2) as f64 / 2.0,
            _ => random(&mut seed, range * 256) as f64 / 256.0 + 1.0 / 1024.0,
        };
        // Where the corners are once snapped, which is what is covered.
        let on_a_step = |pixels: f64| snap(pixels) as f64 / STEPS as f64;
        let (left, top) = (on_a_step(place(20)), on_a_step(place(16)));
        let (right, bottom) = (
            on_a_step(left + 1.0 + place(40)),
            on_a_step(top + 1.0 + place(28)),
        );
        let middle = (left + (right - left) * 0.37, top + (bottom - top) * 0.61);
        let ring = [(left, top), (right, top), (right, bottom), (left, bottom)];
        let mut counts = vec![0u32; (CLIP.x1 * CLIP.y1) as usize];
        let mut far_counts = counts.clone();
        for side in 0..4 {
            // Wound either way.
            let (mut from, mut to) = (ring[side], ring[(side + 1) % 4]);
            if (case + side) % 2 == 0 {
                std::mem::swap(&mut from, &mut to);
            }
            let corners = [middle, from, to].map(|at| corner(at, (0.0, 0.0), 1.0));
            let near = triangle(corners, &sampling);
            // In two bands, as the frame is drawn.
            covered(near.as_ref(), (0, 17), &mut counts);
            covered(near.as_ref(), (17, CLIP.y1), &mut counts);
            let far = near.map(|triangle| Triangle {
                far: true,
                ..triangle
            });
            covered(far.as_ref(), (0, CLIP.y1), &mut far_counts);
        }
        assert_eq!(counts, far_counts, "case {case}");
        for y in 0..CLIP.y1 {
            for x in 0..CLIP.x1 {
                let centre = (x as f64 + 0.5, y as f64 + 0.5);
                let inside =
                    centre.0 >= left && centre.0 < right && centre.1 >= top && centre.1 < bottom;
                assert_eq!(
                    counts[(y * CLIP.x1 + x) as usize],
                    inside as u32,
                    "case {case}: pixel ({x}, {y}) of {left} {top} {right} {bottom}"
                );
            }
        }
    }
}

/// Check a triangle made from corners at `at` against the rule tried a pixel
/// at a time over the clip, in integers wide enough for any corner: a pixel
/// is covered when its centre is inside all three edges, or on one that owns
/// it. `None` must be a triangle that covers nothing. How many it covers.
fn against_the_rule(at: [(f64, f64); 3], triangle: Option<&Triangle>, case: usize) -> u32 {
    let mut counts = vec![0u32; (CLIP.x1 * CLIP.y1) as usize];
    // In two bands, as the frame is drawn.
    covered(triangle, (0, 23), &mut counts);
    covered(triangle, (23, CLIP.y1), &mut counts);
    // The snapped corners, wound so that the inside is positive.
    let mut steps = at.map(|(x, y)| (snap(x) as i128, snap(y) as i128));
    let cross = |a: (i128, i128), b: (i128, i128), c: (i128, i128)| {
        (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0)
    };
    let area = cross(steps[0], steps[1], steps[2]);
    if area < 0 {
        steps.swap(1, 2);
    }
    let mut drawn = 0;
    for y in 0..CLIP.y1 {
        for x in 0..CLIP.x1 {
            let centre = (x as i128 * 256 + 128, y as i128 * 256 + 128);
            let inside = area != 0
                && (0..3).all(|edge| {
                    let (from, to) = (steps[edge], steps[(edge + 1) % 3]);
                    let side = cross(from, to, centre);
                    let owns = owns_ties((to.0 - from.0) as i64, (to.1 - from.1) as i64);
                    side > 0 || (side == 0 && owns)
                });
            assert_eq!(
                counts[(y * CLIP.x1 + x) as usize],
                inside as u32,
                "case {case}: pixel ({x}, {y}) of {at:?}"
            );
            drawn += inside as u32;
        }
    }
    drawn
}

/// Every pixel is covered or not as the exact rule says, tried a pixel
/// at a time: its centre inside all three edges, or on one that owns it.
/// Corners on whole and half pixels put many centres exactly on edges.
#[test]
fn coverage_is_the_exact_rule_at_every_pixel() {
    let sampling = whole((4, 4), (false, false));
    let mut seed = 0x51ed_270b;
    let mut drawn = 0;
    for case in 0..3000 {
        let mut place = |range: u32| match case % 4 {
            0 => random(&mut seed, range) as f64,
            1 => random(&mut seed, range * 2) as f64 / 2.0,
            2 => random(&mut seed, range * 256) as f64 / 256.0,
            // Now and then well outside the frame, for long shallow edges.
            _ => random(&mut seed, range * 40) as f64 - range as f64 * 20.0,
        };
        let at = [
            (place(64), place(48)),
            (place(64), place(48)),
            (place(64), place(48)),
        ];
        let made = triangle(at.map(|at| corner(at, (0.0, 0.0), 1.0)), &sampling);
        drawn += against_the_rule(at, made.as_ref(), case);
    }
    assert!(drawn > 100_000, "{drawn}");
}

/// The same for triangles with corners far from the frame, up to tens of
/// billions of pixels off, whose edges are tested in 128 bits: against the
/// rule itself and not against another way through the same code.
#[test]
fn far_triangles_are_covered_as_the_exact_rule_says() {
    let sampling = whole((4, 4), (false, false));
    let mut seed = 0x0f0f_1234;
    let (mut drawn, mut partly, mut far) = (0, 0, 0);
    for case in 0..1500 {
        // In or about the frame: on whole pixels, on halves, anywhere.
        let close = |seed: &mut u32| {
            let place = |seed: &mut u32, range: u32| match case % 3 {
                0 => random(seed, range) as f64,
                1 => random(seed, range * 2) as f64 / 2.0,
                _ => random(seed, range * 256) as f64 / 256.0,
            };
            (place(seed, 80) - 8.0, place(seed, 64) - 8.0)
        };
        let reach = [5.0e6, 1.0e9, 6.0e10][case % 3];
        let off = |seed: &mut u32| {
            let along = |seed: &mut u32| random(seed, 2_000_001) as f64 / 1.0e6 - 1.0;
            (along(seed) * reach, along(seed) * reach)
        };
        // One far corner or two.
        let at = match case % 2 {
            0 => [close(&mut seed), off(&mut seed), off(&mut seed)],
            _ => [close(&mut seed), close(&mut seed), off(&mut seed)],
        };
        let made = triangle(at.map(|at| corner(at, (0.0, 0.0), 1.0)), &sampling);
        far += made.as_ref().is_some_and(|triangle| triangle.far) as u32;
        let covers = against_the_rule(at, made.as_ref(), case);
        drawn += covers;
        partly += (covers > 0 && covers < (CLIP.x1 * CLIP.y1) as u32) as u32;
    }
    // Not all of the frame or none of it: edges crossed it.
    assert!(
        drawn > 100_000 && partly > 200 && far > 500,
        "{drawn} drawn, {partly} partly, {far} far"
    );
}

/// Corners far from the frame: a triangle that reaches it is drawn, one
/// whose area the rounded products would call nothing included.
#[test]
fn a_triangle_with_far_corners_covers_what_it_should() {
    let sampling = whole((4, 4), (false, false));
    let far = 30_000_000.0;
    let corners = [(-far, -far), (far, -far), (10.25, 20.0)];
    let corners = corners.map(|at| corner(at, (0.0, 0.0), 1.0));
    let triangle_ = triangle(corners, &sampling);
    assert!(triangle_.as_ref().is_some_and(|triangle| triangle.far));
    let mut counts = vec![0u32; (CLIP.x1 * CLIP.y1) as usize];
    covered(triangle_.as_ref(), (0, CLIP.y1), &mut counts);
    // Its sides fall a pixel across for each pixel down, to the point
    // at (10.25, 20): a row's centre line is inside for as far either
    // side of 10.25 as the point is below it, and no row is from it on.
    let row = |counts: &[u32], y: i32| {
        let cells = &counts[(y * CLIP.x1) as usize..((y + 1) * CLIP.x1) as usize];
        let first = cells.iter().position(|&count| count == 1);
        (first, cells.iter().sum::<u32>())
    };
    assert_eq!(row(&counts, 19), (Some(10), 1));
    assert_eq!(row(&counts, 10), (Some(1), 19));
    assert_eq!(row(&counts, 0), (Some(0), 30));
    assert!(counts[(20 * CLIP.x1) as usize..]
        .iter()
        .all(|&count| count == 0));

    // A sliver whose doubled area is 64 steps of a product of 2^38 each
    // way: the pixel centre at (0.5, 0.5) is on the edge it owns.
    let large = (1u64 << 30) as f64;
    let corners = [(large, large - 0.25), (0.0, 0.0), (1.0, 1.0)];
    let sliver = triangle(corners.map(|at| corner(at, (0.0, 0.0), 1.0)), &sampling);
    let mut counts = vec![0u32; (CLIP.x1 * CLIP.y1) as usize];
    covered(sliver.as_ref(), (0, CLIP.y1), &mut counts);
    assert_eq!(counts[0], 1, "the sliver covers the first pixel");
}

/// Two triangles are one rectangle only when the fourth corner's texel is
/// exactly what the first's mapping gives: also when a large coordinate
/// swallows a small one in the sum that says so.
#[test]
fn a_rectangle_is_made_only_of_halves_that_agree() {
    let pair = |square: f64, up: f64, across: f64, fourth: f64| {
        let first = [
            corner((0.0, 0.0), (square, 0.5), 1.0),
            corner((0.0, 4.0), (up, 0.5), 1.0),
            corner((4.0, 0.0), (across, 0.5), 1.0),
        ];
        let second = [
            corner((4.0, 4.0), (fourth, 0.5), 1.0),
            corner((0.0, 4.0), (up, 0.5), 1.0),
            corner((4.0, 0.0), (across, 0.5), 1.0),
        ];
        let [a, b, c] = &first;
        let [d, e, f] = &second;
        make_a_rectangle([a, b, c], [d, e, f])
    };
    let huge = (1u64 << 54) as f64;
    assert!(pair(0.0, 0.0, 8.0, 8.0));
    assert!(pair(1.0, 3.0, 9.0, 11.0));
    assert!(!pair(1.0, 3.0, 9.0, 11.0 + 1.0e-9));
    // `(2^54 + 1) - 2^54` is 0 in an `f64`, and 0 is not what it shows.
    assert!(!pair(huge, huge, 1.0, 0.0));
    assert!(pair(huge, huge, 1.0, 1.0));
    // A sum that rounds proves nothing, and the pair is left as two: here
    // the fourth corner is right, and `2^53 + 3` is not a number to say so.
    let big = (1u64 << 53) as f64;
    assert!(!pair(1.0, big, 3.0, big + 2.0));
}

/// Check that `fast` draws the runs it would with every row put to the exact
/// test, in the 128 bits that need no estimate. How many runs.
fn rows_as_the_exact_test_gives(fast: &Triangle, what: &str) -> u64 {
    let mut slow = Triangle { far: true, ..*fast };
    for crossing in &mut slow.crossing {
        if crossing.how != Edge::Level {
            crossing.how = Edge::Exact;
        }
    }
    let spans = |triangle: &Triangle| {
        let mut spans = Vec::new();
        triangle.spans((0, 4096), |x, y, count| spans.push((y, x, count)));
        spans
    };
    let (found, expected) = (spans(fast), spans(&slow));
    assert!(found == expected, "{what}");
    expected.len() as u64
}

/// An edge made to pass through a pixel's centre on the last row of the
/// tallest frame, or a 256th of a pixel to either side of it, after 4,095
/// rows of steps: where the crossing worked out in fixed point is furthest
/// from the true one, and must know that it cannot say.
#[test]
fn an_edge_through_a_centre_on_the_last_row_is_decided_exactly() {
    let frame = Area {
        x0: 0,
        y0: 0,
        x1: 4096,
        y1: 4096,
    };
    let sampling = whole((4, 4), (false, false));
    let hair = 1.0 / 256.0;
    let (mut cases, mut doubted, mut decided) = (0, 0, 0);
    // How many columns the edge moves in its 4,095 rows: none, one, a
    // third of a column a row, a column a row, and the same leftwards.
    for moves in [
        0.0, 1.0, 3.0, 1365.0, 2047.0, 4095.0, -1.0, -1365.0, -4095.0,
    ] {
        let left = 2048.0 - (moves / 2.0f64).floor();
        for (top, bottom) in [
            (0.0, 0.0),
            (hair, 0.0),
            (0.0, hair),
            (0.0, -hair),
            (-hair, hair),
        ] {
            for side in [-1.0, 1.0] {
                let at = [
                    (left + 0.5 + top, 0.5),
                    (left + moves + 0.5 + bottom, 4095.5),
                    // Below the frame, so that the last row is in the triangle.
                    (left + moves / 2.0 + side * 1500.25, 4200.5),
                ];
                let corners = at.map(|at| corner(at, (0.0, 0.0), 1.0));
                let (fast, ..) = held(&corners, frame, &sampling, false).unwrap();
                rows_as_the_exact_test_gives(&fast, &format!("{at:?}"));
                cases += 1;
                // The made edge, wherever the winding put it, and whether
                // its crossing of the last row is one it cannot call: it is
                // through the centre exactly when the bottom corner is.
                let ends = [
                    (snap(at[0].0), snap(at[0].1)),
                    (snap(at[1].0), snap(at[1].1)),
                ];
                let edge = (0..3)
                    .find(|&edge| {
                        let pair = [fast.at[edge], fast.at[(edge + 1) % 3]];
                        pair == ends || pair == [ends[1], ends[0]]
                    })
                    .unwrap();
                let crossing = &fast.crossing[edge];
                assert!(
                    matches!(crossing.how, Edge::Ends | Edge::Starts),
                    "{at:?}: in fixed point"
                );
                let down = (4095 - fast.area.y0) as Fixed;
                let crosses = crossing
                    .at_first_row
                    .wrapping_add(crossing.a_row.wrapping_mul(down));
                let past = crosses as u32;
                let cannot_say = past <= crossing.doubt || past >= u32::MAX - crossing.doubt;
                assert_eq!(cannot_say, bottom == 0.0, "{at:?}");
                match cannot_say {
                    true => doubted += 1,
                    false => decided += 1,
                }
            }
        }
    }
    assert_eq!(cases, 90);
    // Edges through the centre are left to the exact test, and those a
    // 256th of a pixel off it are called.
    assert_eq!((doubted, decided), (36, 54));
}

/// The crossing that decides a row gives the pixels the exact test gives,
/// where its error has room to show: frames 4,096 rows tall, corners up to
/// the furthest that are near, edges close to level and close to upright.
#[test]
fn the_fast_edge_test_is_the_exact_one_on_the_largest_frames() {
    let whole_frame = Area {
        x0: 0,
        y0: 0,
        x1: 4096,
        y1: 4096,
    };
    let sampling = whole((4, 4), (false, false));
    let mut seed = 0x7f4a_7c15;
    let (mut rows_compared, mut decided, mut exact) = (0u64, 0, 0);
    for case in 0..160 {
        let reach = match case % 4 {
            0 => 4096.0,
            1 => 65_536.0,
            _ => NEAR,
        };
        let place = |seed: &mut u32| {
            let along = random(seed, 1 << 20) as f64 / (1 << 20) as f64;
            let at = (along * 2.0 - 1.0) * reach;
            // On the grid, on half pixels, anywhere.
            match case % 3 {
                0 => at.round(),
                1 => (at * 2.0).round() / 2.0,
                _ => at,
            }
        };
        // Two corners anywhere, and one in or near the frame so that the
        // triangle is often in it.
        let near = (
            random(&mut seed, 4096) as f64,
            random(&mut seed, 4096) as f64 + 0.5,
        );
        let first = (place(&mut seed), place(&mut seed));
        let second = (place(&mut seed), place(&mut seed));
        // Now and then an edge so close to level that where it crosses a
        // row is too far off to hold, and every row is put to the test.
        let at = match case % 5 {
            0 => {
                let lift = random(&mut seed, 512) as f64 / 256.0 - 1.0;
                [
                    (first.0, near.1 - 0.75),
                    (second.0, near.1 + lift),
                    (near.0, near.1 + 300.0),
                ]
            }
            _ => [first, second, near],
        };
        let corners = at.map(|at| corner(at, (0.0, 0.0), 1.0));
        // Now and then a clip that begins well into the frame, which is
        // where the crossings are then counted from.
        let clip = match case % 3 {
            0 => Area {
                x0: 1500,
                y0: 900,
                ..whole_frame
            },
            _ => whole_frame,
        };
        let Some((fast, ..)) = held(&corners, clip, &sampling, false) else {
            continue;
        };
        for crossing in &fast.crossing {
            match crossing.how {
                Edge::Ends | Edge::Starts => decided += 1,
                Edge::Exact => exact += 1,
                Edge::Level => {}
            }
        }
        rows_compared += rows_as_the_exact_test_gives(&fast, &format!("case {case}: {at:?}"));
    }
    assert!(rows_compared > 50_000, "{rows_compared}");
    assert!(
        decided > 100 && exact > 10,
        "{decided} decided, {exact} exact"
    );
}

/// A 64-bit integer made an `f64` in two halves is the `f64` the cast gives.
#[test]
fn an_integer_in_two_halves_is_the_cast() {
    let narrow =
        |value: i64| ((value >> 32) as i32 as f64) * FIXED_ONE as f64 + value as u32 as f64;
    let mut seed = 99;
    let mut values = vec![
        0,
        1,
        -1,
        i64::MAX,
        i64::MIN,
        1 << 53,
        (1 << 53) + 1,
        -(1 << 62) - 3,
    ];
    for _ in 0..2000 {
        let high = random(&mut seed, u32::MAX) as i64;
        let low = random(&mut seed, u32::MAX) as i64;
        let value = (high << 32 | low) >> random(&mut seed, 60);
        values.extend([value, -value]);
    }
    for value in values {
        assert_eq!(narrow(value), value as f64, "{value}");
    }
}
