//! One frame's drawing, in a form several threads can work on at once.
//!
//! A `Job` holds the frame's prepared quads, the bands they were sorted into,
//! and the frame itself. `Job::run` takes bands one at a time until none are
//! left, and any number of threads may call it together: each band goes to
//! exactly one caller, with the frame rows it covers, so no two threads ever
//! hold the same pixels. Which thread draws which band does not change the
//! result, since a band's pixels depend only on its own quads, in their order.
//!
//! Bands are handed out top to bottom, one at a time, instead of giving each
//! thread a fixed half of the frame: scenes are rarely balanced (a platform
//! game has most of its pixels near the bottom), and this way a thread that
//! gets cheap bands simply takes more of them.
//!
//! Each thread brings its own `Scratch`, the small buffers a band is drawn in,
//! so they stay in that core's cache.

use std::sync::Mutex;

use engine_core::RenderPrimitive;

use crate::bands::Bands;
use crate::bands::PART;
use crate::draw::{Drawn, Lines, Palettes, Prepared, Rows};
use crate::meshes::Meshes;
use crate::span;
use crate::{Phases, PixelOrder, Stopwatch};

/// The buffers one thread draws with.
#[derive(Default)]
pub(crate) struct Scratch {
    /// The band being drawn, rows packed.
    band: Vec<u8>,
    /// The scanlines quads are drawn through.
    lines: Lines,
}

/// What every thread drawing the frame needs to know.
pub(crate) struct Job<'a> {
    pub prepared: &'a [Prepared],
    /// The palettes those quads had made (`draw::Palettes`).
    pub palettes: &'a Palettes,
    /// The frame's meshes, set up (`meshes.rs`).
    pub meshes: &'a Meshes,
    pub primitives: &'a [RenderPrimitive],
    pub bands: &'a Bands,
    /// The pixel a band starts from; without it, the frame's own pixels.
    pub erase: Option<[u8; 4]>,
    pub band_rows: u32,
    /// Bytes of pixels in a frame row, and bytes from one row to the next.
    pub row_bytes: usize,
    pub stride: usize,
    /// The order of the frame's bytes. A band is always drawn in red, green,
    /// blue, alpha in the scratch; the order is applied on the way in and out.
    pub order: PixelOrder,
    pub measure: bool,
    /// Bands to leave alone, one flag a band: the frame already holds them.
    /// Empty when every band is drawn.
    pub skip: &'a [bool],
    next: Mutex<Remaining<'a>>,
    done: Mutex<(Drawn, Phases)>,
}

/// The bands no thread has taken yet.
struct Remaining<'a> {
    band: usize,
    /// The frame from that band's first row to the end.
    pixels: &'a mut [u8],
}

impl<'a> Job<'a> {
    /// A job over `frame`, whose rows are `stride` bytes apart.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(
        (prepared, palettes, meshes): (&'a [Prepared], &'a Palettes, &'a Meshes),
        primitives: &'a [RenderPrimitive],
        bands: &'a Bands,
        frame: &'a mut [u8],
        erase: Option<[u8; 4]>,
        band_rows: u32,
        row_bytes: usize,
        stride: usize,
        order: PixelOrder,
        measure: bool,
        skip: &'a [bool],
    ) -> Self {
        Self {
            prepared,
            palettes,
            meshes,
            primitives,
            bands,
            erase,
            band_rows,
            row_bytes,
            stride,
            order,
            measure,
            skip,
            next: Mutex::new(Remaining {
                band: 0,
                pixels: frame,
            }),
            done: Mutex::new((Drawn::default(), Phases::default())),
        }
    }

    /// The next band to draw and its part of the frame, or `None` when every
    /// band has been taken.
    fn take(&self) -> Option<(usize, &'a mut [u8])> {
        let mut next = self
            .next
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if next.pixels.is_empty() {
            return None;
        }
        let pixels = std::mem::take(&mut next.pixels);
        let split = (self.band_rows as usize)
            .saturating_mul(self.stride)
            .min(pixels.len());
        let (band, rest) = pixels.split_at_mut(split);
        next.pixels = rest;
        next.band += 1;
        Some((next.band - 1, band))
    }

    /// Draw bands until none are left. Safe to call from several threads at
    /// once; returns when this caller finds no band to take, which may be
    /// before another caller has finished its last one.
    pub(crate) fn run(&self, scratch: &mut Scratch) {
        let mut watch = Stopwatch::start(self.measure);
        let (mut drawn, mut phases) = (Drawn::default(), Phases::default());
        scratch.lines.hold(self.row_bytes);
        while let Some((band, frame)) = self.take() {
            if self.skip.get(band) == Some(&true) {
                continue;
            }
            // The last row of a frame may end at its pixels, without padding.
            let rows = frame.len().div_ceil(self.stride);
            let quads = self.bands.of(band);
            if quads.is_empty() {
                // Nothing to blend: the frame takes the clear colour directly.
                if let Some(pixel) = self.erase {
                    let pixel = self.order.of(pixel);
                    for row in frame.chunks_mut(self.stride) {
                        span::fill(&mut row[..self.row_bytes], pixel);
                    }
                }
                watch.lap(&mut phases.erase);
                continue;
            }
            scratch.band.resize(rows * self.row_bytes, 0);
            let pixels = &mut scratch.band[..];
            let first_row = (band * self.band_rows as usize) as i32;
            // A first quad that writes the whole band, whatever it held,
            // makes its starting pixels beside the point.
            let hidden = quads[0] & PART == 0
                && self.prepared[quads[0] as usize].hides(
                    (first_row, first_row + rows as i32),
                    (self.row_bytes / 4) as i32,
                );
            match self.erase {
                _ if hidden => {}
                Some(pixel) => span::fill(pixels, pixel),
                None => {
                    let packed = pixels.chunks_exact_mut(self.row_bytes);
                    for (row, kept) in packed.zip(frame.chunks(self.stride)) {
                        span::copy_in_order(row, &kept[..self.row_bytes], self.order);
                    }
                }
            }
            watch.lap(&mut phases.erase);

            let mut target = Rows {
                pixels,
                first_row,
                row_bytes: self.row_bytes,
            };
            for &what in quads {
                if what & PART != 0 {
                    let part = what & !PART;
                    let primitive = &self.primitives[self.meshes.primitive_of(part) as usize];
                    let lines = &mut scratch.lines;
                    self.meshes.draw(
                        part,
                        primitive,
                        &mut target,
                        self.palettes,
                        lines,
                        &mut drawn,
                    );
                    continue;
                }
                let prepared = &self.prepared[what as usize];
                if let RenderPrimitive::Quad(quad) = &self.primitives[prepared.primitive as usize] {
                    prepared.draw(
                        quad,
                        &mut target,
                        self.palettes,
                        &mut scratch.lines,
                        &mut drawn,
                    );
                }
            }
            watch.lap(&mut phases.draw);

            if self.stride == self.row_bytes {
                span::copy_in_order(frame, target.pixels, self.order);
            } else {
                let packed = target.pixels.chunks_exact(self.row_bytes);
                for (row, finished) in frame.chunks_mut(self.stride).zip(packed) {
                    span::copy_in_order(&mut row[..self.row_bytes], finished, self.order);
                }
            }
            watch.lap(&mut phases.write);
        }
        let mut done = self
            .done
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        done.0.spans += drawn.spans;
        done.0.pixels += drawn.pixels;
        done.0.census.add(&drawn.census);
        done.1.erase += phases.erase;
        done.1.draw += phases.draw;
        done.1.write += phases.write;
    }

    /// What the threads that have returned from `run` did: their counts, and
    /// the time each phase took summed over them, in nanoseconds.
    pub(crate) fn finish(self) -> (Drawn, Phases) {
        self.done
            .into_inner()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}
