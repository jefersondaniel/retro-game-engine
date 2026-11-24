//! A CPU renderer: draws the engine's retained scene into a pixel buffer.
//!
//! EXPERIMENT (issue 107): written for a host with no GPU, an Allwinner H133
//! stick with two Cortex-A7 cores, where the host shows the buffer through the
//! display hardware. It is not wired into any released host.
//!
//! Entry points: [`SoftRenderer::render`] draws one frame into a
//! [`FrameBuffer`]. It asks the core for the frame's primitives in draw order,
//! with layer transforms and layer colours already applied
//! (`engine_core::host::extract_render_primitives_into`).
//!
//! The frame is drawn in bands of a few rows. Each band is drawn in a small
//! buffer the renderer owns, then written to the frame once, finished. This is
//! about memory, not arithmetic: blending reads the pixel under each pixel it
//! writes, and on the Cortex-A7 a blend whose frame is in DRAM measured 30
//! cycles a pixel against 9 with the frame in L1 cache. A band of 4 rows of 640
//! pixels is 10 KiB and stays in the 32 KiB L1, however many quads draw over
//! it; the frame itself is only ever written, in order. Bands share no pixels
//! and each draws its quads in the core's order, so the result is the same
//! frame as drawing quad by quad (ADR 0009), and bands are the unit two cores
//! can share.
//!
//! A quad's way to the frame: `draw.rs` prepares it once (`quad.rs` solves
//! which pixels it covers and which texel each samples) and `bands.rs` notes
//! the bands it touches. Then for each band, a scanline at a time, `source.rs`
//! reads the texels, `shade.rs` applies tints and colour transforms, and
//! `span.rs` blends the row. Untinted draws skip the middle stage, and unscaled
//! ones read the texture row where it is.
//!
//! Pixels are four bytes, R, G, B, A, premultiplied in the frame. Textures are
//! read from the core's own snapshots, never copied.
//!
//! Not done yet: meshes, `TextureFilter::Linear` (drawn as nearest), the
//! present colour, and using both cores.

mod bands;
mod draw;
mod quad;
mod shade;
mod source;
mod span;

use anyhow::{ensure, Result};
use engine_core::host::{self, RenderPrimitiveScratch, RendererOutputContext};
use engine_core::{
    uvec2, ClearMode, Color, ProjectionFit, RenderPrimitive, RenderStats, Renderer,
    RendererBackendCaps, UVec2,
};

use bands::Bands;
use draw::{Drawn, Prepared, Rows, TargetMap};
use quad::Area;

/// The largest texture side the fixed-point texel stepping addresses with
/// room to spare, and the largest frame.
const MAX_SIDE: u32 = 4096;

/// The pixels a frame is drawn into: `height` rows of `width` pixels, each
/// row `stride` bytes after the one before.
pub struct FrameBuffer<'a> {
    pixels: &'a mut [u8],
    width: u32,
    height: u32,
    stride: usize,
}

impl<'a> FrameBuffer<'a> {
    pub fn new(pixels: &'a mut [u8], width: u32, height: u32, stride: usize) -> Result<Self> {
        ensure!(
            width > 0 && height > 0 && width <= MAX_SIDE && height <= MAX_SIDE,
            "a frame must be between 1 and {MAX_SIDE} pixels a side, not {width}x{height}"
        );
        let row = width as usize * 4;
        ensure!(
            stride >= row,
            "a stride of {stride} bytes cannot hold {width} pixels"
        );
        let needed = stride * (height as usize - 1) + row;
        ensure!(
            pixels.len() >= needed,
            "a {width}x{height} frame needs {needed} bytes, not {}",
            pixels.len()
        );
        Ok(Self {
            pixels,
            width,
            height,
            stride,
        })
    }

    pub fn size(&self) -> UVec2 {
        uvec2(self.width, self.height)
    }

    fn row_bytes(&self) -> usize {
        self.width as usize * 4
    }

    /// Frame row `y`, without the padding a stride adds.
    fn row(&mut self, y: u32) -> &mut [u8] {
        let start = y as usize * self.stride;
        let row_bytes = self.row_bytes();
        &mut self.pixels[start..start + row_bytes]
    }

    /// Write whole rows, packed in `rows`, starting at frame row `first`.
    fn write_rows(&mut self, first: u32, rows: &[u8]) {
        let row_bytes = self.row_bytes();
        if self.stride == row_bytes {
            let start = first as usize * self.stride;
            self.pixels[start..start + rows.len()].copy_from_slice(rows);
        } else {
            for (y, row) in (first..).zip(rows.chunks_exact(row_bytes)) {
                self.row(y).copy_from_slice(row);
            }
        }
    }

    /// Read whole rows into `rows`, starting at frame row `first`.
    fn read_rows(&mut self, first: u32, rows: &mut [u8]) {
        let row_bytes = self.row_bytes();
        for (y, row) in (first..).zip(rows.chunks_exact_mut(row_bytes)) {
            row.copy_from_slice(self.row(y));
        }
    }
}

/// What one `render` call did, beyond the engine's own statistics.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FrameReport {
    pub stats: RenderStats,
    /// False when the game asked to show the last frame again and the buffer
    /// still held it: nothing was written.
    pub drew: bool,
    /// Scanline runs blended, and the pixels in them.
    pub spans: u32,
    pub pixels: u64,
    /// Quads that needed the colour stage (tint, colour transform, blend
    /// weights): the slow path.
    pub shaded_quads: u32,
    /// Meshes, which are not drawn yet.
    pub skipped_meshes: u32,
    /// Where the time went, when the renderer was asked to measure
    /// ([`SoftRenderer::measure_phases`]); zero otherwise.
    pub phases: Phases,
}

/// Microseconds spent in each part of a frame.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Phases {
    /// The core building the frame's primitive list.
    pub extract: u32,
    /// Setting quads up and sorting them into bands.
    pub setup: u32,
    /// Starting bands from the clear colour or the last frame.
    pub erase: u32,
    /// Drawing quads into bands.
    pub draw: u32,
    /// Writing finished bands to the frame.
    pub write: u32,
}

/// A stopwatch that reads the clock only when measuring: each read is a
/// system call on some targets, and a frame makes a few per band.
struct Stopwatch(Option<std::time::Instant>);

impl Stopwatch {
    fn start(measure: bool) -> Self {
        Self(measure.then(std::time::Instant::now))
    }

    /// Add the time since the last lap, or since the start, to `phase`.
    fn lap(&mut self, phase: &mut u32) {
        if let Some(last) = &mut self.0 {
            let now = std::time::Instant::now();
            *phase += now.duration_since(*last).as_nanos() as u32;
            *last = now;
        }
    }
}

/// Rows in a band unless the host asks otherwise: 10 KiB at 640 pixels. The
/// texture rows being read share the 32 KiB L1 cache with the band, and for a
/// full-width sprite they are as large as the band: 4 rows measured about 10%
/// faster than 8 on the Cortex-A7, and 16 or 32 slower still.
const DEFAULT_BAND_ROWS: u32 = 4;

/// Draws frames. Keep one for the life of the game: it owns the storage a
/// frame reuses, so a steady frame allocates nothing.
pub struct SoftRenderer {
    primitives: RenderPrimitiveScratch,
    released: Vec<u64>,
    /// The frame's quads, set up, in draw order.
    prepared: Vec<Prepared>,
    bands: Bands,
    band_rows: u32,
    /// The band being drawn: `band_rows` frame rows.
    band: Vec<u8>,
    /// One scanline of texels on their way to the band.
    texels: Vec<u8>,
    measure: bool,
}

impl Default for SoftRenderer {
    fn default() -> Self {
        Self::new()
    }
}

impl SoftRenderer {
    pub fn new() -> Self {
        Self::with_band_rows(DEFAULT_BAND_ROWS)
    }

    /// A renderer whose bands are `band_rows` rows high (at least one). The
    /// frame drawn is the same for every height; what changes is how much
    /// memory a band covers, so this exists to measure a new machine.
    pub fn with_band_rows(band_rows: u32) -> Self {
        Self {
            primitives: RenderPrimitiveScratch::default(),
            released: Vec::new(),
            prepared: Vec::new(),
            bands: Bands::default(),
            band_rows: band_rows.max(1),
            band: Vec::new(),
            texels: Vec::new(),
            measure: false,
        }
    }

    /// Fill [`FrameReport::phases`] from now on. Off by default: measuring
    /// reads the clock several times a band.
    pub fn measure_phases(&mut self, measure: bool) {
        self.measure = measure;
    }

    /// The limits to give `RendererConfig::backend_caps`.
    pub fn backend_caps(&self) -> RendererBackendCaps {
        RendererBackendCaps {
            max_texture_size: UVec2::splat(MAX_SIDE),
            max_logical_viewport_size: UVec2::splat(MAX_SIDE),
        }
    }

    /// Draw the renderer's current scene into `frame`.
    ///
    /// `holds_last_frame` says whether `frame` still has the pixels of the
    /// frame before, which `ClearMode::Never` draws over and a repeated frame
    /// keeps (ADRs 0060, 0075). A host that alternates buffers passes `false`
    /// unless it copied the last frame across.
    pub fn render(
        &mut self,
        renderer: &mut Renderer,
        frame: &mut FrameBuffer<'_>,
        holds_last_frame: bool,
    ) -> Result<FrameReport> {
        let repeat = host::take_repeat_request(renderer);
        // Nothing is cached per texture, so there is nothing to free.
        host::take_released_textures(renderer, &mut self.released);
        self.released.clear();

        let mut report = FrameReport {
            drew: !(repeat && holds_last_frame),
            ..FrameReport::default()
        };
        let mut watch = Stopwatch::start(self.measure);
        let fit = renderer.viewport().fit_to_physical_output(frame.size());
        let context = RendererOutputContext::from_projection_fit(fit);
        host::extract_render_primitives_into(renderer, context, &mut self.primitives);
        watch.lap(&mut report.phases.extract);
        if report.drew {
            let erase = renderer.clear_mode() == ClearMode::Always || !holds_last_frame;
            let erase = erase.then(|| clear_pixel(renderer.clear_color()));
            self.draw_bands(frame, fit, erase, &mut report);
        }
        report.stats.primitive_counts.total = report.stats.primitive_counts.quads;
        report.stats.draw_calls = report.stats.primitive_counts.quads;
        report.stats.batches = report.stats.primitive_counts.quads;
        report.stats.culled_items = self.primitives.culled_items();
        // Drop the texture snapshots now: a page that is written while a
        // snapshot of it is alive gets copied whole (ADR 0045).
        self.primitives.clear();
        renderer.record_render(&report.stats);
        // Laps add up in nanoseconds; the report is in microseconds.
        let phases = &mut report.phases;
        for phase in [
            &mut phases.extract,
            &mut phases.setup,
            &mut phases.erase,
            &mut phases.draw,
            &mut phases.write,
        ] {
            *phase /= 1000;
        }
        Ok(report)
    }

    /// Draw the extracted primitives into `frame`, band by band. `erase` is
    /// the pixel a frame starts from; without it the frame's own pixels are
    /// drawn over.
    fn draw_bands(
        &mut self,
        frame: &mut FrameBuffer<'_>,
        fit: ProjectionFit,
        erase: Option<[u8; 4]>,
        report: &mut FrameReport,
    ) {
        let mut watch = Stopwatch::start(self.measure);
        let primitives = self.primitives.drawn();
        let map = target_map(fit, frame.size());
        self.prepared.clear();
        for (index, primitive) in primitives.iter().enumerate() {
            match primitive {
                RenderPrimitive::Quad(quad) => {
                    report.stats.primitive_counts.quads += 1;
                    if let Some(prepared) = Prepared::new(index as u32, quad, &map) {
                        report.shaded_quads += prepared.is_shaded() as u32;
                        self.prepared.push(prepared);
                    }
                }
                RenderPrimitive::Mesh(_) => report.skipped_meshes += 1,
            }
        }

        let band_rows = self.band_rows.min(frame.height);
        let band_count = frame.height.div_ceil(band_rows);
        self.bands
            .sort(&self.prepared, band_rows, band_count as usize);
        let row_bytes = frame.row_bytes();
        self.band.resize(band_rows as usize * row_bytes, 0);
        self.texels.resize(row_bytes, 0);

        watch.lap(&mut report.phases.setup);

        let mut drawn = Drawn::default();
        for band in 0..band_count {
            let first = band * band_rows;
            let end = (first + band_rows).min(frame.height);
            let quads = self.bands.of(band as usize);
            if quads.is_empty() {
                // Nothing to blend: the frame takes the clear colour directly.
                if let Some(pixel) = erase {
                    (first..end).for_each(|y| span::fill(frame.row(y), pixel));
                }
                watch.lap(&mut report.phases.erase);
                continue;
            }
            let pixels = &mut self.band[..(end - first) as usize * row_bytes];
            match erase {
                Some(pixel) => span::fill(pixels, pixel),
                None => frame.read_rows(first, pixels),
            }
            watch.lap(&mut report.phases.erase);
            let mut rows = Rows {
                pixels,
                first_row: first as i32,
                row_bytes,
            };
            for &index in quads {
                let prepared = &self.prepared[index as usize];
                if let RenderPrimitive::Quad(quad) = &primitives[prepared.primitive as usize] {
                    prepared.draw(quad, &mut rows, &mut self.texels, &mut drawn);
                }
            }
            watch.lap(&mut report.phases.draw);
            frame.write_rows(first, rows.pixels);
            watch.lap(&mut report.phases.write);
        }
        report.spans = drawn.spans;
        report.pixels = drawn.pixels;
    }
}

/// Logical positions and clips in frame pixels, for a viewport fitted to a
/// frame of `size`.
fn target_map(fit: ProjectionFit, size: UVec2) -> TargetMap {
    let origin = fit.content_origin_physical;
    let content = fit.content_size_physical;
    let whole = Area {
        x0: 0,
        y0: 0,
        x1: size.x as i32,
        y1: size.y as i32,
    };
    TargetMap {
        scale: (
            fit.logical_to_physical_scale.x as f64,
            fit.logical_to_physical_scale.y as f64,
        ),
        origin: (origin.x as f64, origin.y as f64),
        content: Area {
            x0: origin.x,
            y0: origin.y,
            x1: origin.x + content.x as i32,
            y1: origin.y + content.y as i32,
        }
        .intersect(whole),
    }
}

/// The clear colour as a frame pixel, as GL's clear writes it: the colour's
/// own components, not premultiplied. Bars around the viewport take it too.
fn clear_pixel(color: Color) -> [u8; 4] {
    let byte = |value: f32| (value.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
    [byte(color.r), byte(color.g), byte(color.b), byte(color.a)]
}

#[cfg(test)]
mod tests;
