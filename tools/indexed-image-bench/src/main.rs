//! Time of creating many indexed images in a row (ADR 0091), with no GPU or
//! window, so it runs from `adb shell` on any Android device, on a desktop,
//! and under Node as WASI. See the README for how to build and read it.
//!
//! Each case stands for a caller that decodes images of one size one after
//! another and creates each in the renderer: in an atlas or with a texture of
//! its own, with the renderer finding the largest index or the caller giving
//! it, and decoding into a new buffer per image or into one buffer it lends
//! again for each. The decoder here only copies rows of a pattern whose
//! largest index it knows, so `decode` is what writing the indices costs and
//! `create` is the renderer's call. Images are synthetic.

use std::hint::black_box;
use std::time::Instant;

use anyhow::Result;
use engine_core::host::RuntimeBuilder;
use engine_core::{IndexedImage, IndexedImageData, IndexedImageView, Renderer, RendererConfig};

/// Image sizes from a small sprite to a full-screen picture: about 8, 64,
/// 260 and 1,000 thousand pixels. All fit a default atlas page.
const SIZES: [Size; 4] = [
    Size {
        width: 128,
        height: 64,
    },
    Size {
        width: 256,
        height: 256,
    },
    Size {
        width: 512,
        height: 508,
    },
    Size {
        width: 1024,
        height: 1024,
    },
];

/// Pixels each case creates at every size, so every size takes a similar time
/// and memory: 16 MiB of indices, kept until the case ends.
const PIXELS_PER_CASE: usize = 16 << 20;

/// Rounds reported, after one more that warms up and is dropped.
const DEFAULT_ROUNDS: usize = 5;

/// The pattern's indices are `index * PATTERN_STEP % PATTERN_COLORS`, which
/// takes every value below `PATTERN_COLORS` in any run that long, since the
/// two are coprime; so every row of these sizes holds the largest.
const PATTERN_STEP: usize = 37;
const PATTERN_COLORS: usize = 61;
const LARGEST_INDEX: u8 = (PATTERN_COLORS - 1) as u8;

#[derive(Clone, Copy)]
struct Size {
    width: u32,
    height: u32,
}

impl Size {
    fn pixels(self) -> usize {
        self.width as usize * self.height as usize
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Place {
    Atlas,
    Own,
}

#[derive(Clone, Copy, PartialEq)]
enum Largest {
    /// The renderer reads every pixel for the largest index.
    Found,
    /// The caller gives it (`with_largest_index`).
    Given,
}

#[derive(Clone, Copy, PartialEq)]
enum Buffer {
    /// A new `Vec` per image, handed over as `IndexedImageData`.
    Fresh,
    /// One buffer, lent for each image as an `IndexedImageView`.
    Reused,
}

#[derive(Clone, Copy)]
struct Case {
    place: Place,
    largest: Largest,
    buffer: Buffer,
}

const CASES: [Case; 8] = {
    use Buffer::*;
    use Largest::*;
    use Place::*;
    [
        Case {
            place: Atlas,
            largest: Found,
            buffer: Fresh,
        },
        Case {
            place: Atlas,
            largest: Given,
            buffer: Fresh,
        },
        Case {
            place: Atlas,
            largest: Found,
            buffer: Reused,
        },
        Case {
            place: Atlas,
            largest: Given,
            buffer: Reused,
        },
        Case {
            place: Own,
            largest: Found,
            buffer: Fresh,
        },
        Case {
            place: Own,
            largest: Given,
            buffer: Fresh,
        },
        Case {
            place: Own,
            largest: Found,
            buffer: Reused,
        },
        Case {
            place: Own,
            largest: Given,
            buffer: Reused,
        },
    ]
};

/// Nanoseconds per pixel of one run of a case.
#[derive(Clone, Copy, Default)]
struct Timing {
    decode: f64,
    create: f64,
}

/// Rows a decoder writes: row `y` of an image is `width` indices of the
/// pattern from `y % PATTERN_COLORS` on.
struct Pattern {
    indices: Vec<u8>,
}

impl Pattern {
    fn new(widest: u32) -> Self {
        let indices = (0..widest as usize + PATTERN_COLORS)
            .map(|index| (index * PATTERN_STEP % PATTERN_COLORS) as u8)
            .collect();
        Self { indices }
    }

    fn row(&self, y: usize, width: u32) -> &[u8] {
        let start = y % PATTERN_COLORS;
        &self.indices[start..start + width as usize]
    }

    fn decode_into(&self, target: &mut [u8], width: u32) {
        for (y, row) in target.chunks_exact_mut(width as usize).enumerate() {
            row.copy_from_slice(self.row(y, width));
        }
    }

    fn decode_new(&self, size: Size) -> Vec<u8> {
        let mut indices = Vec::with_capacity(size.pixels());
        for y in 0..size.height as usize {
            indices.extend_from_slice(self.row(y, size.width));
        }
        indices
    }
}

fn create_from_data(
    renderer: &mut Renderer,
    place: Place,
    atlas: engine_core::Atlas,
    data: IndexedImageData,
) -> Result<IndexedImage> {
    match place {
        Place::Atlas => renderer.create_indexed_image_in(atlas, data),
        Place::Own => renderer.create_indexed_image(data),
    }
}

fn create_from_view(
    renderer: &mut Renderer,
    place: Place,
    atlas: engine_core::Atlas,
    view: IndexedImageView<'_>,
) -> Result<IndexedImage> {
    match place {
        Place::Atlas => renderer.create_indexed_image_in_from_view(atlas, view),
        Place::Own => renderer.create_indexed_image_from_view(view),
    }
}

/// Decode and create `PIXELS_PER_CASE` pixels of images of `size` in a new
/// renderer, keeping every image until the end, as a loaded set is kept.
fn run(case: Case, size: Size, pattern: &Pattern) -> Result<Timing> {
    let mut renderer = RuntimeBuilder::new()?.take_renderer(RendererConfig::default())?;
    let atlas = renderer.create_atlas()?;
    let images = PIXELS_PER_CASE / size.pixels();
    let mut held = Vec::with_capacity(images);
    // Written once before timing, as a buffer a decoder has been using.
    let mut reused = vec![0u8; size.pixels()];
    pattern.decode_into(&mut reused, size.width);
    let (mut decode, mut create) = (0.0, 0.0);
    for _ in 0..images {
        let clock = Instant::now();
        let image = match case.buffer {
            Buffer::Fresh => {
                let indices = pattern.decode_new(size);
                let decoded = Instant::now();
                decode += (decoded - clock).as_secs_f64();
                let mut data = IndexedImageData::new(size.width, size.height, indices)?;
                if case.largest == Largest::Given {
                    data = data.with_largest_index(LARGEST_INDEX);
                }
                let image = create_from_data(&mut renderer, case.place, atlas, data)?;
                create += decoded.elapsed().as_secs_f64();
                image
            }
            Buffer::Reused => {
                pattern.decode_into(&mut reused, size.width);
                let decoded = Instant::now();
                decode += (decoded - clock).as_secs_f64();
                let mut view = IndexedImageView::new(size.width, size.height, &reused)?;
                if case.largest == Largest::Given {
                    view = view.with_largest_index(LARGEST_INDEX);
                }
                let image = create_from_view(&mut renderer, case.place, atlas, view)?;
                create += decoded.elapsed().as_secs_f64();
                image
            }
        };
        held.push(image);
    }
    black_box(&held);
    let pixels = (images * size.pixels()) as f64;
    Ok(Timing {
        decode: decode / pixels * 1e9,
        create: create / pixels * 1e9,
    })
}

fn median(values: &mut [f64]) -> f64 {
    values.sort_by(f64::total_cmp);
    values[values.len() / 2]
}

fn label(case: Case) -> String {
    let place = match case.place {
        Place::Atlas => "atlas",
        Place::Own => "own",
    };
    let largest = match case.largest {
        Largest::Found => "found",
        Largest::Given => "given",
    };
    let buffer = match case.buffer {
        Buffer::Fresh => "fresh",
        Buffer::Reused => "reused",
    };
    format!("{place:<6}{largest:<7}{buffer:<7}")
}

fn main() -> Result<()> {
    let rounds = match std::env::args().nth(1) {
        Some(argument) => argument.parse()?,
        None => DEFAULT_ROUNDS,
    };
    anyhow::ensure!(rounds > 0, "at least one round");
    let widest = SIZES.iter().map(|size| size.width).max().unwrap_or(0);
    let pattern = Pattern::new(widest);
    // timings[size][case][round]; cases interleave within each round, so
    // drift in clocks or heat reaches every case alike.
    let mut timings = vec![vec![Vec::with_capacity(rounds); CASES.len()]; SIZES.len()];
    for round in 0..=rounds {
        for (size_index, &size) in SIZES.iter().enumerate() {
            for (case_index, &case) in CASES.iter().enumerate() {
                let timing = run(case, size, &pattern)?;
                if round > 0 {
                    timings[size_index][case_index].push(timing);
                }
            }
        }
    }
    println!(
        "{} MiB of indices per case, median of {rounds} rounds, nanoseconds per pixel",
        PIXELS_PER_CASE >> 20
    );
    println!("size       place largest buffer  decode  create   total");
    for (size_index, size) in SIZES.iter().enumerate() {
        for (case_index, &case) in CASES.iter().enumerate() {
            let runs = &timings[size_index][case_index];
            let mut decode: Vec<f64> = runs.iter().map(|timing| timing.decode).collect();
            let mut create: Vec<f64> = runs.iter().map(|timing| timing.create).collect();
            let mut total: Vec<f64> = runs
                .iter()
                .map(|timing| timing.decode + timing.create)
                .collect();
            println!(
                "{:<11}{} {:>6.2}  {:>6.2}  {:>6.2}",
                format!("{}x{}", size.width, size.height),
                label(case),
                median(&mut decode),
                median(&mut create),
                median(&mut total),
            );
        }
    }
    Ok(())
}
