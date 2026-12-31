//! Turning the engine's quads and meshes into triangles for GXM.
//!
//! Positions come in logical pixels and leave in clip space, so the vertex
//! program only copies them. Clip rectangles are cut here as well: the GPU's
//! own region clip works in 32-pixel tiles, and most draws are either wholly
//! inside their rectangle or wholly outside it, which one box test settles.
//! What does cross an edge is cut as a polygon, with every attribute
//! interpolated in homogeneous coordinates, so a mesh in perspective keeps
//! its texture mapping.

use std::ops::Range;

use engine_core::{
    project_logical_clip_to_physical_scissor, BlendMode, Color, ColorTransform,
    PhysicalScissorRect, ProjectionFit, RenderPrimitiveState, ScissorProjectionInput, UVec2, Vec2,
};

/// The most vertices one draw addresses: 16-bit indices must stay under the
/// 64000 that GXM allows with 16-bit index sources.
pub(crate) const MAX_DRAW_VERTICES: usize = 60_000;

/// One vertex as the GPU reads it. The order is the attribute table's in
/// `gxm::context`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Vertex {
    pub position: [f32; 4],
    pub multiply: [f32; 4],
    pub add: [f32; 4],
    pub uv: [f32; 2],
}

/// The two colours the fragment program combines with a premultiplied texel
/// `t`: `rgb = min(t.rgb * multiply.rgb + t.a * add.rgb, t.a * add.a)` and
/// `a = t.a * multiply.a`.
///
/// They hold the engine's colour stage (ADR 0032): multiply, invert and add
/// on the straight colour, a clamp to 1, then the multiplication by alpha and
/// by the blend mode's source weights. Desaturation and a tint alpha above 1 are
/// done to the texels instead (`texels::Edit`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ColorTerms {
    pub multiply: [f32; 4],
    pub add: [f32; 4],
}

impl ColorTerms {
    pub(crate) const PLAIN: Self = Self {
        multiply: [1.0; 4],
        add: [0.0, 0.0, 0.0, 1.0],
    };

    pub(crate) fn new(color: Color, transform: ColorTransform, blend: BlendMode) -> Self {
        let (source_color, source_alpha) = match blend {
            BlendMode::AlphaSrcDst { src, dst } => (src.get(), 1.0 - dst.get()),
            _ => (1.0, 1.0),
        };
        let alpha = color.a.clamp(0.0, 1.0);
        let weight = alpha * source_color;
        let sign = if transform.is_inverted() { -1.0 } else { 1.0 };
        let add = transform.add_color();
        // Inverting is 1 - c, so its multiplier turns negative and what is
        // added gains the 1, times the tint.
        let offset = |tint: f32, add: f32| {
            let one = if transform.is_inverted() { tint } else { 0.0 };
            (add + one) * weight
        };
        Self {
            multiply: [
                sign * color.r * weight,
                sign * color.g * weight,
                sign * color.b * weight,
                alpha * source_alpha,
            ],
            add: [
                offset(color.r, add.r),
                offset(color.g, add.g),
                offset(color.b, add.b),
                weight,
            ],
        }
    }

    /// One flat colour from a white texture, not premultiplied: for clearing.
    pub(crate) fn solid(color: Color) -> Self {
        Self {
            multiply: [color.r, color.g, color.b, color.a],
            ..Self::PLAIN
        }
    }
}

/// Where logical pixels land on the surface being drawn.
#[derive(Clone, Copy)]
pub(crate) struct Surface {
    fit: ProjectionFit,
}

/// A corner before it is cut: `x` and `y` are surface pixels times `w`, which
/// makes every attribute linear along an edge.
#[derive(Debug, Clone, Copy)]
struct Corner {
    x: f32,
    y: f32,
    w: f32,
    uv: [f32; 2],
    color: ColorTerms,
}

impl Corner {
    fn mix(self, other: Self, t: f32) -> Self {
        let mix = |a: f32, b: f32| a + (b - a) * t;
        let mix4 = |a: [f32; 4], b: [f32; 4]| std::array::from_fn(|i| mix(a[i], b[i]));
        Self {
            x: mix(self.x, other.x),
            y: mix(self.y, other.y),
            w: mix(self.w, other.w),
            uv: [mix(self.uv[0], other.uv[0]), mix(self.uv[1], other.uv[1])],
            color: ColorTerms {
                multiply: mix4(self.color.multiply, other.color.multiply),
                add: mix4(self.color.add, other.color.add),
            },
        }
    }
}

/// A corner as callers give it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Point {
    /// Logical pixels.
    pub position: Vec2,
    pub w: f32,
    pub uv: [f32; 2],
    pub color: ColorTerms,
}

/// How a draw's box lies against its clip rectangle.
#[derive(Debug, PartialEq, Eq)]
enum Reach {
    Inside,
    Across,
    Outside,
}

fn reach(corners: &[Corner], area: PhysicalScissorRect) -> Reach {
    let (mut min, mut max) = (Vec2::INFINITY, Vec2::NEG_INFINITY);
    for corner in corners {
        // Behind the eye there is no box; let the cut deal with it.
        if corner.w <= 0.0 {
            return Reach::Across;
        }
        let at = Vec2::new(corner.x, corner.y) / corner.w;
        min = min.min(at);
        max = max.max(at);
    }
    let low = Vec2::new(area.x as f32, area.y as f32);
    let high = Vec2::new(area.right() as f32, area.bottom() as f32);
    if min.x >= low.x && min.y >= low.y && max.x <= high.x && max.y <= high.y {
        Reach::Inside
    } else if max.x <= low.x || max.y <= low.y || min.x >= high.x || min.y >= high.y {
        Reach::Outside
    } else {
        Reach::Across
    }
}

/// Buffers a cut reuses, so a frame allocates nothing for it.
#[derive(Default)]
pub(crate) struct Scratch {
    corners: Vec<Corner>,
    polygon: Vec<Corner>,
    next: Vec<Corner>,
}

/// Where a new count of indices starts.
#[derive(Debug, Default, Clone, Copy)]
struct Block {
    /// The vertex that index 0 means from here on.
    vertex: usize,
    first_index: usize,
}

/// Vertices and indices of a run of draws. A draw addresses a limited number
/// of vertices, so indices count from the start of a block of vertices;
/// `runs` says which block some indices belong to.
#[derive(Default)]
pub(crate) struct Triangles {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u16>,
    /// The blocks after the first, which starts at 0.
    blocks: Vec<Block>,
    scratch: Scratch,
}

impl Surface {
    pub(crate) fn new(fit: ProjectionFit) -> Self {
        Self { fit }
    }

    fn corner(&self, point: &Point) -> Corner {
        let at = self.fit.content_origin_physical.as_vec2()
            + point.position * self.fit.logical_to_physical_scale;
        Corner {
            x: at.x * point.w,
            y: at.y * point.w,
            w: point.w,
            uv: point.uv,
            color: point.color,
        }
    }

    fn vertex(&self, corner: &Corner) -> Vertex {
        let size = self.fit.physical_output_size.as_vec2();
        Vertex {
            position: [
                corner.x * 2.0 / size.x - corner.w,
                corner.w - corner.y * 2.0 / size.y,
                0.0,
                corner.w,
            ],
            multiply: corner.color.multiply,
            add: corner.color.add,
            uv: corner.uv,
        }
    }

    /// The surface pixels a draw may touch: its clip, inside the scene. The
    /// bars around the scene are never drawn on.
    fn area(&self, state: RenderPrimitiveState) -> Option<PhysicalScissorRect> {
        match state.clip {
            None => Some(self.fit.content_rect_physical()),
            Some(logical_clip) => {
                project_logical_clip_to_physical_scissor(ScissorProjectionInput {
                    logical_clip,
                    fit: self.fit,
                    physical_output_size: self.fit.physical_output_size,
                })
            }
        }
    }
}

impl Triangles {
    pub(crate) fn clear(&mut self) {
        self.vertices.clear();
        self.indices.clear();
        self.blocks.clear();
    }

    /// The index of the next vertex, in a block with room for `count` more.
    fn room_for(&mut self, count: usize) -> usize {
        let block = self.blocks.last().map_or(0, |block| block.vertex);
        let next = self.vertices.len() - block;
        if next + count <= MAX_DRAW_VERTICES {
            return next;
        }
        self.blocks.push(Block {
            vertex: self.vertices.len(),
            first_index: self.indices.len(),
        });
        0
    }

    /// `indices` split by block: the vertex index 0 means, and the indices.
    pub(crate) fn runs(
        &self,
        indices: Range<usize>,
    ) -> impl Iterator<Item = (usize, Range<usize>)> + '_ {
        let blocks = std::iter::once(Block::default()).chain(self.blocks.iter().copied());
        let ends = self.blocks.iter().map(|block| block.first_index);
        blocks
            .zip(ends.chain(std::iter::once(usize::MAX)))
            .map(move |(block, end)| {
                let run = indices.start.max(block.first_index)..indices.end.min(end);
                (block.vertex, run)
            })
            .filter(|(_, run)| !run.is_empty())
    }

    /// Add the triangles `indices` make of `points`, cut to the draw's clip.
    pub(crate) fn push(
        &mut self,
        surface: &Surface,
        state: RenderPrimitiveState,
        points: impl Iterator<Item = Point>,
        indices: &[u32],
    ) {
        let Some(area) = surface.area(state) else {
            return;
        };
        let mut scratch = std::mem::take(&mut self.scratch);
        scratch.corners.clear();
        scratch
            .corners
            .extend(points.map(|point| surface.corner(&point)));
        match reach(&scratch.corners, area) {
            Reach::Outside => {}
            Reach::Inside if scratch.corners.len() <= MAX_DRAW_VERTICES => {
                let base = self.room_for(scratch.corners.len());
                self.vertices
                    .extend(scratch.corners.iter().map(|corner| surface.vertex(corner)));
                self.indices
                    .extend(indices.iter().map(|index| (base + *index as usize) as u16));
            }
            // Cut, or too large for one block: triangle by triangle.
            Reach::Inside | Reach::Across => {
                for triangle in indices.as_chunks::<3>().0 {
                    self.push_cut(surface, area, *triangle, &mut scratch);
                }
            }
        }
        self.scratch = scratch;
    }

    fn push_cut(
        &mut self,
        surface: &Surface,
        area: PhysicalScissorRect,
        triangle: [u32; 3],
        scratch: &mut Scratch,
    ) {
        let Scratch {
            corners,
            polygon,
            next,
        } = scratch;
        polygon.clear();
        polygon.extend(triangle.map(|index| corners[index as usize]));
        let (left, top) = (area.x as f32, area.y as f32);
        let (right, bottom) = (area.right() as f32, area.bottom() as f32);
        // Each is positive on the side that stays.
        let edges: [&dyn Fn(&Corner) -> f32; 4] = [
            &|c| c.x - left * c.w,
            &|c| right * c.w - c.x,
            &|c| c.y - top * c.w,
            &|c| bottom * c.w - c.y,
        ];
        for inside in edges {
            next.clear();
            for (at, corner) in polygon.iter().enumerate() {
                let before = &polygon[(at + polygon.len() - 1) % polygon.len()];
                let (from, to) = (inside(before), inside(corner));
                if (from >= 0.0) != (to >= 0.0) {
                    next.push(before.mix(*corner, from / (from - to)));
                }
                if to >= 0.0 {
                    next.push(*corner);
                }
            }
            std::mem::swap(polygon, next);
            if polygon.is_empty() {
                return;
            }
        }
        let base = self.room_for(polygon.len()) as u16;
        self.vertices
            .extend(polygon.iter().map(|corner| surface.vertex(corner)));
        for second in 1..polygon.len() as u16 - 1 {
            self.indices
                .extend([base, base + second, base + second + 1]);
        }
    }

    /// A rectangle of surface pixels showing the whole of a texture.
    pub(crate) fn push_rectangle(
        &mut self,
        size: UVec2,
        rect: PhysicalScissorRect,
        nudge: Vec2,
        color: ColorTerms,
    ) {
        let base = self.room_for(4) as u16;
        let size = size.as_vec2();
        for (x, y, u, v) in [
            (rect.x, rect.y, 0.0, 0.0),
            (rect.right(), rect.y, 1.0, 0.0),
            (rect.x, rect.bottom(), 0.0, 1.0),
            (rect.right(), rect.bottom(), 1.0, 1.0),
        ] {
            self.vertices.push(Vertex {
                position: [
                    x as f32 * 2.0 / size.x - 1.0,
                    1.0 - y as f32 * 2.0 / size.y,
                    0.0,
                    1.0,
                ],
                multiply: color.multiply,
                add: color.add,
                uv: [u + nudge.x, v + nudge.y],
            });
        }
        self.indices
            .extend(QUAD_INDICES.map(|index| base + index as u16));
    }
}

/// How far past a texel's edge, in texels, unfiltered pictures are sampled. Scaled by
/// 1.5, as 640x360 is to fill the screen, every third pixel falls on the edge
/// between two texels, where rounding would choose one or the other pixel by
/// pixel. Far below what moves any other sample.
pub(crate) const NEAREST_NUDGE: f32 = 1.0 / 512.0;

/// The nudge along a side of a texture, given where that side runs to on the screen.
/// A shape covers the pixels on its left and top edges, not those on its right and
/// bottom ones. So a mirrored picture starts on its *last* edge, and is nudged back
/// into itself.
pub(crate) fn nearest_nudge(side: Vec2) -> f32 {
    let along = if side.x.abs() >= side.y.abs() {
        side.x
    } else {
        side.y
    };
    if along < 0.0 {
        -NEAREST_NUDGE
    } else {
        NEAREST_NUDGE
    }
}

/// Two triangles over corners in the order top left, top right, bottom left,
/// bottom right.
pub(crate) const QUAD_INDICES: [u32; 6] = [0, 1, 2, 2, 1, 3];

#[cfg(test)]
mod tests {
    use super::*;
    use engine_core::{uvec2, vec2, BlendWeight, RenderClipRect, ViewportConfig};

    /// The fragment program's arithmetic on a premultiplied texel.
    fn shade(terms: ColorTerms, texel: [f32; 4]) -> [f32; 4] {
        let limit = texel[3] * terms.add[3];
        let mut out: [f32; 4] = std::array::from_fn(|i| texel[i] * terms.multiply[i]);
        for (channel, add) in out.iter_mut().zip(terms.add).take(3) {
            *channel = (*channel + texel[3] * add).min(limit).max(0.0);
        }
        out
    }

    fn assert_close(actual: [f32; 4], expected: [f32; 4]) {
        for (a, e) in actual.iter().zip(expected) {
            assert!((a - e).abs() < 1e-5, "{actual:?} is not {expected:?}");
        }
    }

    /// The colour stage as ADR 0032 states it, on a straight texel.
    fn reference(texel: [f32; 4], color: Color, transform: ColorTransform) -> [f32; 4] {
        let add = transform.add_color();
        let channel = |x: f32, tint: f32, add: f32| {
            let x = if transform.is_inverted() { 1.0 - x } else { x };
            (x * tint + add).clamp(0.0, 1.0) * texel[3] * color.a
        };
        [
            channel(texel[0], color.r, add.r),
            channel(texel[1], color.g, add.g),
            channel(texel[2], color.b, add.b),
            texel[3] * color.a,
        ]
    }

    #[test]
    fn color_terms_match_the_engines_color_stage() {
        let straight = [0.9, 0.4, 0.1, 0.5];
        let premultiplied = [0.45, 0.2, 0.05, 0.5];
        let tint = Color::rgba(0.8, 0.5, 1.0, 0.6);
        for transform in [
            ColorTransform::identity(),
            ColorTransform::inverted(),
            // Past white: held to the texel's own alpha.
            ColorTransform::flash(Color::rgb(1.0, 0.7, 0.2)),
            ColorTransform::inverted().add(Color::rgb(-0.6, 0.1, 0.3)),
        ] {
            assert_close(
                shade(
                    ColorTerms::new(tint, transform, BlendMode::Alpha),
                    premultiplied,
                ),
                reference(straight, tint, transform),
            );
        }
        assert_close(shade(ColorTerms::PLAIN, premultiplied), premultiplied);
    }

    #[test]
    fn unfiltered_sprites_show_only_their_own_texels() {
        // A cell of 32 texels at 32 in its sheet, drawn 1.5 times as large.
        const SCALE: f32 = 1.5;
        for left in (0..64).map(|x| x as f32 * SCALE) {
            for mirrored in [false, true] {
                let width = 32.0 * SCALE;
                let side = vec2(if mirrored { -width } else { width }, 0.0);
                let nudge = nearest_nudge(side);
                let covered = (0..200)
                    .map(|pixel| pixel as f32 + 0.5)
                    .filter(|x| (left..left + width).contains(x));
                for x in covered {
                    let along = (x - left) / SCALE;
                    let within = if mirrored { 32.0 - along } else { along };
                    let texel = (32.0 + within + nudge).floor();
                    assert!((32.0..64.0).contains(&texel), "{left} {mirrored} {texel}");
                }
            }
        }
        assert!(nearest_nudge(vec2(0.0, -8.0)) < 0.0);
        assert!(nearest_nudge(vec2(0.0, 8.0)) > 0.0);
    }

    #[test]
    fn blend_weights_scale_color_and_alpha_apart() {
        let blend = BlendMode::AlphaSrcDst {
            src: BlendWeight::from_u8(51),
            dst: BlendWeight::from_u8(204),
        };
        let terms = ColorTerms::new(Color::WHITE, ColorTransform::identity(), blend);
        assert_close(shade(terms, [1.0, 0.5, 0.0, 1.0]), [0.2, 0.1, 0.0, 0.2]);
    }

    fn surface() -> Surface {
        // 100x50 logical on 400x200: four pixels each way.
        Surface::new(
            ViewportConfig::letterbox(uvec2(100, 50)).fit_to_physical_output(uvec2(400, 200)),
        )
    }

    fn quad(x: f32, y: f32, size: f32, w: [f32; 2]) -> [Point; 4] {
        [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)].map(|(u, v)| Point {
            position: vec2(x + u * size, y + v * size),
            w: if u == 0.0 { w[0] } else { w[1] },
            uv: [u, v],
            color: ColorTerms::PLAIN,
        })
    }

    fn clipped(x: i32, y: i32, width: u32, height: u32) -> RenderPrimitiveState {
        RenderPrimitiveState {
            clip: Some(RenderClipRect {
                x,
                y,
                width,
                height,
            }),
            ..Default::default()
        }
    }

    fn pixels(triangles: &Triangles) -> Vec<[f32; 2]> {
        triangles
            .vertices
            .iter()
            .map(|v| {
                let w = v.position[3];
                [
                    (v.position[0] / w + 1.0) * 200.0,
                    (1.0 - v.position[1] / w) * 100.0,
                ]
            })
            .collect()
    }

    #[test]
    fn a_draw_inside_its_clip_keeps_its_corners() {
        let mut triangles = Triangles::default();
        triangles.push(
            &surface(),
            clipped(0, 0, 100, 50),
            quad(10.0, 5.0, 20.0, [1.0; 2]).into_iter(),
            &QUAD_INDICES,
        );
        assert_eq!(triangles.vertices.len(), 4);
        assert_eq!(triangles.indices, [0, 1, 2, 2, 1, 3]);
        let corners = pixels(&triangles);
        assert!((corners[0][0] - 40.0).abs() < 1e-3 && (corners[0][1] - 20.0).abs() < 1e-3);
        assert!((corners[3][0] - 120.0).abs() < 1e-3 && (corners[3][1] - 100.0).abs() < 1e-3);
    }

    #[test]
    fn a_cut_stays_in_the_clip_and_keeps_the_mapping() {
        let mut triangles = Triangles::default();
        triangles.push(
            &surface(),
            clipped(15, 0, 10, 10),
            quad(10.0, 5.0, 20.0, [1.0; 2]).into_iter(),
            &QUAD_INDICES,
        );
        assert!(!triangles.indices.is_empty());
        for (at, vertex) in pixels(&triangles).iter().zip(&triangles.vertices) {
            assert!((59.99..=100.01).contains(&at[0]) && (19.99..=40.01).contains(&at[1]));
            assert!((vertex.uv[0] - (at[0] - 40.0) / 80.0).abs() < 1e-4);
            assert!((vertex.uv[1] - (at[1] - 20.0) / 80.0).abs() < 1e-4);
        }
    }

    /// Halfway across the screen a surface twice as far on its right shows a
    /// third of its texture, not half.
    #[test]
    fn a_cut_in_perspective_interpolates_in_depth() {
        let mut triangles = Triangles::default();
        triangles.push(
            &surface(),
            clipped(0, 0, 50, 50),
            quad(40.0, 10.0, 20.0, [2.0, 1.0]).into_iter(),
            &QUAD_INDICES,
        );
        let edge = pixels(&triangles)
            .into_iter()
            .zip(&triangles.vertices)
            .filter(|(at, _)| (at[0] - 200.0).abs() < 1e-2)
            .map(|(_, vertex)| vertex.uv[0])
            .collect::<Vec<_>>();
        assert!(!edge.is_empty());
        // u/w and 1/w are linear on screen: (1/2)/(1/2 + 1) with w the
        // weight the position was multiplied by.
        let expected = 2.0 / 3.0;
        assert!(edge.iter().all(|u| (u - expected).abs() < 1e-3), "{edge:?}");
    }

    /// More triangles than one draw can address, whole and cut: none is lost
    /// and every index stays inside its block.
    #[test]
    fn a_large_mesh_goes_on_in_another_block() {
        const SIDE: u32 = 250;
        let points = || {
            (0..=SIDE).flat_map(|y| {
                (0..=SIDE).map(move |x| Point {
                    position: vec2(x as f32, y as f32) * 0.2,
                    w: 1.0,
                    uv: [0.0; 2],
                    color: ColorTerms::PLAIN,
                })
            })
        };
        let indices: Vec<u32> = (0..SIDE * SIDE)
            .flat_map(|cell| {
                let corner = cell / SIDE * (SIDE + 1) + cell % SIDE;
                QUAD_INDICES.map(|at| corner + (at & 1) + (at >> 1) * (SIDE + 1))
            })
            .collect();
        for clip in [clipped(0, 0, 100, 50), clipped(10, 0, 90, 50)] {
            let mut triangles = Triangles::default();
            triangles.push(&surface(), clip, points(), &indices);
            let area = |corner: [[f32; 2]; 3]| {
                let [a, b, c] = corner;
                ((b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1])).abs() / 2.0
            };
            let at = pixels(&triangles);
            let (mut covered, mut seen) = (0.0, 0);
            for (block, run) in triangles.runs(0..triangles.indices.len()) {
                assert_eq!(run.start, seen);
                seen = run.end;
                for triangle in triangles.indices[run].as_chunks::<3>().0 {
                    assert!(triangle.iter().all(|i| (*i as usize) < MAX_DRAW_VERTICES));
                    covered += area(triangle.map(|i| at[block + i as usize]));
                }
            }
            assert_eq!(seen, triangles.indices.len());
            // 50x50 logical, four pixels each way, less what the clip cuts.
            let expected = 200.0 * (50.0 - clip.clip.unwrap().x as f32) * 4.0;
            assert!((covered - expected).abs() < 40.0, "{covered} of {expected}");
        }
    }

    #[test]
    fn a_draw_outside_its_clip_or_with_an_empty_one_adds_nothing() {
        let mut triangles = Triangles::default();
        for state in [clipped(60, 0, 10, 10), clipped(12, 6, 0, 4)] {
            triangles.push(
                &surface(),
                state,
                quad(10.0, 5.0, 20.0, [1.0; 2]).into_iter(),
                &QUAD_INDICES,
            );
        }
        assert!(triangles.vertices.is_empty() && triangles.indices.is_empty());
    }
}
