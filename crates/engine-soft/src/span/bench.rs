//! Times each row loop alone, at each instruction level this processor has,
//! beside the same work done a pixel at a time.
//!
//! This is the only check that a loop is vectorised (`wide.rs`): the tests
//! say every copy gives the right bytes, and a copy the compiler left scalar
//! gives them too. Run `cargo run --release -p engine-soft --example
//! kernel_bench` after changing a loop or the compiler, and compare.
//!
//! Public and hidden: an example cannot reach the loops, which are private.

use std::hint::black_box;
use std::time::Instant;

use engine_core::{AlphaMode, BlendMode, Color, ColorTransform};

use super::levels::{self, Level};
use super::*;

/// One loop at one level.
pub struct Line {
    pub kernel: &'static str,
    /// The level's name, or "pixel" for the single-pixel function in a loop.
    pub level: &'static str,
    pub nanoseconds_a_pixel: f64,
}

/// A loop as the benchmark calls it: frame, texels.
type Loop<'a> = &'a dyn Fn(&mut [u8], &[u8]);
/// A loop that is told which level to run at.
type LevelLoop<'a> = &'a dyn Fn(Level, &mut [u8], &[u8]);

fn time(pixels: usize, rows: usize, run: Loop<'_>) -> f64 {
    // Texels of every alpha, so no loop gets an easy row.
    let texels: Vec<u8> = (0..pixels * 4)
        .map(|index| (index * 37 + index / 4) as u8)
        .collect();
    let mut frame = vec![0x40u8; pixels * 4];
    let mut best = f64::INFINITY;
    for _ in 0..5 {
        let start = Instant::now();
        for _ in 0..rows {
            run(black_box(&mut frame), black_box(&texels));
        }
        best = best.min(start.elapsed().as_nanos() as f64 / (rows * pixels) as f64);
    }
    best
}

/// Time every loop on rows of `pixels` pixels, `rows` rows a measurement,
/// the best of five. A row of a few hundred pixels stays in the first-level
/// cache, as a band does; a row of a few pixels shows what a call costs.
pub fn run(pixels: usize, rows: usize) -> Vec<Line> {
    let tint = [200, 255, 31, 180, 9, 0, 250, 0];
    let by = [255, 128, 3, 200];
    let stage = |transform| {
        Recolour::of(
            Color::rgba(1.0, 0.5, 0.25, 0.8),
            transform,
            AlphaMode::Straight,
            BlendMode::Add,
        )
        .expect("a stage that fits")
    };
    let (plain, grey) = (
        stage(ColorTransform::default()),
        stage(ColorTransform::grayscale(0.8)),
    );
    let mut lines = Vec::new();
    let mut measure = |kernel: &'static str, pixel: Loop<'_>, row: LevelLoop<'_>| {
        lines.push(Line {
            kernel,
            level: "pixel",
            nanoseconds_a_pixel: time(pixels, rows, pixel),
        });
        for level in Level::available() {
            lines.push(Line {
                kernel,
                level: level.name(),
                nanoseconds_a_pixel: time(pixels, rows, &|d, s| row(level, d, s)),
            });
        }
    };
    let each = |d: &mut [u8], s: &[u8], one: &dyn Fn(&mut [u8], &[u8])| {
        for (d, s) in d.chunks_exact_mut(4).zip(s.chunks_exact(4)) {
            one(d, s);
        }
    };
    measure(
        "over_straight",
        &|d, s| each(d, s, &|d, s| over_straight_pixel(d, s)),
        &|level, d, s| levels::over_straight(level, d, s),
    );
    measure(
        "over_straight_tinted",
        &|d, s| each(d, s, &|d, s| over_straight_pixel(d, &tinted(s, &tint))),
        &|level, d, s| levels::over_straight_tinted(level, d, s, &tint),
    );
    for (kernel, combine) in [
        ("combine over", Combine::Over),
        ("combine add", Combine::Add),
        ("combine subtract", Combine::Subtract),
        ("combine multiply", Combine::Multiply),
    ] {
        measure(
            kernel,
            &|d, s| each(d, s, &|d, s| combine_pixel(d, s, combine, false)),
            &|level, d, s| levels::combine(level, d, s, combine, false),
        );
    }
    measure(
        "combine over, clamped",
        &|d, s| each(d, s, &|d, s| combine_pixel(d, s, Combine::Over, true)),
        &|level, d, s| levels::combine(level, d, s, Combine::Over, true),
    );
    measure(
        "multiply_premultiplied",
        &|d, s| each(d, s, &|d, s| d.copy_from_slice(&multiplied(pixel(s), by))),
        &|level, d, s| levels::multiply_premultiplied(level, d, s, by),
    );
    for (kernel, stage) in [("recolour", plain), ("recolour, desaturating", grey)] {
        measure(
            kernel,
            &|d, s| each(d, s, &|d, s| d.copy_from_slice(&stage.pixel(pixel(s)))),
            &|level, d, s| levels::recolour(level, d, s, &stage),
        );
    }
    // The functions a draw calls, which choose the level and the short-row
    // path themselves: what a row costs as drawn.
    let mut drawn = |kernel: &'static str, row: Loop<'_>| {
        lines.push(Line {
            kernel,
            level: "drawn",
            nanoseconds_a_pixel: time(pixels, rows, row),
        });
    };
    drawn("over_straight", &|d, s| over_straight(d, s));
    drawn("over_straight_tinted", &|d, s| {
        over_straight_tinted(d, s, &tint)
    });
    drawn("combine over", &|d, s| {
        combine_premultiplied(d, s, Combine::Over, false)
    });
    drawn("combine multiply", &|d, s| {
        combine_premultiplied(d, s, Combine::Multiply, false)
    });
    drawn("multiply_premultiplied", &|d, s| {
        multiply_premultiplied(d, s, by)
    });
    drawn("recolour", &|d, s| recolour(d, s, &plain));
    drawn("recolour, desaturating", &|d, s| recolour(d, s, &grey));
    // Each loop's lines together, in the order the loops were first timed.
    let mut order: Vec<&'static str> = Vec::new();
    for line in &lines {
        if !order.contains(&line.kernel) {
            order.push(line.kernel);
        }
    }
    lines.sort_by_key(|line| order.iter().position(|kernel| *kernel == line.kernel));
    lines
}
