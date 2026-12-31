//! A CPU renderer: draws the engine's retained scene into a pixel buffer.
//!
//! The desktop and libretro hosts draw with it when the person running the
//! game asks, and when OpenGL is not there to use (ADR 0095). It was written
//! for a host with no GPU at all, an Allwinner H133 stick with two Cortex-A7
//! cores (`engine-sunxi`, ADR 0092), and much of what follows is shaped by
//! that processor.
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
//! frame as drawing quad by quad (ADR 0009). Bands are also the unit two cores
//! share: with [`SoftRenderer::set_threads`] a second thread takes bands from
//! the same queue (`job.rs`, `helper.rs`), and the frame is the same bytes.
//!
//! A band that would get the pixels its buffer already holds is not drawn at
//! all (`fingerprint.rs`), when the host says which buffer it is handing over
//! ([`FrameBuffer::kept_as`]): a still scene costs little more than building
//! the list.
//!
//! A quad's way to the frame: `draw.rs` prepares it once (`quad.rs` solves
//! which pixels it covers and which texel each samples) and `bands.rs` notes
//! the bands it touches. Then for each band, a scanline at a time, `source.rs`
//! reads the texels, `shade.rs` applies tints and colour transforms, and
//! `span.rs` blends the row. Untinted draws skip the middle stage, and unscaled
//! ones read the texture row where it is.
//!
//! A mesh is drawn a triangle at a time, each in its place in the same order
//! and the same bands (`meshes.rs`; `mesh.rs` solves a triangle's pixels and
//! texels). Two triangles that make an upright rectangle are drawn as one.
//! Their colours and blends are the quad's, by the same loops.
//!
//! Pixels are four bytes, R, G, B, A, premultiplied in the frame. Textures are
//! read from the core's own snapshots, never copied.
//!
//! A host that shows a copy of the picture (a window, a frontend handed a
//! frame) keeps it in an [`Image`], which draws through
//! [`SoftRenderer::render_image`] and knows what its pixels still hold, and
//! copies it out with a [`Presenter`]: scaling, the bars around the picture
//! and the present colour. A host whose display reads the buffer the renderer
//! drew into calls `render` and does those itself.
//!
//! Not done yet: `TextureFilter::Linear` (drawn as nearest). The present
//! colour is applied by `Presenter` and by nothing else.

mod bands;
mod draw;
mod fingerprint;
mod helper;
mod image;
mod job;
mod mesh;
mod meshes;
mod present;
mod quad;
mod shade;
mod source;
mod span;

use anyhow::{ensure, Result};
use engine_core::host::{self, RenderPrimitiveScratch, RendererOutputContext};
use engine_core::{
    uvec2, ClearMode, Color, Projection, ProjectionFit, RenderPrimitive, RenderStats, Renderer,
    RendererBackendCaps, UVec2,
};

use bands::{Bands, Item, PART};
pub use draw::Census;
use draw::{Palettes, Prepared, TargetMap};
use helper::Helper;
pub use image::Image;
use job::{Job, Scratch};
pub use present::{rgba8, Presenter};
use quad::Area;
#[doc(hidden)]
pub use span::bench as kernel_bench;

/// The largest texture side the fixed-point texel stepping addresses with
/// room to spare, and the largest frame.
pub(crate) const MAX_SIDE: u32 = 4096;

/// The order of a pixel's four bytes in a frame.
///
/// The renderer blends in red, green, blue, alpha, and a frame in that order
/// is written as it was blended. `Bgra` is for an output that takes 32-bit
/// words holding red above green above blue, which on the little-endian
/// processors the engine is built for is blue first in memory: libretro's
/// XRGB8888, and most window systems' pixels. The exchange happens where a
/// finished band is copied to the frame, which is one pass over the bytes
/// either way, so such a host is handed its frame with no pass after it.
///
/// The fourth byte is alpha in both orders. An output that needs it zero
/// clears it where it copies the frame.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum PixelOrder {
    #[default]
    Rgba,
    Bgra,
}

impl PixelOrder {
    /// `pixel`, given as red, green, blue, alpha, in this order.
    pub(crate) fn of(self, pixel: [u8; 4]) -> [u8; 4] {
        match self {
            Self::Rgba => pixel,
            Self::Bgra => [pixel[2], pixel[1], pixel[0], pixel[3]],
        }
    }
}

/// The pixels a frame is drawn into: `height` rows of `width` pixels, each
/// row `stride` bytes after the one before.
pub struct FrameBuffer<'a> {
    pixels: &'a mut [u8],
    width: u32,
    height: u32,
    stride: usize,
    kept_as: Option<u64>,
    order: PixelOrder,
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
        // Checked: a huge stride must be refused, not wrap to a small size.
        let needed = stride
            .checked_mul(height as usize - 1)
            .and_then(|rows| rows.checked_add(row));
        ensure!(
            needed.is_some_and(|needed| pixels.len() >= needed),
            "a {width}x{height} frame with a stride of {stride} needs more than the {} bytes given",
            pixels.len()
        );
        Ok(Self {
            pixels,
            width,
            height,
            stride,
            kept_as: None,
            order: PixelOrder::Rgba,
        })
    }

    /// Say that the buffer's pixels are in `order`: what a frame drawn over
    /// (`LastFrame::InFrame`) is read as, and what is written.
    pub fn in_order(mut self, order: PixelOrder) -> Self {
        self.order = order;
        self
    }

    /// Say that these pixels are exactly what this renderer last drew into
    /// the buffer it knows as `key`, untouched since. The renderer then
    /// leaves alone every band that would come out the same, which in most
    /// frames is most of them.
    ///
    /// A host with two buffers that alternate gives each its own key: each
    /// then holds the frame before last, and the renderer remembers them
    /// apart. Use a new key for a buffer that was reallocated, resized or
    /// written by anything else. Without this call every band is drawn.
    ///
    /// Keys are per renderer, and an [`Image`] takes its own from 2^32
    /// upwards: a host that names buffers here and also draws an `Image`
    /// with the same renderer keeps its keys below that.
    pub fn kept_as(mut self, key: u64) -> Self {
        self.kept_as = Some(key);
        self
    }

    pub fn size(&self) -> UVec2 {
        uvec2(self.width, self.height)
    }

    fn row_bytes(&self) -> usize {
        self.width as usize * 4
    }

    /// The frame's bytes, from its first pixel to its last.
    fn pixels(&mut self) -> &mut [u8] {
        let end = self.stride * (self.height as usize - 1) + self.row_bytes();
        &mut self.pixels[..end]
    }
}

impl FrameReport {
    /// Whether the call left every pixel of the frame as it was: the frame
    /// was not drawn, or every band of it was found to be what the buffer
    /// already held. A host that hands frames on can say "the same again".
    pub fn unchanged(&self) -> bool {
        !self.drew || self.kept_bands == self.bands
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
    /// The same pixels by the loops that drew them.
    pub census: Census,
    /// Quads that needed the colour stage (tint, colour transform, blend
    /// weights): the slow path.
    pub shaded_quads: u32,
    /// Quads that had pixels to draw in a band that was drawn, of those the
    /// core handed over, and meshes with a triangle that had.
    /// `RenderStats::draw_calls` and `batches` are their sum: one for each
    /// primitive that reached the pixel loops.
    pub drawn_quads: u32,
    pub drawn_meshes: u32,
    /// The triangles and rectangles of meshes that had rows in a band that
    /// was drawn.
    pub mesh_triangles: u32,
    /// The mesh triangles set up this frame that are worked out from their
    /// corners at every pixel, the slowest way there is: slivers with a
    /// corner far off the frame, and weights very far apart. A mesh that is
    /// slow for no visible reason has some.
    pub mesh_triangles_from_corners: u32,
    /// Bands left alone because the buffer already held their pixels, out of
    /// `bands`.
    pub kept_bands: u32,
    pub bands: u32,
    /// Where the time went, when the renderer was asked to measure
    /// ([`SoftRenderer::measure_phases`]); zero otherwise. With two threads,
    /// `erase`, `draw` and `write` are the two threads' times added up.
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

/// The pixels of a band unless the host fixes its height: about 10 KiB, in
/// one to four rows. The texture rows being read share the 32 KiB L1 cache
/// with the band, and for a full-width sprite they are as large as the band.
/// Measured on the Cortex-A7: at 640 pixels wide, 4 rows (10 KiB) were about
/// 10% faster than 8, and 16 or 32 slower still; at 1280 wide, 2 rows
/// (10 KiB) were 12% faster than 4.
const BAND_BYTES: u32 = 12 * 1024;
const MOST_BAND_ROWS: u32 = 4;

/// Draws frames. Keep one for the life of the game: it owns the storage a
/// frame reuses, so a steady frame allocates nothing.
pub struct SoftRenderer {
    primitives: RenderPrimitiveScratch,
    released: Vec<u64>,
    /// The frame's quads, set up, in draw order.
    prepared: Vec<Prepared>,
    /// The palettes made for those quads.
    palettes: Palettes,
    /// The frame's meshes, set up.
    meshes: meshes::Meshes,
    /// Every quad and every part of a mesh, in draw order.
    order: Vec<Item>,
    bands: Bands,
    /// `None` to choose by the frame's width.
    band_rows: Option<u32>,
    /// The calling thread's band and scanline buffers.
    scratch: Scratch,
    /// A second thread to draw bands with, when asked for.
    helper: Option<Helper>,
    /// What was last drawn into each buffer the host named, newest last.
    remembered: Vec<Remembered>,
    /// A number no other renderer in the process has, by which an `Image`
    /// knows whether it was this one that drew it last.
    identity: u64,
    /// This frame's band signatures, and which bands to leave alone.
    signatures: Vec<u64>,
    keep: Vec<bool>,
    measure: bool,
}

/// The band signatures of the frame last drawn into one of the host's
/// buffers.
struct Remembered {
    key: u64,
    signatures: Vec<u64>,
}

/// What is left of the frame drawn before this one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LastFrame {
    /// Nothing: it was never drawn, or its size was different. Every frame
    /// is drawn, starting from the clear colour.
    Gone,
    /// The host still has it, but `frame` does not hold its pixels: a host
    /// that takes turns between buffers, whose screen shows the last frame
    /// while the next is drawn elsewhere. A repeated frame is not drawn (the
    /// host leaves its screen alone); a drawn one starts from the clear
    /// colour, under `ClearMode::Never` too.
    Shown,
    /// `frame` holds its pixels. A repeated frame is not drawn, and a
    /// `ClearMode::Never` frame is drawn over them.
    InFrame,
}

/// Buffers remembered at once: a host flips between two or three.
const REMEMBERED_BUFFERS: usize = 4;

impl Default for SoftRenderer {
    fn default() -> Self {
        Self::new()
    }
}

impl SoftRenderer {
    /// A renderer whose bands are as high as suits the frame's width.
    pub fn new() -> Self {
        let mut renderer = Self::with_band_rows(MOST_BAND_ROWS);
        renderer.band_rows = None;
        renderer
    }

    /// A renderer whose bands are `band_rows` rows high (at least one). The
    /// frame drawn is the same for every height; what changes is how much
    /// memory a band covers, so this exists to measure a new machine.
    pub fn with_band_rows(band_rows: u32) -> Self {
        Self {
            primitives: RenderPrimitiveScratch::default(),
            released: Vec::new(),
            prepared: Vec::new(),
            palettes: Palettes::default(),
            meshes: meshes::Meshes::default(),
            order: Vec::new(),
            bands: Bands::default(),
            band_rows: Some(band_rows.max(1)),
            scratch: Scratch::default(),
            helper: None,
            remembered: Vec::new(),
            identity: image::fresh_key(),
            signatures: Vec::new(),
            keep: Vec::new(),
            measure: false,
        }
    }

    pub(crate) fn identity(&self) -> u64 {
        self.identity
    }

    /// Draw with `threads` threads: 1, the default, or 2, which starts a
    /// helper thread that sleeps between frames. More than 2 counts as 2. The
    /// frame drawn is the same bytes either way. Returns the number in use,
    /// which is 1 if the system would not start a thread.
    pub fn set_threads(&mut self, threads: u32) -> u32 {
        if threads < 2 {
            self.helper = None;
        } else if self.helper.is_none() {
            self.helper = Helper::start();
        }
        1 + self.helper.is_some() as u32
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
            uploads_textures: false,
            grey_textures: false,
        }
    }

    /// Draw the renderer's current scene into `frame`.
    ///
    /// `last` says what is left of the frame before, which decides two
    /// things: whether a frame the game asked to repeat needs drawing at all,
    /// and whether a `ClearMode::Never` frame can draw over what is there
    /// (ADRs 0060, 0075).
    ///
    /// `frame` is the output: the game's projection decides where on it the
    /// viewport lands, and the rest takes the clear colour.
    pub fn render(
        &mut self,
        renderer: &mut Renderer,
        frame: &mut FrameBuffer<'_>,
        last: LastFrame,
    ) -> Result<FrameReport> {
        let fit = renderer.viewport().fit_to_physical_output(frame.size());
        self.render_fitted(renderer, frame, last, fit)
    }

    /// `render` into a frame that is a picture of the whole viewport, for
    /// the host to place on its output: the viewport covers the frame from
    /// edge to edge whatever its shape, and the projection is the host's to
    /// apply (`ViewportConfig::offscreen_fit` is the GL hosts' equal).
    pub fn render_image(
        &mut self,
        renderer: &mut Renderer,
        frame: &mut FrameBuffer<'_>,
        last: LastFrame,
    ) -> Result<FrameReport> {
        let fit = renderer
            .viewport()
            .with_projection(Projection::Stretch)
            .fit_to_physical_output(frame.size());
        self.render_fitted(renderer, frame, last, fit)
    }

    fn render_fitted(
        &mut self,
        renderer: &mut Renderer,
        frame: &mut FrameBuffer<'_>,
        last: LastFrame,
        fit: ProjectionFit,
    ) -> Result<FrameReport> {
        let repeat = host::take_repeat_request(renderer);
        // Nothing is cached per texture, so there is nothing to free.
        host::take_released_textures(renderer, &mut self.released);
        self.released.clear();

        let mut report = FrameReport {
            drew: !(repeat && last != LastFrame::Gone),
            ..FrameReport::default()
        };
        let mut watch = Stopwatch::start(self.measure);
        let context = RendererOutputContext::from_projection_fit(fit);
        host::extract_render_primitives_into(renderer, context, &mut self.primitives);
        watch.lap(&mut report.phases.extract);
        if report.drew {
            let erase = renderer.clear_mode() == ClearMode::Always || last != LastFrame::InFrame;
            let erase = erase.then(|| clear_pixel(renderer.clear_color()));
            self.draw_bands(frame, fit, erase, &mut report);
        }
        // `RenderStats` for a renderer with no batches and no draw calls: the
        // primitive counts are what the core handed over to be drawn, as on
        // the GL hosts, and a draw call or batch is a quad or a mesh that
        // reached the pixel loops. One that covers no pixel centre, is
        // clipped away or names texels its texture lacks is counted as a
        // primitive only, and a frame that was not drawn (a repeat) has
        // primitives and no calls.
        let counts = &mut report.stats.primitive_counts;
        counts.total = counts.quads + counts.meshes;
        report.stats.draw_calls = report.drawn_quads + report.drawn_meshes;
        report.stats.batches = report.stats.draw_calls;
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
        self.palettes.clear();
        self.meshes.clear();
        self.order.clear();
        // Fingerprints are for the band signatures below, and only a named
        // frame that starts from the clear colour has those.
        let remembered = frame.kept_as.is_some() && erase.is_some();
        for (index, primitive) in primitives.iter().enumerate() {
            match primitive {
                RenderPrimitive::Quad(quad) => {
                    report.stats.primitive_counts.quads += 1;
                    if let Some(prepared) =
                        Prepared::new(index as u32, quad, &map, &mut self.palettes, remembered)
                    {
                        report.shaded_quads += prepared.is_shaded() as u32;
                        self.order.push(Item {
                            what: self.prepared.len() as u32,
                            rows: prepared.rows(),
                            fingerprint: prepared.fingerprint,
                        });
                        self.prepared.push(prepared);
                    }
                }
                RenderPrimitive::Mesh(mesh) => {
                    report.stats.primitive_counts.meshes += 1;
                    self.meshes.add(
                        index as u32,
                        mesh,
                        &map,
                        &mut self.palettes,
                        remembered,
                        &mut self.order,
                    );
                }
            }
        }

        let fitting = (BAND_BYTES / (frame.width * 4)).clamp(1, MOST_BAND_ROWS);
        let band_rows = self.band_rows.unwrap_or(fitting).min(frame.height);
        let band_count = frame.height.div_ceil(band_rows);
        self.bands.sort(&self.order, band_rows, band_count as usize);
        // Which bands does the buffer already hold? Only a frame that starts
        // from the clear colour can tell: one drawn over the last frame's
        // pixels depends on them.
        self.keep.clear();
        let mut drawing = None;
        if let (Some(key), Some(pixel)) = (frame.kept_as, erase) {
            let mut seed = fingerprint::Fold::new(u32::from_le_bytes(pixel) as u64);
            // Everything but the quads that decides a band's bytes: where
            // its rows lie in the buffer, and where the viewport lands in
            // the frame. Two fits can share a scale and an origin and differ
            // in the content rectangle, which is what clips every quad.
            for value in [frame.width, frame.height, band_rows] {
                seed.word(value as u64);
            }
            seed.word(frame.stride as u64);
            // A buffer kept under one key and now read in the other order
            // holds none of this frame's bands.
            seed.word(frame.order as u64);
            for value in [map.scale.0, map.scale.1, map.origin.0, map.origin.1] {
                seed.word(value.to_bits());
            }
            let content = map.content;
            for value in [content.x0, content.y0, content.x1, content.y1] {
                seed.word(value as u64);
            }
            self.bands
                .signatures(&self.order, band_rows, seed.value(), &mut self.signatures);
            let known = self.remembered.iter().position(|kept| kept.key == key);
            let mut kept = match known {
                Some(index) => self.remembered.remove(index),
                None => Remembered {
                    key,
                    signatures: Vec::new(),
                },
            };
            if kept.signatures.len() == self.signatures.len() {
                let pairs = self.signatures.iter().zip(&kept.signatures);
                self.keep.extend(pairs.map(|(new, old)| new == old));
            }
            // The buffer will hold this frame once it is drawn, and is
            // remembered then: a draw that unwinds leaves it forgotten.
            std::mem::swap(&mut kept.signatures, &mut self.signatures);
            drawing = Some(kept);
        } else if let Some(key) = frame.kept_as {
            // Drawn over its own pixels: what it holds is no longer known.
            self.remembered.retain(|kept| kept.key != key);
        }
        report.bands = band_count;
        report.kept_bands = self.keep.iter().filter(|&&keep| keep).count() as u32;
        // What is drawn: an item whose every band is kept is not.
        let keep = &self.keep;
        let all = report.kept_bands == 0;
        let drawn = |item: &&Item| {
            // Divisions, which a frame with nothing kept does not need.
            all || {
                let (first, end) = item.rows;
                let last = (end - 1).max(0) as u32 / band_rows;
                (first.max(0) as u32 / band_rows..=last)
                    .any(|band| keep.get(band as usize) != Some(&true))
            }
        };
        let (mut quads, mut triangles) = (0, 0);
        for item in self.order.iter().filter(drawn) {
            match item.what & PART {
                0 => quads += 1,
                _ => triangles += 1,
            }
        }
        report.drawn_quads = quads;
        report.mesh_triangles = triangles;
        watch.lap(&mut report.phases.setup);

        let (row_bytes, stride, order) = (frame.row_bytes(), frame.stride, frame.order);
        let job = Job::new(
            (&self.prepared, &self.palettes, &self.meshes),
            primitives,
            &self.bands,
            frame.pixels(),
            erase,
            band_rows,
            row_bytes,
            stride,
            order,
            self.measure,
            &self.keep,
        );
        match &mut self.helper {
            Some(helper) => helper.share(&|scratch| job.run(scratch), &mut self.scratch),
            None => job.run(&mut self.scratch),
        }
        let (drawn, phases) = job.finish();
        // A mesh is drawn when a run of its pixels was: a triangle can have
        // rows in a band and no pixel centre in them.
        report.drawn_meshes = self.meshes.drawn();
        report.mesh_triangles_from_corners = self.meshes.worked_from_corners();
        if let Some(kept) = drawing {
            if self.remembered.len() == REMEMBERED_BUFFERS {
                self.remembered.remove(0);
            }
            self.remembered.push(kept);
        }
        report.spans = drawn.spans;
        report.pixels = drawn.pixels;
        report.census = drawn.census;
        report.phases.erase = phases.erase;
        report.phases.draw = phases.draw;
        report.phases.write = phases.write;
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
        fit,
        frame: size,
    }
}

/// The clear colour as a frame pixel, as GL's clear writes it: the colour's
/// own components, not premultiplied. Bars around the viewport take it too.
fn clear_pixel(color: Color) -> [u8; 4] {
    let byte = |value: f32| (value.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
    [byte(color.r), byte(color.g), byte(color.b), byte(color.a)]
}

#[cfg(test)]
mod mesh_tests;
#[cfg(test)]
mod order_tests;
#[cfg(test)]
mod tests;
