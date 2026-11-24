//! A CPU renderer: draws the engine's retained scene into a pixel buffer.
//!
//! EXPERIMENT (issue 107): written for a host with no GPU, an Allwinner H133
//! stick with two Cortex-A7 cores, where the host shows the buffer through the
//! display hardware. It is not wired into any released host.
//!
//! Entry points: [`SoftRenderer::render`] draws one frame into a
//! [`FrameBuffer`]. It asks the core for the frame's primitives in draw order,
//! with layer transforms and layer colours already applied
//! (`engine_core::host::extract_render_primitives_into`), and draws them one
//! after another, so the order is the core's (ADR 0009).
//!
//! Each quad goes through up to three stages a scanline: `quad.rs` finds the
//! run of pixels and their texels, `source.rs` reads the texels, `shade.rs`
//! applies tints and colour transforms, and `span.rs` blends the row into the
//! frame. Untinted draws skip the middle stage, and unscaled ones read the
//! texture row where it is.
//!
//! The frame is four bytes a pixel, R, G, B, A, premultiplied. Textures are
//! read from the core's own snapshots, never copied.
//!
//! Not done yet: meshes, `TextureFilter::Linear` (drawn as nearest), the
//! present colour, and using both cores.

mod quad;
mod shade;
mod source;
mod span;

use anyhow::{ensure, Result};
use engine_core::host::{self, RenderPrimitiveScratch, RendererOutputContext};
use engine_core::{
    uvec2, AlphaMode, BlendMode, ClearMode, Color, ProjectionFit, RenderClipRect, RenderPrimitive,
    RenderQuad, RenderStats, Renderer, RendererBackendCaps, UVec2,
};

use quad::{Area, Quad, Source, Span};
use shade::Shade;
use source::{Texels, FIXED_ONE};
use span::Combine;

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

    fn run(&mut self, x: i32, y: i32, count: usize) -> &mut [u8] {
        let start = y as usize * self.stride + x as usize * 4;
        &mut self.pixels[start..start + count * 4]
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
}

/// Draws frames. Keep one for the life of the game: it owns the scratch
/// storage a frame reuses, so a steady frame allocates nothing.
#[derive(Default)]
pub struct SoftRenderer {
    primitives: RenderPrimitiveScratch,
    released: Vec<u64>,
    /// One scanline of texels on their way to the frame.
    row: Vec<u8>,
}

impl SoftRenderer {
    pub fn new() -> Self {
        Self::default()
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

        let fit = renderer.viewport().fit_to_physical_output(frame.size());
        let context = RendererOutputContext::from_projection_fit(fit);
        host::extract_render_primitives_into(renderer, context, &mut self.primitives);

        let mut report = FrameReport {
            drew: !(repeat && holds_last_frame),
            ..FrameReport::default()
        };
        if report.drew {
            if renderer.clear_mode() == ClearMode::Always || !holds_last_frame {
                clear(frame, renderer.clear_color());
            }
            let map = TargetMap::new(fit);
            if self.row.len() < frame.width as usize * 4 {
                self.row.resize(frame.width as usize * 4, 0);
            }
            for primitive in self.primitives.drawn() {
                match primitive {
                    RenderPrimitive::Quad(quad) => {
                        draw_quad(frame, quad, &map, &mut self.row, &mut report);
                        report.stats.primitive_counts.quads += 1;
                    }
                    RenderPrimitive::Mesh(_) => report.skipped_meshes += 1,
                }
            }
        }
        report.stats.primitive_counts.total = report.stats.primitive_counts.quads;
        report.stats.draw_calls = report.stats.primitive_counts.quads;
        report.stats.batches = report.stats.primitive_counts.quads;
        report.stats.culled_items = self.primitives.culled_items();
        // Drop the texture snapshots now: a page that is written while a
        // snapshot of it is alive gets copied whole (ADR 0045).
        self.primitives.clear();
        renderer.record_render(&report.stats);
        Ok(report)
    }
}

/// Logical positions and clips, in frame pixels.
struct TargetMap {
    scale: (f64, f64),
    origin: (f64, f64),
    content: Area,
}

impl TargetMap {
    fn new(fit: ProjectionFit) -> Self {
        let origin = fit.content_origin_physical;
        let size = fit.content_size_physical;
        Self {
            scale: (
                fit.logical_to_physical_scale.x as f64,
                fit.logical_to_physical_scale.y as f64,
            ),
            origin: (origin.x as f64, origin.y as f64),
            content: Area {
                x0: origin.x,
                y0: origin.y,
                x1: origin.x + size.x as i32,
                y1: origin.y + size.y as i32,
            },
        }
    }

    fn point(&self, logical: engine_core::Vec2) -> (f64, f64) {
        (
            self.origin.0 + logical.x as f64 * self.scale.0,
            self.origin.1 + logical.y as f64 * self.scale.1,
        )
    }

    /// The frame pixels a draw may touch: the content area, cut by the
    /// draw's clip, whose edges round outwards as a GL scissor's do.
    fn clip(&self, clip: Option<RenderClipRect>) -> Area {
        let Some(clip) = clip else {
            return self.content;
        };
        let (left, top) = (clip.x as f64, clip.y as f64);
        let (right, bottom) = (left + clip.width as f64, top + clip.height as f64);
        Area {
            x0: (self.origin.0 + left * self.scale.0).floor() as i32,
            y0: (self.origin.1 + top * self.scale.1).floor() as i32,
            x1: (self.origin.0 + right * self.scale.0).ceil() as i32,
            y1: (self.origin.1 + bottom * self.scale.1).ceil() as i32,
        }
        .intersect(self.content)
    }
}

/// The whole frame to the clear colour, bars included, as GL's clear writes
/// it: the colour's own components, not premultiplied.
fn clear(frame: &mut FrameBuffer<'_>, color: Color) {
    let byte = |value: f32| (value.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
    let pixel = [byte(color.r), byte(color.g), byte(color.b), byte(color.a)];
    for y in 0..frame.height as i32 {
        span::fill(frame.run(0, y, frame.width as usize), pixel);
    }
}

fn draw_quad(
    frame: &mut FrameBuffer<'_>,
    quad: &RenderQuad,
    map: &TargetMap,
    row: &mut [u8],
    report: &mut FrameReport,
) {
    let Some(texels) = Texels::of(&quad.texture) else {
        return;
    };
    let from = quad.source_rect;
    let (width, height) = texels.size();
    if from.x.saturating_add(from.width) > width || from.y.saturating_add(from.height) > height {
        return;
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
    let Some(setup) = Quad::new(corners, source, map.clip(quad.state.clip)) else {
        return;
    };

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
    let unscaled = setup.dv == 0 && (setup.du == FIXED_ONE || setup.du == -FIXED_ONE);

    if plain && alpha == AlphaMode::Straight && combine == Combine::Over {
        // Most sprites and all text: straight texels straight onto the frame.
        setup.spans(|span| {
            count(report, span);
            let target = frame.run(span.x, span.y, span.count);
            match texture_row(texels, span, setup.du, unscaled) {
                Some((texture, false)) => span::over_straight(target, texture),
                Some((texture, true)) => span::over_straight_reversed(target, texture),
                None => {
                    let fetched = &mut row[..span.count * 4];
                    texels.fetch(fetched, span.u, span.v, setup.du, setup.dv);
                    span::over_straight(target, fetched);
                }
            }
        });
        return;
    }

    let shade = (!(plain && alpha == AlphaMode::Premultiplied)).then(|| {
        report.shaded_quads += 1;
        Shade::new(quad.color_mod, quad.color_transform, alpha, blend)
    });
    setup.spans(|span| {
        count(report, span);
        let target = frame.run(span.x, span.y, span.count);
        if shade.is_none() {
            // Premultiplied and untouched: the texture row is the source.
            if let Some((texture, false)) = texture_row(texels, span, setup.du, unscaled) {
                span::combine_premultiplied(target, texture, combine);
                return;
            }
        }
        let fetched = &mut row[..span.count * 4];
        texels.fetch(fetched, span.u, span.v, setup.du, setup.dv);
        if let Some(shade) = &shade {
            shade.apply(fetched);
        }
        span::combine_premultiplied(target, fetched, combine);
    });
}

/// The span's texels where they are in the texture, when the quad is
/// unscaled, and whether to read them right to left (a mirrored quad).
fn texture_row<'a>(
    texels: Texels<'a>,
    span: Span,
    du: i32,
    unscaled: bool,
) -> Option<(&'a [u8], bool)> {
    if !unscaled {
        return None;
    }
    let (x, y) = ((span.u >> 16) as usize, (span.v >> 16) as usize);
    if du > 0 {
        Some((texels.row(x, y, span.count)?, false))
    } else {
        Some((texels.row(x + 1 - span.count, y, span.count)?, true))
    }
}

fn count(report: &mut FrameReport, span: Span) {
    report.spans += 1;
    report.pixels += span.count as u64;
}

#[cfg(test)]
mod tests;
