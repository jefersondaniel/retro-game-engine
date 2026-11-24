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
    project_logical_clip_to_physical_scissor, AlphaMode, BlendMode, ProjectionFit, RenderClipRect,
    RenderQuad, ScissorProjectionInput, UVec2, Vec2,
};

use crate::quad::{Area, Quad, Source, Span};
use crate::shade::{Shade, Tint};
use crate::source::{Texels, FIXED_ONE};
use crate::span::{self, Combine};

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
    fn point(&self, logical: Vec2) -> (f64, f64) {
        (
            self.origin.0 + logical.x as f64 * self.scale.0,
            self.origin.1 + logical.y as f64 * self.scale.1,
        )
    }

    /// The frame pixels a draw may touch: the content area cut by the draw's
    /// clip, which is projected by the routine the GL scissor uses, so both
    /// round an edge the same way.
    fn clip(&self, clip: Option<RenderClipRect>) -> Area {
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

    fn run(&mut self, x: i32, y: i32, count: usize) -> &mut [u8] {
        let start = (y - self.first_row) as usize * self.row_bytes + x as usize * 4;
        &mut self.pixels[start..start + count * 4]
    }
}

/// What drawing did, for the frame's report.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Drawn {
    pub spans: u32,
    pub pixels: u64,
}

/// How a quad's pixels are produced, cheapest first.
#[derive(Debug, Clone, Copy)]
enum Path {
    /// Straight-alpha texels blended as they are: untinted `Alpha` draws of
    /// straight images, which is most sprites and all text.
    StraightOver,
    /// Straight-alpha texels multiplied by a colour and with a colour added,
    /// then blended: tints, fades and flashes, in integers.
    TintedOver(Tint),
    /// Premultiplied texels combined as they are.
    Premultiplied(Combine),
    /// Texels through the colour stage first: everything else, in floating
    /// point a pixel at a time. Slow.
    Shaded(Shade, Combine),
}

/// A quad ready to draw.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Prepared {
    /// Which of the frame's drawn primitives this is.
    pub primitive: u32,
    setup: Quad,
    path: Path,
    /// One texel a pixel along a row, so texture rows can be read in place.
    unscaled: bool,
    /// A hash of everything that decides the quad's pixels (`fingerprint.rs`).
    pub fingerprint: u64,
}

impl Prepared {
    /// `None` when the quad draws nothing: off the frame, clipped away,
    /// degenerate, or naming texels its texture does not have.
    pub(crate) fn new(primitive: u32, quad: &RenderQuad, map: &TargetMap) -> Option<Self> {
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

        let blend = quad.state.blend;
        let combine = match blend {
            BlendMode::None => Combine::Replace,
            BlendMode::Alpha | BlendMode::AlphaSrcDst { .. } => Combine::Over,
            BlendMode::Add => Combine::Add,
            BlendMode::Subtract => Combine::Subtract,
            BlendMode::Multiply => Combine::Multiply,
        };
        let alpha = quad.texture.alpha_mode();
        let plain = Shade::is_plain(quad.color_mod, quad.color_transform, blend);
        let tint = Tint::of(quad.color_mod, quad.color_transform, blend)
            .filter(|_| alpha == AlphaMode::Straight && combine == Combine::Over);
        let path = match (plain, alpha, tint) {
            (true, AlphaMode::Straight, _) if combine == Combine::Over => Path::StraightOver,
            (true, AlphaMode::Premultiplied, _) => Path::Premultiplied(combine),
            (_, _, Some(tint)) => Path::TintedOver(tint),
            _ => Path::Shaded(
                Shade::new(quad.color_mod, quad.color_transform, alpha, blend),
                combine,
            ),
        };
        Some(Self {
            primitive,
            setup,
            path,
            unscaled: setup.dv == 0 && (setup.du == FIXED_ONE || setup.du == -FIXED_ONE),
            fingerprint: crate::fingerprint::of_quad(quad),
        })
    }

    /// The frame rows the quad may touch, as a half-open range.
    pub(crate) fn rows(&self) -> (i32, i32) {
        self.setup.rows()
    }

    pub(crate) fn is_shaded(&self) -> bool {
        matches!(self.path, Path::Shaded(..))
    }

    /// Draw the part of the quad inside `rows`. `quad` is the quad this was
    /// prepared from, and `scratch` holds a frame row of texels.
    pub(crate) fn draw(
        &self,
        quad: &RenderQuad,
        rows: &mut Rows<'_>,
        scratch: &mut [u8],
        drawn: &mut Drawn,
    ) {
        // `new` saw this texture and checked the source rectangle against it.
        let Some(texels) = Texels::of(&quad.texture) else {
            return;
        };
        let (du, dv) = (self.setup.du, self.setup.dv);
        let in_place = |span: Span| -> Option<(&[u8], bool)> {
            if !self.unscaled {
                return None;
            }
            let (x, y) = ((span.u >> 16) as usize, (span.v >> 16) as usize);
            if du > 0 {
                Some((texels.row(x, y, span.count)?, false))
            } else {
                Some((texels.row(x + 1 - span.count, y, span.count)?, true))
            }
        };
        self.setup.spans(rows.range(), |span| {
            drawn.spans += 1;
            drawn.pixels += span.count as u64;
            let target = rows.run(span.x, span.y, span.count);
            match self.path {
                Path::StraightOver => match in_place(span) {
                    Some((texture, false)) => span::over_straight(target, texture),
                    Some((texture, true)) => span::over_straight_reversed(target, texture),
                    None => {
                        let fetched = &mut scratch[..span.count * 4];
                        texels.fetch(fetched, span.u, span.v, du, dv);
                        span::over_straight(target, fetched);
                    }
                },
                Path::TintedOver(tint) => match in_place(span) {
                    Some((texture, false)) => {
                        span::over_straight_tinted(target, texture, &tint.bytes)
                    }
                    // Mirrored or scaled: the fetch puts the texels in order.
                    _ => {
                        let fetched = &mut scratch[..span.count * 4];
                        texels.fetch(fetched, span.u, span.v, du, dv);
                        span::over_straight_tinted(target, fetched, &tint.bytes);
                    }
                },
                Path::Premultiplied(combine) => match in_place(span) {
                    Some((texture, false)) => {
                        span::combine_premultiplied(target, texture, combine, true)
                    }
                    _ => {
                        let fetched = &mut scratch[..span.count * 4];
                        texels.fetch(fetched, span.u, span.v, du, dv);
                        span::combine_premultiplied(target, fetched, combine, true);
                    }
                },
                Path::Shaded(shade, combine) => {
                    let fetched = &mut scratch[..span.count * 4];
                    texels.fetch(fetched, span.u, span.v, du, dv);
                    shade.apply(fetched);
                    // The colour stage clamps what the shader clamps; its
                    // output is combined as it is.
                    span::combine_premultiplied(target, fetched, combine, false);
                }
            }
        });
    }
}
