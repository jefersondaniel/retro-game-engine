//! One quad, from the engine's description of it to pixels in some rows.
//!
//! `Prepared::new` does the work that happens once a quad a frame: checking
//! the texture, solving the mapping to texels, and choosing how the quad's
//! pixels are produced. `Prepared::draw` then draws the part of the quad that
//! falls in a band of rows, and is called once for every band the quad touches.
//! It only reads the quad and the texture, so two threads can draw different
//! bands of one quad at the same time.
//!
//! What belongs elsewhere: the bands themselves and the frame (`lib.rs`), the
//! pixel loops (`span.rs`).

use engine_core::{
    project_logical_clip_to_physical_scissor, AlphaMode, BlendMode, Color, ColorTransform,
    ProjectionFit, RenderClipRect, RenderQuad, RenderTexture, ScissorProjectionInput, UVec2, Vec2,
};

use crate::quad::{Area, Quad, Source, Span};
use crate::shade::{Recolour, Shade, Tint};
use crate::source::{Fixed, Texels, FIXED_ONE, FIXED_SHIFT};
use crate::span::{self, Combine, Palette};

/// Logical positions and clips, in frame pixels.
pub(crate) struct TargetMap {
    pub scale: (f64, f64),
    pub origin: (f64, f64),
    /// Where the viewport lands in the frame; nothing draws outside it.
    pub content: Area,
    /// The fit and frame size the rest was made from, for the clip.
    pub fit: ProjectionFit,
    pub frame: UVec2,
}

impl TargetMap {
    pub(crate) fn point(&self, logical: Vec2) -> (f64, f64) {
        (
            self.origin.0 + logical.x as f64 * self.scale.0,
            self.origin.1 + logical.y as f64 * self.scale.1,
        )
    }

    /// The frame pixels a draw may touch: the content area cut by the draw's
    /// clip, which is projected by the routine the GL scissor uses, so both
    /// round an edge the same way.
    pub(crate) fn clip(&self, clip: Option<RenderClipRect>) -> Area {
        let Some(logical_clip) = clip else {
            return self.content;
        };
        let scissor = project_logical_clip_to_physical_scissor(ScissorProjectionInput {
            logical_clip,
            fit: self.fit,
            physical_output_size: self.frame,
        });
        match scissor {
            Some(rect) => Area {
                x0: rect.x,
                y0: rect.y,
                x1: rect.right(),
                y1: rect.bottom(),
            }
            .intersect(self.content),
            // An empty area: the clip leaves nothing.
            None => Area {
                x0: 0,
                y0: 0,
                x1: 0,
                y1: 0,
            },
        }
    }
}

/// A band of frame rows being drawn: `pixels` holds whole rows of
/// `row_bytes` bytes, the first of them frame row `first_row`.
pub(crate) struct Rows<'a> {
    pub pixels: &'a mut [u8],
    pub first_row: i32,
    pub row_bytes: usize,
}

impl Rows<'_> {
    /// The frame rows held, as a half-open range.
    pub(crate) fn range(&self) -> (i32, i32) {
        let count = (self.pixels.len() / self.row_bytes) as i32;
        (self.first_row, self.first_row + count)
    }

    pub(crate) fn run(&mut self, x: i32, y: i32, count: usize) -> &mut [u8] {
        let start = (y - self.first_row) as usize * self.row_bytes + x as usize * 4;
        &mut self.pixels[start..start + count * 4]
    }
}

/// The rows one thread draws through: a scanline of texels on their way to
/// the frame, one of palette indices on their way to being looked up, and
/// the runs of the enlarged indexed quad drawn last.
#[derive(Default)]
pub(crate) struct Lines {
    pub texels: Vec<u8>,
    pub indices: Vec<u8>,
    pub runs: span::Runs,
}

impl Lines {
    /// Make room for rows of `row_bytes` bytes of pixels.
    pub(crate) fn hold(&mut self, row_bytes: usize) {
        self.texels.resize(row_bytes, 0);
        self.indices.resize(row_bytes / 4, 0);
    }
}

/// What drawing did, for the frame's report.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Drawn {
    pub spans: u32,
    pub pixels: u64,
    pub census: Census,
}

/// The pixels a frame drew, counted by the loops that drew them: how the
/// colour was made, and where the texels were read. It answers "what is this
/// game's frame made of", which decides which loop is worth making faster.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Census {
    pixels: [u64; Census::COLOURS.len() * Census::READS.len()],
}

impl Default for Census {
    fn default() -> Self {
        Self {
            pixels: [0; Census::COLOURS.len() * Census::READS.len()],
        }
    }
}

impl Census {
    /// How a pixel's colour is made, cheapest first (see `Path` in `draw.rs`).
    pub const COLOURS: [&'static str; 6] = [
        "plain",
        "tinted",
        "premultiplied",
        "multiplied",
        "recoloured",
        "float",
    ];
    /// Where its texel is read: an RGBA row where it lies, the same mirrored,
    /// RGBA texels fetched one by one (scaled or turned); then palette
    /// indices at one texel a pixel, enlarged along their rows, reduced
    /// along them, and gathered one by one (turned, slanted, or a span that
    /// leaves its source).
    pub const READS: [&'static str; 7] = [
        "in place",
        "mirrored",
        "fetched",
        "indexed",
        "indexed enlarged",
        "indexed reduced",
        "indexed gathered",
    ];

    pub(crate) fn count(&mut self, way: u8, pixels: usize) {
        self.pixels[way as usize] += pixels as u64;
    }

    pub(crate) fn add(&mut self, other: &Census) {
        for (sum, part) in self.pixels.iter_mut().zip(other.pixels) {
            *sum += part;
        }
    }

    /// Every kind that drew a pixel: its colour, its read, its pixels.
    pub fn kinds(&self) -> impl Iterator<Item = (&'static str, &'static str, u64)> + '_ {
        self.pixels
            .iter()
            .enumerate()
            .filter(|(_, &pixels)| pixels != 0)
            .map(|(way, &pixels)| {
                let reads = Self::READS.len();
                (Self::COLOURS[way / reads], Self::READS[way % reads], pixels)
            })
    }
}

/// How a quad's pixels are produced, cheapest first. A triangle of a mesh
/// has the same choice (`meshes.rs`).
#[derive(Debug, Clone, Copy)]
pub(crate) enum Path {
    /// Straight-alpha texels blended as they are: untinted `Alpha` draws of
    /// straight images, which is most sprites and all text.
    StraightOver,
    /// Straight-alpha texels multiplied by a colour and with a colour added,
    /// then blended: tints, fades and flashes, in integers.
    TintedOver(Tint),
    /// Premultiplied texels combined as they are.
    Premultiplied(Combine),
    /// Straight-alpha texels through the colour stage in fixed point, then
    /// combined: the other blend modes, blend weights, invert, desaturate.
    Recoloured(Recolour, Combine),
    /// Premultiplied texels times a colour, then combined: a tinted draw of
    /// a premultiplied image.
    Multiplied([u8; 4], Combine),
    /// Texels through the colour stage in floating point, a pixel at a time:
    /// what is left, which is the other colour effects on premultiplied
    /// textures and values outside the usual ranges. Slow.
    Shaded(Shade, Combine),
    /// The same with a colour of its own at every pixel: a triangle of a
    /// mesh whose corners differ in colour. The stage is the one for white.
    Varying(Shade, Combine),
    /// Indexed texels looked up in a palette of straight-alpha colours and
    /// blended, in one loop: the texture's own palette (`None`), or one made
    /// from it by a tint (`Palettes`). Most of an indexed game's pixels.
    IndexedOver(Option<u32>),
    /// The same for a palette whose every colour is opaque, read in place:
    /// the texels replace the frame, and nothing is tested. A backdrop.
    IndexedOpaque,
    /// Indexed texels looked up in a made palette of premultiplied colours
    /// and blended over the frame, in one loop: an indexed draw with another
    /// colour effect.
    IndexedOverPremultiplied(u32),
    /// The two above for a palette that is mostly translucent colours, such
    /// as one faded by a tint: the row is looked up, then blended by the
    /// vector loop, where the single loop would blend a pixel at a time.
    IndexedBlended(Option<u32>),
    /// Indexed texels looked up in a made palette of premultiplied colours,
    /// then combined: the other blend modes, and the translucent case.
    IndexedCombined(u32, Combine),
}

/// Palettes made for a frame's draws: an indexed texture's 256 colours taken
/// through a draw's colour stage once, where every pixel would otherwise go
/// through it. The pixels then cost what an untinted draw's do.
///
/// A made palette holds exactly what the stage gives each colour, so the
/// frame is the same bytes either way.
#[derive(Default)]
pub(crate) struct Palettes {
    made: Vec<Palette>,
    /// What the last one was made from: a run of quads, such as a line of
    /// text or a tiled layer, shares one palette and one effect.
    last: Option<(PaletteSource, Stage)>,
    /// Whether that one is mostly translucent colours.
    last_blends: bool,
    /// What the colours of the last palette drawn as it is are.
    own: Option<(PaletteSource, Colours)>,
}

/// What a palette's colours are.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Colours {
    /// Every one opaque: an image drawn with it hides what is under it.
    Opaque,
    /// Mostly opaque or absent, which the palette loops copy or skip.
    Mixed,
    /// More translucent than opaque: the loops that copy opaque texels would
    /// blend most pixels one by one, so the vector blend draws these.
    Translucent,
}

/// A palette row of the core: its page's id and revision, and the row.
type PaletteSource = (u64, u64, u32);

#[derive(Clone, Copy, PartialEq)]
enum Stage {
    Tint([u8; 8]),
    Recolour([i16; 16], bool, Combine),
}

impl Palettes {
    /// A quad smaller than this goes through its colour stage pixel by
    /// pixel: making a palette costs about what staging this many pixels does.
    const WORTH_MAKING: i64 = 256;

    pub(crate) fn clear(&mut self) {
        self.made.clear();
        self.last = None;
        self.own = None;
    }

    /// What a palette's colours are, for choosing the loop that draws them.
    fn kind(palette: &Palette) -> Colours {
        let (mut opaque, mut translucent) = (0u32, 0u32);
        for colour in palette {
            opaque += (colour[3] == 255) as u32;
            translucent += (colour[3] != 255 && *colour != [0; 4]) as u32;
        }
        if opaque == 256 {
            Colours::Opaque
        } else if translucent > opaque {
            Colours::Translucent
        } else {
            Colours::Mixed
        }
    }

    pub(crate) fn get(&self, index: u32) -> Option<&Palette> {
        self.made.get(index as usize)
    }

    /// The indexed form of `path` for a quad of `pixels` pixels drawing with
    /// `palette`, which is `from` in the core; `None` to leave it as it is.
    pub(crate) fn through(
        &mut self,
        path: Path,
        palette: &Palette,
        from: PaletteSource,
        pixels: i64,
    ) -> Option<Path> {
        let stage = match path {
            Path::StraightOver => {
                if pixels < Self::WORTH_MAKING {
                    return Some(Path::IndexedOver(None));
                }
                let colours = match self.own {
                    Some((known, colours)) if known == from => colours,
                    _ => Self::kind(palette),
                };
                self.own = Some((from, colours));
                return Some(match colours {
                    Colours::Opaque => Path::IndexedOpaque,
                    Colours::Mixed => Path::IndexedOver(None),
                    Colours::Translucent => Path::IndexedBlended(None),
                });
            }
            Path::TintedOver(tint) => Some(Stage::Tint(tint.bytes)),
            Path::Recoloured(recolour, combine) => Some(Stage::Recolour(
                recolour.words,
                recolour.desaturates,
                combine,
            )),
            Path::Shaded(..) => None,
            _ => return None,
        };
        let index = self.made.len() as u32;
        let shared = stage.is_some() && self.last == stage.map(|stage| (from, stage));
        if !shared {
            if pixels < Self::WORTH_MAKING {
                return None;
            }
            let mut made = *palette;
            match path {
                Path::TintedOver(tint) => {
                    for colour in &mut made {
                        *colour = span::tinted(colour, &tint.bytes);
                    }
                }
                Path::Recoloured(recolour, _) => {
                    for colour in &mut made {
                        *colour = recolour.pixel(*colour);
                    }
                }
                Path::Shaded(shade, _) => shade.apply(made.as_flattened_mut()),
                _ => return None,
            }
            self.last_blends = Self::kind(&made) == Colours::Translucent;
            self.made.push(made);
            self.last = stage.map(|stage| (from, stage));
        }
        let index = if shared { index - 1 } else { index };
        Some(match (path, self.last_blends) {
            (Path::TintedOver(_), false) => Path::IndexedOver(Some(index)),
            (Path::TintedOver(_), true) => Path::IndexedBlended(Some(index)),
            (Path::Recoloured(_, Combine::Over) | Path::Shaded(_, Combine::Over), false) => {
                Path::IndexedOverPremultiplied(index)
            }
            (Path::Recoloured(_, combine) | Path::Shaded(_, combine), _) => {
                Path::IndexedCombined(index, combine)
            }
            _ => return None,
        })
    }
}

/// The bytes that multiply a premultiplied texel for a draw that only tints:
/// `None` when it does more, or tints outside 0 to 1.
fn multiplier(color_mod: Color, transform: ColorTransform, blend: BlendMode) -> Option<[u8; 4]> {
    let channels = [color_mod.r, color_mod.g, color_mod.b, color_mod.a];
    let only_tints = transform.is_identity()
        && !matches!(blend, BlendMode::AlphaSrcDst { .. })
        && channels.iter().all(|value| (0.0..=1.0).contains(value));
    only_tints.then(|| channels.map(|value| (value * 255.0 + 0.5) as u8))
}

/// How a draw's pixels are produced, before a palette is considered: what
/// its colour, colour transform and blend ask of texels held as `alpha`.
pub(crate) fn path_of(
    color_mod: Color,
    transform: ColorTransform,
    blend: BlendMode,
    alpha: AlphaMode,
) -> Path {
    let combine = combine_of(blend);
    let plain = Shade::is_plain(color_mod, transform, blend);
    // An untinted draw, which is most of them, has no tint to work out.
    let tinted = !plain && alpha == AlphaMode::Straight && combine == Combine::Over;
    let tint = tinted
        .then(|| Tint::of(color_mod, transform, blend))
        .flatten();
    let recolour = || Recolour::of(color_mod, transform, alpha, blend);
    match (plain, alpha, tint) {
        (true, AlphaMode::Straight, _) if combine == Combine::Over => Path::StraightOver,
        (true, AlphaMode::Premultiplied, _) => Path::Premultiplied(combine),
        (_, _, Some(tint)) => Path::TintedOver(tint),
        _ => match recolour() {
            Some(recolour) => Path::Recoloured(recolour, combine),
            None => {
                let multiplier = multiplier(color_mod, transform, blend)
                    .filter(|_| alpha == AlphaMode::Premultiplied);
                match multiplier {
                    Some(by) => Path::Multiplied(by, combine),
                    None => Path::Shaded(Shade::new(color_mod, transform, alpha, blend), combine),
                }
            }
        },
    }
}

pub(crate) fn combine_of(blend: BlendMode) -> Combine {
    match blend {
        BlendMode::None => Combine::Replace,
        BlendMode::Alpha | BlendMode::AlphaSrcDst { .. } => Combine::Over,
        BlendMode::Add => Combine::Add,
        BlendMode::Subtract => Combine::Subtract,
        BlendMode::Multiply => Combine::Multiply,
    }
}

/// Where a path's pixels are counted in the `Census`: its colour kind.
pub(crate) fn colour_kind(path: Path) -> u8 {
    match path {
        Path::StraightOver => 0,
        Path::TintedOver(_) => 1,
        Path::Premultiplied(_) => 2,
        Path::Multiplied(..) => 3,
        Path::Recoloured(..) => 4,
        _ => 5,
    }
}

/// Where a span's texels are read from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Read {
    /// The texture's own row, left to right: an RGBA texture drawn one texel
    /// a pixel, which is most draws. Nothing is copied before the blend.
    InPlace,
    /// The texture's own row, right to left: the same, mirrored.
    InPlaceReversed,
    /// A row of an indexed texture, stepped along by the palette loop itself:
    /// an indexed draw scaled along its rows.
    Stepped,
    /// The scratch row, after `Texels::fetch` filled it, or `Texels::gather`
    /// for the palette loops: whatever is left, which is turned and slanted
    /// draws, scaled RGBA ones, and spans that leave their source.
    Fetched,
}

/// A quad ready to draw.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Prepared {
    /// Which of the frame's drawn primitives this is.
    pub primitive: u32,
    setup: Quad,
    path: Path,
    read: Read,
    /// The quad's place in the `Census`.
    way: u8,
    /// A hash of everything that decides the quad's pixels (`fingerprint.rs`).
    pub fingerprint: u64,
}

impl Prepared {
    /// `None` when the quad draws nothing: off the frame, clipped away,
    /// degenerate, or naming texels its texture does not have.
    /// `fingerprinted` asks for the quad's fingerprint, which costs a few
    /// hundred cycles and is only read for a frame whose buffer is
    /// remembered.
    pub(crate) fn new(
        primitive: u32,
        quad: &RenderQuad,
        map: &TargetMap,
        palettes: &mut Palettes,
        fingerprinted: bool,
    ) -> Option<Self> {
        let texels = Texels::of(&quad.texture)?;
        let from = quad.source_rect;
        let (width, height) = texels.size();
        if from.x.saturating_add(from.width) > width || from.y.saturating_add(from.height) > height
        {
            return None;
        }
        let source = Source {
            x: from.x,
            y: from.y,
            width: from.width,
            height: from.height,
        };
        let corners = [
            map.point(quad.positions[0]),
            map.point(quad.positions[1]),
            map.point(quad.positions[2]),
        ];
        let setup = Quad::new(corners, source, map.clip(quad.state.clip))?;

        let alpha = quad.texture.alpha_mode();
        let path = path_of(
            quad.color_mod,
            quad.color_transform,
            quad.state.blend,
            alpha,
        );
        let colour = colour_kind(path);
        // One texel a pixel along a texture row, every span inside the source.
        let along = |step: Fixed| setup.du == step && setup.dv == 0 && setup.is_boxed_inside();
        // An indexed texture draws through a palette where it can.
        let indexed = match &quad.texture {
            RenderTexture::Indexed {
                palette: page,
                palette_row,
                ..
            } => texels.palette().and_then(|palette| {
                let from = (page.id, page.revision, *palette_row);
                palettes.through(path, palette, from, setup.pixels())
            }),
            _ => None,
        };
        let path = indexed.unwrap_or(path);
        // The straight copy is for rows read where they lie.
        let path = match path {
            Path::IndexedOpaque if !along(FIXED_ONE) => Path::IndexedOver(None),
            path => path,
        };
        let rows_in_place = indexed.is_some() || matches!(texels, Texels::Rgba { .. });
        let read = if rows_in_place && along(FIXED_ONE) {
            Read::InPlace
        } else if rows_in_place && along(-FIXED_ONE) {
            Read::InPlaceReversed
        } else if indexed.is_some() && setup.dv == 0 && setup.is_boxed_inside() {
            Read::Stepped
        } else {
            Read::Fetched
        };
        let unit = setup.du.unsigned_abs() == FIXED_ONE as u64 && setup.dv == 0;
        let enlarged = setup.du.unsigned_abs() < FIXED_ONE as u64;
        let reads = match (texels, read) {
            (Texels::Indexed { .. }, _) if unit => 3,
            (Texels::Indexed { .. }, Read::Stepped) if enlarged => 4,
            (Texels::Indexed { .. }, Read::Stepped) => 5,
            (Texels::Indexed { .. }, _) => 6,
            (_, Read::InPlace) => 0,
            (_, Read::InPlaceReversed) => 1,
            (_, Read::Fetched | Read::Stepped) => 2,
        };
        Some(Self {
            primitive,
            setup,
            path,
            read,
            way: colour * Census::READS.len() as u8 + reads,
            fingerprint: match fingerprinted {
                true => crate::fingerprint::of_quad(quad),
                false => 0,
            },
        })
    }

    /// The frame rows the quad may touch, as a half-open range.
    pub(crate) fn rows(&self) -> (i32, i32) {
        self.setup.rows()
    }

    pub(crate) fn is_shaded(&self) -> bool {
        matches!(self.path, Path::Shaded(..))
    }

    /// Whether the quad writes every pixel of the frame rows `rows` of a
    /// frame `width` pixels wide, whatever they held: an opaque backdrop.
    /// A band it is the first quad of need not be cleared.
    pub(crate) fn hides(&self, rows: (i32, i32), width: i32) -> bool {
        matches!(self.path, Path::IndexedOpaque) && self.setup.covers(rows, width)
    }

    /// Draw the part of the quad inside `rows`. `quad` is the quad this was
    /// prepared from, `palettes` the frame's made palettes, and `lines` the
    /// calling thread's scratch rows.
    ///
    /// Each way of producing pixels gets its own loop over the rows, so a
    /// scanline is a call to one pixel loop and nothing is decided per row.
    pub(crate) fn draw(
        &self,
        quad: &RenderQuad,
        rows: &mut Rows<'_>,
        palettes: &Palettes,
        lines: &mut Lines,
        drawn: &mut Drawn,
    ) {
        let Lines {
            texels: scratch,
            indices,
            runs,
        } = lines;
        let (scratch, indices) = (&mut scratch[..], &mut indices[..]);
        // `new` saw this texture and checked the source rectangle against it.
        let Some(texels) = Texels::of(&quad.texture) else {
            return;
        };
        let setup = &self.setup;
        // The texture row a span reads, in memory order.
        let in_place = |span: &Span| {
            let (x, y) = (
                (span.u >> FIXED_SHIFT) as usize,
                (span.v >> FIXED_SHIFT) as usize,
            );
            let first = if self.read == Read::InPlace {
                x
            } else {
                (x + 1).saturating_sub(span.count)
            };
            texels.row(first, y, span.count).unwrap_or(&[])
        };
        // The span's texels in pixel order, in the scratch row.
        let fetch = |span: &Span, scratch: &mut [u8]| {
            let fetched = &mut scratch[..span.count * 4];
            if span.inside {
                texels.fetch(fetched, span.u, span.v, setup.du, setup.dv);
            } else {
                texels.fetch_clamped(
                    fetched,
                    (span.u, span.v),
                    (setup.du, setup.dv),
                    setup.source(),
                );
            }
        };
        // The same for an indexed texture's row of palette indices.
        let index_row = |span: &Span| {
            let (x, y) = (
                (span.u >> FIXED_SHIFT) as usize,
                (span.v >> FIXED_SHIFT) as usize,
            );
            let first = if self.read == Read::InPlace {
                x
            } else {
                (x + 1).saturating_sub(span.count)
            };
            texels.index_row(first, y, span.count).unwrap_or(&[])
        };
        // The whole texture row a span of an indexed texture steps along.
        let stepped_row = |span: &Span| {
            let (width, _) = texels.size();
            let row = (span.v >> FIXED_SHIFT) as usize;
            texels.index_row(0, row, width as usize).unwrap_or(&[])
        };
        // The same with the span's first column, for a row drawn in runs:
        // every span of a boxed quad starts at one column and is as long, so
        // one table of runs serves them all.
        let enlarged = setup.du.unsigned_abs() < FIXED_ONE as u64;
        let run_row = |span: &Span| {
            let first = (span.u >> FIXED_SHIFT) as usize;
            (stepped_row(span), first, setup.du < 0)
        };
        // The span's palette indices in pixel order.
        let gather = |span: &Span, indices: &mut [u8]| {
            texels.gather(
                &mut indices[..span.count],
                (span.u, span.v),
                (setup.du, setup.dv),
                (!span.inside).then(|| setup.source()),
            );
        };
        macro_rules! each_span {
            (|$span:ident, $target:ident| $body:block) => {
                setup.spans(rows.range(), |$span| {
                    drawn.spans += 1;
                    drawn.pixels += $span.count as u64;
                    drawn.census.count(self.way, $span.count);
                    let $target = rows.run($span.x, $span.y, $span.count);
                    $body
                })
            };
        }
        match (self.path, self.read) {
            (Path::StraightOver, Read::InPlace) => each_span!(|span, target| {
                span::over_straight(target, in_place(&span));
            }),
            (Path::StraightOver, Read::InPlaceReversed) => each_span!(|span, target| {
                span::over_straight_reversed(target, in_place(&span));
            }),
            // `Stepped` is chosen for the palette paths alone.
            (Path::StraightOver, Read::Fetched | Read::Stepped) => each_span!(|span, target| {
                fetch(&span, scratch);
                span::over_straight(target, &scratch[..span.count * 4]);
            }),
            (Path::TintedOver(tint), Read::InPlace) => each_span!(|span, target| {
                span::over_straight_tinted(target, in_place(&span), &tint.bytes);
            }),
            // Mirrored or scaled: the fetch puts the texels in order.
            (Path::TintedOver(tint), _) => each_span!(|span, target| {
                fetch(&span, scratch);
                span::over_straight_tinted(target, &scratch[..span.count * 4], &tint.bytes);
            }),
            (Path::Premultiplied(combine), Read::InPlace) => each_span!(|span, target| {
                span::combine_premultiplied(target, in_place(&span), combine, true);
            }),
            (Path::Premultiplied(combine), _) => each_span!(|span, target| {
                fetch(&span, scratch);
                span::combine_premultiplied(target, &scratch[..span.count * 4], combine, true);
            }),
            // The stage writes its premultiplied row to the scratch row, from
            // the texture where that can be read in place.
            (Path::Recoloured(stage, combine), Read::InPlace) => each_span!(|span, target| {
                let row = &mut scratch[..span.count * 4];
                span::recolour(row, in_place(&span), &stage);
                span::combine_premultiplied(target, row, combine, false);
            }),
            (Path::Recoloured(stage, combine), _) => each_span!(|span, target| {
                fetch(&span, scratch);
                let row = &mut scratch[..span.count * 4];
                span::recolour_in_place(row, &stage);
                span::combine_premultiplied(target, row, combine, false);
            }),
            (Path::Multiplied(by, combine), Read::InPlace) => each_span!(|span, target| {
                let row = &mut scratch[..span.count * 4];
                span::multiply_premultiplied(row, in_place(&span), by);
                span::combine_premultiplied(target, row, combine, false);
            }),
            (Path::Multiplied(by, combine), _) => each_span!(|span, target| {
                fetch(&span, scratch);
                let row = &mut scratch[..span.count * 4];
                span::multiply_premultiplied_in_place(row, by);
                span::combine_premultiplied(target, row, combine, false);
            }),
            (Path::IndexedOpaque, _) => {
                let Some(palette) = texels.palette() else {
                    return;
                };
                each_span!(|span, target| {
                    span::look_up(target, index_row(&span), palette);
                })
            }
            (Path::IndexedOver(made), read) => {
                let palette = match made {
                    Some(made) => palettes.get(made),
                    None => texels.palette(),
                };
                let Some(palette) = palette else {
                    return;
                };
                match read {
                    Read::Stepped if enlarged => each_span!(|span, target| {
                        runs.prepare(span.u, setup.du, span.count);
                        span::indexed_over_straight_runs(target, run_row(&span), palette, runs);
                    }),
                    Read::InPlace => each_span!(|span, target| {
                        span::indexed_over_straight(target, index_row(&span), palette);
                    }),
                    Read::InPlaceReversed => each_span!(|span, target| {
                        span::indexed_over_straight_reversed(target, index_row(&span), palette);
                    }),
                    Read::Stepped => each_span!(|span, target| {
                        let step = (span.u, setup.du);
                        span::indexed_over_straight_stepped(
                            target,
                            stepped_row(&span),
                            palette,
                            step,
                        );
                    }),
                    Read::Fetched => each_span!(|span, target| {
                        gather(&span, indices);
                        span::indexed_over_straight(target, &indices[..span.count], palette);
                    }),
                }
            }
            (Path::IndexedBlended(made), read) => {
                let palette = match made {
                    Some(made) => palettes.get(made),
                    None => texels.palette(),
                };
                let Some(palette) = palette else {
                    return;
                };
                match read {
                    Read::Stepped if enlarged => each_span!(|span, target| {
                        runs.prepare(span.u, setup.du, span.count);
                        let row = &mut scratch[..span.count * 4];
                        span::look_up_runs(row, run_row(&span), palette, runs);
                        span::over_straight(target, row);
                    }),
                    Read::InPlace => each_span!(|span, target| {
                        let row = &mut scratch[..span.count * 4];
                        span::look_up(row, index_row(&span), palette);
                        span::over_straight(target, row);
                    }),
                    // `gather` puts the indices in order however they lie.
                    _ => each_span!(|span, target| {
                        gather(&span, indices);
                        let row = &mut scratch[..span.count * 4];
                        span::look_up(row, &indices[..span.count], palette);
                        span::over_straight(target, row);
                    }),
                }
            }
            (Path::IndexedCombined(made, combine), read) => {
                let Some(palette) = palettes.get(made) else {
                    return;
                };
                match read {
                    Read::Stepped if enlarged => each_span!(|span, target| {
                        runs.prepare(span.u, setup.du, span.count);
                        let row = &mut scratch[..span.count * 4];
                        span::look_up_runs(row, run_row(&span), palette, runs);
                        span::combine_premultiplied(target, row, combine, false);
                    }),
                    Read::InPlace => each_span!(|span, target| {
                        let row = &mut scratch[..span.count * 4];
                        span::look_up(row, index_row(&span), palette);
                        span::combine_premultiplied(target, row, combine, false);
                    }),
                    _ => each_span!(|span, target| {
                        gather(&span, indices);
                        let row = &mut scratch[..span.count * 4];
                        span::look_up(row, &indices[..span.count], palette);
                        span::combine_premultiplied(target, row, combine, false);
                    }),
                }
            }
            (Path::IndexedOverPremultiplied(made), read) => {
                let Some(palette) = palettes.get(made) else {
                    return;
                };
                match read {
                    Read::Stepped if enlarged => each_span!(|span, target| {
                        runs.prepare(span.u, setup.du, span.count);
                        let row = run_row(&span);
                        span::indexed_over_premultiplied_runs(target, row, palette, runs);
                    }),
                    Read::InPlace => each_span!(|span, target| {
                        span::indexed_over_premultiplied(target, index_row(&span), palette);
                    }),
                    Read::InPlaceReversed => each_span!(|span, target| {
                        let row = index_row(&span);
                        span::indexed_over_premultiplied_reversed(target, row, palette);
                    }),
                    Read::Stepped => each_span!(|span, target| {
                        let step = (span.u, setup.du);
                        span::indexed_over_premultiplied_stepped(
                            target,
                            stepped_row(&span),
                            palette,
                            step,
                        );
                    }),
                    Read::Fetched => each_span!(|span, target| {
                        gather(&span, indices);
                        span::indexed_over_premultiplied(target, &indices[..span.count], palette);
                    }),
                }
            }
            (Path::Shaded(shade, combine), _) => each_span!(|span, target| {
                fetch(&span, scratch);
                let fetched = &mut scratch[..span.count * 4];
                shade.apply(fetched);
                // The colour stage clamps what the shader clamps; its
                // output is combined as it is.
                span::combine_premultiplied(target, fetched, combine, false);
            }),
            // A colour a pixel is a mesh's, and a mesh is not a quad.
            (Path::Varying(..), _) => {}
        }
    }
}
