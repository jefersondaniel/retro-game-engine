//! Every copy of every row loop against the single-pixel function that
//! defines it: the build's own copy and, where this processor has them, the
//! ones compiled for wider vectors, which no other test reaches unless the
//! machine running the tests happens to choose them.
//!
//! Rows of every length from nothing to three blocks and some pixels, so
//! whole blocks, the pixels after them and the join between are all
//! compared; started one byte off the buffer's alignment, since a draw's row
//! starts wherever its left edge is.

use super::levels::{self, Level};
use super::*;
use engine_core::{AlphaMode, BlendMode, Color, ColorTransform};

/// Lengths in pixels: none, up to three 16-pixel blocks, and a remainder.
const LONGEST: usize = 3 * 16 + 5;

/// Bytes that take every value, with the pixels a blend treats specially
/// laid over them every so often: transparent with colour left in it,
/// opaque, and colour above its alpha.
fn row(pixels: usize, seed: u32) -> Vec<u8> {
    let mut state = seed.wrapping_mul(0x9e37_79b9) | 1;
    let mut bytes: Vec<u8> = (0..pixels * 4)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            (state >> 11) as u8
        })
        .collect();
    for (index, pixel) in bytes.chunks_exact_mut(4).enumerate() {
        match index % 7 {
            1 => pixel[3] = 0,
            3 => pixel[3] = 255,
            5 => pixel.copy_from_slice(&[255, 200, 1, 40]),
            _ => {}
        }
    }
    bytes
}

/// Run `row_loop` on rows of every length at every level, and `pixel_loop`
/// a pixel at a time on copies of them; the frames must come out the same.
/// The rows sit one byte into their buffers.
fn same_as_a_pixel_at_a_time(
    what: &str,
    row_loop: impl Fn(Level, &mut [u8], &[u8]),
    pixel_loop: impl Fn(&mut [u8], &[u8]),
) {
    for level in Level::available() {
        for pixels in 0..=LONGEST {
            let (frame, texels) = (row(pixels, 1), row(pixels, 2));
            let mut expected = frame.clone();
            for (d, s) in expected.chunks_exact_mut(4).zip(texels.chunks_exact(4)) {
                pixel_loop(d, s);
            }
            let mut dst = [vec![0xee], frame].concat();
            let src = [vec![0xee], texels].concat();
            row_loop(level, &mut dst[1..], &src[1..]);
            assert_eq!(dst[0], 0xee, "{what} wrote before its row");
            assert_eq!(
                &dst[1..],
                &expected[..],
                "{what}, {} pixels, {}",
                pixels,
                level.name()
            );
        }
    }
}

#[test]
fn straight_blends_are_the_single_pixel_blend_at_every_level() {
    same_as_a_pixel_at_a_time("over_straight", levels::over_straight, over_straight_pixel);
    let tint = [200, 255, 31, 180, 9, 0, 250, 0];
    same_as_a_pixel_at_a_time(
        "over_straight_tinted",
        |level, dst, src| levels::over_straight_tinted(level, dst, src, &tint),
        |d, s| over_straight_pixel(d, &tinted(s, &tint)),
    );
}

#[test]
fn a_reversed_blend_reads_the_row_from_its_end_at_every_level() {
    for level in Level::available() {
        for pixels in 0..=LONGEST {
            let (frame, texels) = (row(pixels, 3), row(pixels, 4));
            let mut expected = frame.clone();
            let backwards = texels.chunks_exact(4).rev();
            for (d, s) in expected.chunks_exact_mut(4).zip(backwards) {
                over_straight_pixel(d, s);
            }
            let mut dst = frame;
            levels::over_straight_reversed(level, &mut dst, &texels);
            assert_eq!(dst, expected, "{pixels} pixels, {}", level.name());
        }
    }
}

#[test]
fn every_blend_of_premultiplied_rows_is_the_single_pixel_blend_at_every_level() {
    for combine in [
        Combine::Replace,
        Combine::Over,
        Combine::Add,
        Combine::Subtract,
        Combine::Multiply,
    ] {
        for clamp in [false, true] {
            same_as_a_pixel_at_a_time(
                &format!("{combine:?}, clamp {clamp}"),
                |level, dst, src| levels::combine(level, dst, src, combine, clamp),
                |d, s| combine_pixel(d, s, combine, clamp),
            );
        }
    }
}

#[test]
fn a_multiplied_row_is_the_single_pixel_product_at_every_level() {
    let by = [255, 128, 3, 200];
    same_as_a_pixel_at_a_time(
        "multiply_premultiplied",
        |level, dst, src| levels::multiply_premultiplied(level, dst, src, by),
        |d, s| d.copy_from_slice(&multiplied(pixel(s), by)),
    );
    same_as_a_pixel_at_a_time(
        "multiply_premultiplied_in_place",
        |level, dst, src| {
            dst.copy_from_slice(src);
            levels::multiply_premultiplied_in_place(level, dst, by);
        },
        |d, s| d.copy_from_slice(&multiplied(pixel(s), by)),
    );
}

/// Colour stages that between them use every word: plain multipliers, an
/// inversion (negative multipliers), added colour of both signs, blend
/// weights, and each amount of desaturation.
fn stages() -> Vec<Recolour> {
    let add = |r, g, b| ColorTransform::default().add(Color::rgb(r, g, b));
    [
        (Color::WHITE, ColorTransform::default(), BlendMode::Add),
        (
            Color::rgba(1.0, 0.5, 0.25, 0.8),
            ColorTransform::inverted().add(Color::rgb(0.1, -0.2, 0.9)),
            BlendMode::alpha_src_dst(0.75, 0.5).unwrap(),
        ),
        (
            Color::rgba(0.9, 1.0, 0.3, 1.0),
            ColorTransform::grayscale(0.6).add(Color::rgb(-0.5, 0.5, 0.0)),
            BlendMode::Alpha,
        ),
        (
            Color::WHITE,
            ColorTransform::grayscale(1.0).with_invert(),
            BlendMode::Multiply,
        ),
        (
            Color::rgba(0.0, 1.0, 0.0, 0.0),
            add(1.0, 1.0, 1.0),
            BlendMode::Alpha,
        ),
        (Color::WHITE, add(-1.0, -1.0, -1.0), BlendMode::Subtract),
    ]
    .into_iter()
    .map(|(color, transform, blend)| {
        Recolour::of(color, transform, AlphaMode::Straight, blend).expect("a stage that fits")
    })
    .collect()
}

#[test]
fn a_recoloured_row_is_the_single_pixel_stage_at_every_level() {
    for stage in stages() {
        same_as_a_pixel_at_a_time(
            "recolour",
            |level, dst, src| levels::recolour(level, dst, src, &stage),
            |d, s| d.copy_from_slice(&stage.pixel(pixel(s))),
        );
        // Onto itself: every block is read whole before it is written.
        same_as_a_pixel_at_a_time(
            "recolour_in_place",
            |level, dst, src| {
                dst.copy_from_slice(src);
                levels::recolour_in_place(level, dst, &stage);
            },
            |d, s| d.copy_from_slice(&stage.pixel(pixel(s))),
        );
    }
}

#[test]
fn every_texel_through_a_stage_is_the_same_in_a_block_as_alone() {
    // The colour stage has the most arithmetic to get wrong by one, so every
    // value of every channel goes through it in a block, alpha included.
    for stage in stages() {
        for level in Level::available() {
            for fixed in [0u8, 1, 127, 128, 254, 255] {
                let texels: Vec<u8> = (0..=255u8)
                    .flat_map(|value| [value, fixed, value.wrapping_mul(7), value ^ fixed])
                    .chain((0..=255u8).flat_map(|value| [fixed, value, fixed, value]))
                    .collect();
                let expected: Vec<u8> = texels
                    .chunks_exact(4)
                    .flat_map(|texel| stage.pixel(pixel(texel)))
                    .collect();
                let mut out = vec![0u8; texels.len()];
                levels::recolour(level, &mut out, &texels, &stage);
                assert_eq!(out, expected, "{stage:?}, {}", level.name());
            }
        }
    }
}

#[test]
fn the_levels_are_the_builds_own_and_what_the_processor_adds() {
    let levels = Level::available();
    assert_eq!(levels[0].name(), "baseline");
    assert_eq!(levels.last(), Some(&Level::best()));
    #[cfg(target_arch = "x86_64")]
    assert_eq!(
        levels.len() == 2,
        std::arch::is_x86_feature_detected!("avx2")
    );
}
