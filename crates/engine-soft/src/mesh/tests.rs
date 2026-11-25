//! A triangle's coverage and texels, against the rule tried a pixel at a
//! time and against the arithmetic the shader does.

use super::corner::FARTHEST;
use super::edge::owns_ties;
use super::*;

const CLIP: Area = Area {
    x0: 0,
    y0: 0,
    x1: 64,
    y1: 48,
};

fn random(seed: &mut u32, range: u32) -> u32 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 17;
    *seed ^= *seed << 5;
    *seed % range
}

fn corner(at: (f64, f64), texel: (f64, f64), w: f64) -> Corner {
    Corner::new(at, texel, w, [1.0; 4]).unwrap()
}

fn whole(size: (u32, u32), repeats: (bool, bool)) -> Sampling {
    Sampling::new((0.0, 0.0, 1.0, 1.0), size, repeats).unwrap()
}

fn triangle(corners: [Corner; 3], sampling: &Sampling) -> Option<Triangle> {
    held(&corners, CLIP, sampling, false).map(|(triangle, ..)| triangle)
}

/// A triangle, its colours as planes when asked for, and what it needs when
/// it is worked out from its corners.
fn held(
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
fn shown(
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
        let Some(triangle) = triangle(at.map(|at| corner(at, (0.0, 0.0), 1.0)), &sampling) else {
            continue;
        };
        let mut counts = vec![0u32; (CLIP.x1 * CLIP.y1) as usize];
        covered(Some(&triangle), (0, 23), &mut counts);
        covered(Some(&triangle), (23, CLIP.y1), &mut counts);
        // The snapped corners, wound so that the inside is positive.
        let mut steps = at.map(|(x, y)| (snap(x) as i128, snap(y) as i128));
        let cross = |a: (i128, i128), b: (i128, i128), c: (i128, i128)| {
            (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0)
        };
        if cross(steps[0], steps[1], steps[2]) < 0 {
            steps.swap(1, 2);
        }
        for y in 0..CLIP.y1 {
            for x in 0..CLIP.x1 {
                let centre = (x as i128 * 256 + 128, y as i128 * 256 + 128);
                let inside = (0..3).all(|edge| {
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
    }
    assert!(drawn > 100_000, "{drawn}");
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

/// Each pixel's texel is the one the shader would work out, however the
/// run finds it: stepped, stepped a row at a time in perspective, or a
/// pixel at a time.
#[test]
fn a_run_finds_the_texel_each_pixel_maps_to() {
    const SIZE: (u32, u32) = (8, 4);
    let mut seed = 0x0bad_cafe;
    let mut kinds = [0u32; 3];
    for case in 0..900 {
        let repeats = (case % 2 == 0, case % 4 >= 2);
        let sampling = whole(SIZE, repeats);
        let mut number = |range: u32| random(&mut seed, range * 64) as f64 / 64.0;
        let at = [
            (number(20), number(16)),
            (30.0 + number(30), number(24)),
            (number(40), 24.0 + number(20)),
        ];
        // Around the texture and past it; now and then, very far past.
        let reach = match case % 7 {
            6 => 3.0e9,
            _ => 1.0,
        };
        let mut texel = || ((number(24) - 8.0) * reach, number(12) - 4.0);
        let texel = [texel(), texel(), texel()];
        // Flat, in perspective, and in perspective with a weight that
        // changes down the frame alone.
        let w = match case % 3 {
            0 => [1.0; 3],
            1 => [1.0, 1.0 + number(3), 1.0 + number(2)],
            _ => {
                let down = |y: f64| 1.0 / (1.0 + y / 40.0);
                [down(at[0].1), down(at[1].1), down(at[2].1)]
            }
        };
        let corners = [0, 1, 2].map(|index| corner(at[index], texel[index], w[index]));
        let Some((triangle, _, weighed)) = held(&corners, CLIP, &sampling, false) else {
            continue;
        };
        // What the shader works out, from the snapped corners.
        let snapped = at.map(|(x, y)| (snap(x) as f64 / 256.0, snap(y) as f64 / 256.0));
        let expected = |x: i32, y: i32| {
            let point = (x as f64 + 0.5, y as f64 + 0.5);
            let area = |a: (f64, f64), b: (f64, f64), c: (f64, f64)| {
                (b.0 - a.0) * (c.1 - a.1) - (c.0 - a.0) * (b.1 - a.1)
            };
            let whole = area(snapped[0], snapped[1], snapped[2]);
            let weights = [
                area(point, snapped[1], snapped[2]) / whole / w[0],
                area(snapped[0], point, snapped[2]) / whole / w[1],
                area(snapped[0], snapped[1], point) / whole / w[2],
            ];
            let total: f64 = weights.iter().sum();
            let of = |values: [f64; 3]| {
                (0..3)
                    .map(|index| values[index] * weights[index])
                    .sum::<f64>()
                    / total
            };
            (
                of(texel.map(|texel| texel.0)),
                of(texel.map(|texel| texel.1)),
            )
        };
        let wrapped = |value: f64, size: u32, repeats: bool| match repeats {
            true => (value.floor() as i64).rem_euclid(size as i64),
            false => (value.floor() as i64).clamp(0, size as i64 - 1),
        };
        triangle.spans((0, CLIP.y1), |x, y, count| {
            let mut found = vec![(0i64, 0i64); count];
            match triangle.run(x, y) {
                Run::Stepped { at, step } => {
                    kinds[(w[0] != w[1]) as usize] += 1;
                    for (pixel, found) in found.iter_mut().enumerate() {
                        let along = |at: Fixed, step: Fixed| {
                            at.wrapping_add(step.wrapping_mul(pixel as Fixed)) >> FIXED_SHIFT
                        };
                        let of = |texel: i64, size: u32, repeats: bool| match repeats {
                            true => texel.rem_euclid(size as i64),
                            false => texel.clamp(0, size as i64 - 1),
                        };
                        *found = (
                            of(along(at.0, step.0), SIZE.0, repeats.0),
                            of(along(at.1, step.1), SIZE.1, repeats.1),
                        );
                    }
                }
                Run::Each => {
                    kinds[2] += 1;
                    triangle.each_texel(
                        &sampling,
                        &weighed,
                        (x, y, count),
                        |pixel, column, row| {
                            found[pixel] = (column as i64, row as i64);
                        },
                    );
                }
            }
            for (pixel, found) in found.iter().enumerate() {
                let (u, v) = expected(x + pixel as i32, y);
                // A coordinate within a hair of a texel's edge may fall
                // either side of it; anywhere else, the texel is known.
                // (A hair is wider for the very large coordinates.)
                let hair = 1.0 / 4096.0 * reach.max(1.0) / 1.0e3_f64.min(reach);
                let near_edge = |value: f64| (value - value.round()).abs() < hair.max(1.0 / 4096.0);
                if near_edge(u) || near_edge(v) {
                    continue;
                }
                let column = wrapped(u, SIZE.0, repeats.0);
                let row = wrapped(v, SIZE.1, repeats.1);
                assert_eq!(
                    *found,
                    (column, row),
                    "case {case}: pixel ({}, {y}) at texel ({u}, {v})",
                    x + pixel as i32
                );
            }
        });
    }
    // Every way of finding a run's texels was taken.
    assert!(kinds.iter().all(|&taken| taken > 50), "{kinds:?}");
}

/// A coordinate exactly on the edge between two texels is the upper
/// texel's, whichever way it runs: GL's rule for nearest sampling.
#[test]
fn a_coordinate_on_a_texel_edge_rounds_down() {
    let sampling = whole((8, 1), (false, false));
    // One texel a pixel, with pixel centres on texel edges, rising and
    // falling along the row.
    for (from, to) in [(0.5, 8.5), (8.5, 0.5)] {
        let corners = [
            corner((0.0, 0.0), (from, 0.5), 1.0),
            corner((8.0, 0.0), (to, 0.5), 1.0),
            corner((0.0, 8.0), (from, 0.5), 1.0),
        ];
        let triangle = triangle(corners, &sampling).unwrap();
        let Run::Stepped { at, step } = triangle.run(0, 0) else {
            panic!("a flat triangle is stepped");
        };
        let texels: Vec<i64> = (0..7)
            .map(|pixel| (at.0 + step.0 * pixel) >> FIXED_SHIFT)
            .collect();
        let expected: Vec<i64> = match from < to {
            true => (1..8).collect(),
            false => (2..9).rev().collect(),
        };
        assert_eq!(texels, expected, "from {from} to {to}");
    }
}

/// Hostile vertex data draws something or nothing, and never panics.
#[test]
fn extreme_corners_are_drawn_or_left_out_without_a_panic() {
    let sampling = whole((1, 1), (true, false));
    let huge = [1.0e30, -1.0e30, 3.0e9, -3.0e9, 0.0];
    let weights = [1.0, 1.0e-38, 1.0e38];
    let mut seed = 7;
    for case in 0..400 {
        let mut pick = |values: &[f64]| values[random(&mut seed, values.len() as u32) as usize];
        let corners = [(3.0, 2.0), (50.0, 9.0), (20.0, 40.0)].map(|at| {
            let at = match case % 5 {
                0 => (at.0 * 1.0e9, at.1),
                _ => at,
            };
            Corner::new(at, (pick(&huge), pick(&huge)), pick(&weights), [1.0; 4])
        });
        let [Some(a), Some(b), Some(c)] = corners else {
            continue;
        };
        let Some((triangle, _, weighed)) = held(&[a, b, c], CLIP, &sampling, true) else {
            continue;
        };
        triangle.spans((0, CLIP.y1), |x, y, count| {
            if let Run::Each = triangle.run(x, y) {
                triangle.each_texel(&sampling, &weighed, (x, y, count), |_, column, row| {
                    assert_eq!((column, row), (0, 0));
                });
            }
        });
    }
    assert!(Corner::new((f64::NAN, 0.0), (0.0, 0.0), 1.0, [1.0; 4]).is_none());
    // Past the distance at which a position still says where something is.
    assert!(Corner::new((FARTHEST * 2.0, 0.0), (0.0, 0.0), 1.0, [1.0; 4]).is_none());
    assert!(Corner::new((FARTHEST, -FARTHEST), (0.0, 0.0), 1.0, [1.0; 4]).is_some());
    assert!(Corner::new((0.0, 0.0), (f64::INFINITY, 0.0), 1.0, [1.0; 4]).is_none());
    assert!(Corner::new((0.0, 0.0), (0.0, 0.0), 0.0, [1.0; 4]).is_none());
}

/// A clip does not change the texel of a pixel that stays visible: texels
/// are counted from the triangle's own first pixel, wherever a clip starts
/// a row or the triangle. Tried where it would show, with pixels whose
/// coordinate is on a texel's edge or a hair below one.
#[test]
fn a_clip_does_not_move_a_texel() {
    let hair = 1.0 / (1u32 << 18) as f64;
    // A third of a texel a pixel: every third pixel is exactly on an edge,
    // or a hair below it, where it is the texel below's.
    let fixtures = [
        (
            (2, 1),
            [0.0, 2.0, 0.0],
            [Some(0), Some(0), Some(0), None, Some(1), Some(1)],
        ),
        (
            (4, 1),
            [1.0 - hair, 3.0 - hair, 1.0 - hair],
            [Some(0), Some(1), Some(1), Some(1), Some(2), Some(2)],
        ),
    ];
    for (size, across, expected) in fixtures {
        let sampling = whole(size, (false, false));
        let corners = [
            corner((0.5, 0.5), (across[0], 0.5), 1.0),
            corner((6.5, 0.5), (across[1], 0.5), 1.0),
            corner((0.5, 6.5), (across[2], 0.5), 1.0),
        ];
        let whole = held(&corners, CLIP, &sampling, false).unwrap();
        for y in 0..6 {
            for x in 0..6 - y {
                let uncut = shown(&whole, &sampling, (x, y)).expect("covered");
                if let Some(column) = expected[x as usize] {
                    assert_eq!(uncut.0, column, "pixel ({x}, {y}) of {across:?}");
                }
                // Cut at every column and row up to the pixel.
                for (left, top) in (0..=x).flat_map(|left| (0..=y).map(move |top| (left, top))) {
                    let clip = Area {
                        x0: left,
                        y0: top,
                        ..CLIP
                    };
                    let cut = held(&corners, clip, &sampling, false).unwrap();
                    assert_eq!(
                        shown(&cut, &sampling, (x, y)),
                        Some(uncut),
                        "pixel ({x}, {y}) of {across:?}, cut at ({left}, {top})"
                    );
                }
            }
        }
    }
}

/// A coordinate that is the same at every corner is that coordinate at
/// every pixel, whatever the corners weigh: a hair below a texel's edge it
/// is the texel below's, flat or in perspective, and exactly on one it is
/// the texel above's, also when the weights are two million times apart.
#[test]
fn a_coordinate_all_corners_share_is_that_at_every_pixel() {
    let sampling = whole((2, 1), (false, false));
    let places = [(0.0, 0.0), (2.0, 0.0), (0.0, 3.0)];
    let heavy = (1u32 << 21) as f64;
    let cases = [
        (1.0 - 1.0 / (1u32 << 19) as f64, [1.0, 1.0, 1.0], 0),
        (1.0 - 1.0 / (1u32 << 19) as f64, [1.0, 2.0, 4.0], 0),
        (1.0, [1.0, 1.0, 1.0], 1),
        (1.0, [1.0, 2.0, 4.0], 1),
        (1.0, [1.0, heavy, heavy], 1),
    ];
    for (texel, weights, column) in cases {
        let corners = [0, 1, 2].map(|index| corner(places[index], (texel, 0.5), weights[index]));
        let made = held(&corners, CLIP, &sampling, false).unwrap();
        for pixel in [(0, 0), (1, 0), (0, 1)] {
            assert_eq!(
                shown(&made, &sampling, pixel),
                Some((column, 0)),
                "{texel} with weights {weights:?} at {pixel:?}"
            );
        }
    }
}

/// A triangle whose planes cannot be trusted is worked out from its corners,
/// which gives the pixels on an edge what the two corners of that edge
/// give: a sliver 130,000 pixels long that crosses the frame, flat and in
/// perspective, and weights 2^60 times apart.
#[test]
fn what_planes_would_lose_is_worked_out_from_the_corners() {
    let one_pixel = Area {
        x0: 0,
        y0: 0,
        x1: 1,
        y1: 1,
    };
    // The pixel's centre is the middle of the edge between the second and
    // third corners; the first is a pixel's width off that edge.
    let sliver = [
        (65_534.5, 65_533.5),
        (-65_534.5, -65_533.5),
        (65_535.5, 65_534.5),
    ];
    let near_tenth = 0.1f32 as f64 * 1024.0;
    let cases = [
        (1024, [near_tenth, 512.0, 512.0], [1.0, 1.0, 1.0], 512),
        (4, [3.0, 1.5, 1.5], [1.0, 524_288.0, 524_288.0], 1),
    ];
    for (width, texels, weights, column) in cases {
        let sampling = whole((width, 1), (false, false));
        let corners =
            [0, 1, 2].map(|index| corner(sliver[index], (texels[index], 0.5), weights[index]));
        let made = held(&corners, one_pixel, &sampling, false).unwrap();
        assert!(matches!(made.0.map, Map::Corners(_)), "{texels:?}");
        assert_eq!(
            shown(&made, &sampling, (0, 0)),
            Some((column, 0)),
            "{texels:?}"
        );
    }

    let sampling = whole((4, 1), (false, false));
    let heavy = (1u64 << 60) as f64;
    let corners = [
        corner((4.5, 0.5), (0.0, 0.5), 1.0),
        corner((0.5, 0.5), (1.5, 0.5), heavy),
        corner((0.5, 4.5), (1.5, 0.5), heavy),
    ];
    let made = held(&corners, CLIP, &sampling, true).unwrap();
    assert!(matches!(made.0.map, Map::Corners(_)));
    for y in 0..4 {
        assert_eq!(shown(&made, &sampling, (0, y)), Some((1, 0)), "row {y}");
        let tint = made.0.tints(made.1.as_ref().unwrap(), &made.2, (0, y))(0);
        assert!(tint.iter().all(|channel| (channel - 1.0).abs() < 1.0e-6));
    }
    // An ordinary triangle is not one of these.
    let corners = [
        corner((4.5, 0.5), (0.0, 0.5), 1.0),
        corner((0.5, 0.5), (1.5, 0.5), 2.0),
        corner((0.5, 4.5), (1.5, 0.5), 3.0),
    ];
    let made = held(&corners, CLIP, &sampling, false).unwrap();
    assert!(matches!(made.0.map, Map::Planes { .. }));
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
        // The same triangle with every row put to the exact test, in the
        // 128 bits that need no estimate.
        let mut slow = Triangle { far: true, ..fast };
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
        let (found, expected) = (spans(&fast), spans(&slow));
        rows_compared += expected.len() as u64;
        assert!(found == expected, "case {case}: {at:?}");
    }
    assert!(rows_compared > 50_000, "{rows_compared}");
    assert!(
        decided > 100 && exact > 10,
        "{decided} decided, {exact} exact"
    );
}
