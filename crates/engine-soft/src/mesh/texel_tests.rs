//! The texel each pixel of a triangle shows, against the arithmetic the
//! shader does and against the cases two reviewers found: coordinates on a
//! texel's edge, clips, corners that share a coordinate, slivers, weights
//! very far apart.

use super::corner::FARTHEST;
use super::tests::{corner, held, random, shown, triangle, whole, CLIP};
use super::*;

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

/// And a coordinate all corners share that is not 1: the weight's plane
/// over itself is 1, and a plane of three times the weights over it is not
/// always 3.
#[test]
fn a_shared_coordinate_is_never_divided() {
    let sampling = whole((4, 4), (false, false));
    let places = [(0.0, 0.0), (2.0, 0.0), (0.0, 5.0)];
    let heavy = (1u64 << 40) as f64;
    for weights in [[1.0, 2.0, 3.0], [3.0, 1.0, 7.0], [1.0, heavy, heavy]] {
        for texel in [1.0, 2.0, 3.0] {
            // Across, and down with the other coordinate changing.
            for across in [true, false] {
                let corners = [0, 1, 2].map(|index| {
                    let other = index as f64 + 0.25;
                    let at = match across {
                        true => (texel, other),
                        false => (other, texel),
                    };
                    corner(places[index], at, weights[index])
                });
                let made = held(&corners, CLIP, &sampling, false).unwrap();
                for pixel in [(0, 0), (1, 0), (0, 1), (0, 2), (0, 3)] {
                    let found = shown(&made, &sampling, pixel).expect("covered");
                    let found = match across {
                        true => found.0,
                        false => found.1,
                    };
                    assert_eq!(found, texel as usize, "{weights:?} at {pixel:?}");
                }
            }
        }
    }
}

/// Far along a repeating texture, a mesh shows what it shows a whole number
/// of repeats nearer: the corners are brought near zero before anything is
/// added to them, where the digits that place a pixel in a texel survive.
#[test]
fn a_repeat_far_along_is_the_repeat_nearby() {
    let sampling = whole((2, 1), (true, false));
    let far = (1u64 << 47) as f64;
    let made = |offset: f64| {
        let corners = [
            corner((-0.5, 0.5), (offset, 0.5), 1.0),
            corner((256.5, 0.5), (offset + (1u32 << 24) as f64, 0.5), 1.0),
            corner((-0.5, 2.5), (offset, 0.5), 1.0),
        ];
        held(&corners, CLIP, &sampling, false).unwrap()
    };
    let (near, far) = (made(0.0), made(far));
    // 2^24 / 257 texels along, less four thousandths of one: column 0.
    assert_eq!(shown(&near, &sampling, (0, 0)), Some((0, 0)));
    for x in 0..CLIP.x1 {
        let expected = shown(&near, &sampling, (x, 0));
        assert!(expected.is_some());
        assert_eq!(shown(&far, &sampling, (x, 0)), expected, "pixel {x}");
    }
}

/// One corner absurdly far along a repeating texture does not take the
/// others' places in a texel with it: they are not brought near zero
/// together when that would round one of them, and the edge between the two
/// that agree shows what they show.
#[test]
fn a_corner_far_from_the_others_keeps_their_texels() {
    let sampling = whole((2, 1), (true, false));
    let corners = [
        corner((4.5, 0.5), (-((1u64 << 54) as f64), 0.5), 1.0),
        corner((0.5, 0.5), (1.5, 0.5), 1.0),
        corner((0.5, 4.5), (1.5, 0.5), 1.0),
    ];
    let made = held(&corners, CLIP, &sampling, false).unwrap();
    assert!(matches!(made.0.map, Map::Corners(_)));
    for y in 0..4 {
        assert_eq!(shown(&made, &sampling, (0, y)), Some((1, 0)), "row {y}");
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
    // Weights that far apart with coordinates as small: the weight's plane
    // is what cannot be trusted, however little the coordinates are.
    let tiny = 1.0 / heavy;
    let corners = [
        corner((4.5, 0.5), (0.0, 0.0), 1.0),
        corner((0.5, 0.5), (tiny, 0.0), heavy),
        corner((0.5, 4.5), (tiny, 0.0), heavy),
    ];
    let made = held(&corners, CLIP, &sampling, true).unwrap();
    assert!(matches!(made.0.map, Map::Corners(_)));
    assert_eq!(shown(&made, &sampling, (0, 0)), Some((0, 0)));
    // The weight's plane is nothing at the middle of this one's left edge,
    // where the two heavy corners meet: a coordinate that is next to
    // nothing and a colour are both over it.
    let heavy = (1u64 << 54) as f64;
    let places = [(10.5, 0.5), (2.5, 0.5), (0.5, 8.5)];
    let weights = [1.0, heavy, heavy];
    let texels = [0.0, 0.0, 1.0e-9];
    let (red, blue) = ([1.0, 0.0, 0.0, 1.0], [0.0, 0.0, 1.0, 1.0]);
    let colours = [red, blue, blue];
    let corners = [0, 1, 2].map(|index| {
        Corner::new(
            places[index],
            (texels[index], 0.0),
            weights[index],
            colours[index],
        )
        .unwrap()
    });
    let made = held(&corners, CLIP, &sampling, true).unwrap();
    assert!(matches!(made.0.map, Map::Corners(_)));
    assert_eq!(shown(&made, &sampling, (1, 4)), Some((0, 0)));
    let tint = made.0.tints(made.1.as_ref().unwrap(), &made.2, (1, 4))(0);
    assert_eq!(tint, blue);
    // With nothing to place but colours, the same.
    let corners = [0, 1, 2].map(|index| {
        Corner::new(places[index], (0.0, 0.0), weights[index], colours[index]).unwrap()
    });
    let made = held(&corners, CLIP, &sampling, true).unwrap();
    assert!(matches!(made.0.map, Map::Corners(_)));
    assert_eq!(
        made.0.tints(made.1.as_ref().unwrap(), &made.2, (1, 4))(0),
        blue
    );
    // And the flat sliver, when all it has to place is its colours.
    let corners =
        [0, 1, 2].map(|index| Corner::new(sliver[index], (0.0, 0.0), 1.0, colours[index]).unwrap());
    let made = held(&corners, one_pixel, &sampling, true).unwrap();
    assert!(matches!(made.0.map, Map::Corners(_)));
    assert_eq!(
        made.0.tints(made.1.as_ref().unwrap(), &made.2, (0, 0))(0),
        blue
    );
    // An ordinary triangle is not one of these.
    let corners = [
        corner((4.5, 0.5), (0.0, 0.5), 1.0),
        corner((0.5, 0.5), (1.5, 0.5), 2.0),
        corner((0.5, 4.5), (1.5, 0.5), 3.0),
    ];
    let made = held(&corners, CLIP, &sampling, false).unwrap();
    assert!(matches!(made.0.map, Map::Planes { .. }));
}
