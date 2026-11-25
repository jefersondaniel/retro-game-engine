//! The frame's meshes: setting each up as triangles, and drawing a triangle's
//! part of a band.
//!
//! `Meshes::add` does what happens once a mesh a frame. Its vertices are
//! placed on the frame once, whatever the number of triangles that share
//! them; each triangle that covers a pixel becomes a `Part`, with an `Item`
//! in the frame's draw order, so a mesh's triangles are drawn where the mesh
//! is and in the order its indices give. What a mesh's parts share (its
//! texture, where it samples it, how its colours are made) is kept once.
//!
//! `Meshes::draw` draws the part of one triangle that falls in a band. A run
//! of pixels along one texture row, which is every run of an upright or
//! mirrored mesh, goes to the loops quads use, read where the texels lie or
//! stepped along them; a run that leaves a repeating texture at its side is
//! cut there and each piece drawn that way. Only a run that crosses texture
//! rows, or is seen in perspective, has its texels gathered first.
//!
//! Colour is decided a triangle at a time. Three corners of one colour are a
//! quad's tint, and take every path a quad has, made palettes included.
//! Corners that differ are a colour a pixel, through the floating-point
//! stage: correct, and slow.
//!
//! What belongs elsewhere: which pixels a triangle covers and where their
//! texels are (`mesh.rs`), the paths and pixel loops (`draw.rs`, `span.rs`).

use std::sync::atomic::{AtomicBool, Ordering};

use engine_core::{Color, RenderMesh, RenderPrimitive, RenderTexture, TextureWrap};

use crate::bands::{Item, PART};
use crate::draw::{
    colour_kind, combine_of, path_of, Census, Drawn, Lines, Palettes, Path, Rows, TargetMap,
};
use crate::mesh::{make_a_rectangle, Corner, Plane, Run, Sampling, Triangle, Weighed};
use crate::shade::Shade;
use crate::source::{Fixed, Texels, FIXED_ONE, FIXED_SHIFT};
use crate::span::{self, Combine, Palette};

/// A repeat narrower than this many steps is sampled a pixel at a time: its
/// pieces would be too short to be worth finding.
const SHORTEST_PIECE: Fixed = 8;

/// What the parts of one mesh share.
struct Shared {
    /// Which of the frame's drawn primitives the mesh is.
    primitive: u32,
    sampling: Sampling,
    /// Whether a run of its pixels was drawn this frame, by any thread: a
    /// triangle can have rows to look at and no pixel centre in them.
    drawn: AtomicBool,
}

/// How a part's colours are made, and where its pixels are counted.
#[derive(Clone, Copy)]
struct Look {
    path: Path,
    colour: u8,
}

/// One triangle of a mesh.
struct Part {
    triangle: Triangle,
    /// Indices into `Meshes::shared`, `looks` and, for a triangle whose
    /// corners differ in colour, `colours`.
    shared: u32,
    look: u32,
    colours: u32,
}

/// The meshes of one frame. The storage is reused from frame to frame.
#[derive(Default)]
pub(crate) struct Meshes {
    /// The vertices of the mesh being added, placed on the frame.
    corners: Vec<Option<Corner>>,
    shared: Vec<Shared>,
    parts: Vec<Part>,
    looks: Vec<Look>,
    colours: Vec<[Plane; 4]>,
    /// What the few triangles that are worked out from their corners need
    /// (`mesh::Weighed`).
    weighed: Vec<Weighed>,
}

impl Meshes {
    pub(crate) fn clear(&mut self) {
        self.shared.clear();
        self.parts.clear();
        self.looks.clear();
        self.colours.clear();
        self.weighed.clear();
    }

    /// Which of the frame's meshes a part belongs to, counted from 0, and
    /// which drawn primitive that is.
    pub(crate) fn mesh_of(&self, part: u32) -> u32 {
        self.parts[part as usize].shared
    }

    pub(crate) fn primitive_of(&self, part: u32) -> u32 {
        self.shared[self.mesh_of(part) as usize].primitive
    }

    /// How many meshes had a run of pixels drawn, once the frame is.
    pub(crate) fn drawn(&self) -> u32 {
        let drawn = |shared: &&Shared| shared.drawn.load(Ordering::Relaxed);
        self.shared.iter().filter(drawn).count() as u32
    }

    /// How many of the frame's triangles are worked out from their corners.
    pub(crate) fn worked_from_corners(&self) -> u32 {
        self.weighed.len() as u32
    }

    /// Add what draws `mesh`: an item in `order` for each triangle that
    /// covers a pixel. Nothing when the mesh draws nothing: clipped away, or
    /// naming a part of its texture the texture does not have.
    ///
    /// The texels a mesh shows are found as the GL hosts' shader finds them.
    /// A mesh that repeats is handed a texture of its own, and wraps within
    /// the part of it one repeat covers (`RenderMesh::repeat_rect`); any
    /// other draws from its part of a texture it may share
    /// (`RenderMesh::uv_rect`).
    ///
    /// One difference from those hosts, on purpose: a coordinate at the very
    /// end of a mesh's part of an atlas (`u` exactly 1) shows the part's
    /// last texel here, as a quad's does, where a GPU's nearest sampling
    /// shows the first texel of whatever image lies beside it. The core
    /// never hands over coordinates past the part (a mesh whose UVs leave
    /// 0 to 1 gets a texture of its own), so this is the one place the two
    /// can differ, and showing a neighbour is not something to copy.
    pub(crate) fn add(
        &mut self,
        primitive: u32,
        mesh: &RenderMesh,
        map: &TargetMap,
        palettes: &mut Palettes,
        fingerprinted: bool,
        order: &mut Vec<Item>,
    ) {
        let Some(texels) = Texels::of(&mesh.texture) else {
            return;
        };
        let repeats = mesh.wrap.repeats();
        let part = match repeats {
            true => mesh.repeat_rect,
            false => mesh.uv_rect,
        };
        let axes = (
            mesh.wrap.horizontal == TextureWrap::Repeat,
            mesh.wrap.vertical == TextureWrap::Repeat,
        );
        let part = (part.x, part.y, part.width, part.height);
        let Some(sampling) = Sampling::new(part, texels.size(), axes) else {
            return;
        };
        let clip = map.clip(mesh.state.clip);
        if clip.is_empty() {
            return;
        }

        // Every vertex once, and the frame pixels they span, which is at
        // least what the mesh draws.
        let (width, height) = (sampling.width as f64, sampling.height as f64);
        let (mut low, mut high) = ((f64::MAX, f64::MAX), (f64::MIN, f64::MIN));
        self.corners.clear();
        self.corners
            .extend(mesh.geometry.vertices().iter().map(|vertex| {
                let at = map.point(mesh.transform.transform_point(vertex.position));
                low = (low.0.min(at.0), low.1.min(at.1));
                high = (high.0.max(at.0), high.1.max(at.1));
                let uv = match repeats {
                    true => mesh.uv_rect.map(vertex.uv),
                    false => vertex.uv,
                };
                let colour = vertex.color.modulate(mesh.color_mod);
                Corner::new(
                    at,
                    (uv.x as f64 * width, uv.y as f64 * height),
                    vertex.w as f64,
                    [colour.r, colour.g, colour.b, colour.a],
                )
            }));
        let side = |low: f64, high: f64, from: i32, to: i32| {
            (high.min(to as f64) - low.max(from as f64)).max(0.0)
        };
        let pixels =
            (side(low.0, high.0, clip.x0, clip.x1) * side(low.1, high.1, clip.y0, clip.y1)) as i64;

        let Self {
            corners,
            shared,
            parts,
            looks,
            colours,
            weighed,
        } = self;
        let (blend, alpha) = (mesh.state.blend, mesh.texture.alpha_mode());
        let fingerprint = match fingerprinted {
            true => crate::fingerprint::of_mesh(mesh),
            false => 0,
        };
        // The look of the last triangle of one colour, which the next
        // usually shares, and the one look of those whose corners differ.
        let mut plain: Option<([f32; 4], u32)> = None;
        let mut varying = None;
        let first_part = parts.len();
        let all = mesh.geometry.indices();
        let three = |number: usize| {
            let indices = all.get(number * 3..number * 3 + 3)?;
            let corner = |index: u32| corners.get(index as usize).and_then(Option::as_ref);
            Some([
                corner(indices[0])?,
                corner(indices[1])?,
                corner(indices[2])?,
            ])
        };
        let mut number = 0;
        while number * 3 < all.len() {
            let this = number;
            number += 1;
            let Some([a, b, c]) = three(this) else {
                continue;
            };
            let coloured = a.colour != b.colour || b.colour != c.colour;
            // With the triangle after it, an upright rectangle, as the two
            // halves of a quad are: drawn as one, with no diagonal to test
            // and one run of pixels a row.
            let boxed = three(number).is_some_and(|next| make_a_rectangle([a, b, c], next));
            number += boxed as usize;
            let Some((triangle, planes)) =
                Triangle::new([a, b, c], clip, &sampling, coloured, boxed, weighed)
            else {
                continue;
            };
            let number = this;
            // Counted by how the colour is made, whatever palette loop
            // then draws it.
            let mut add = |path: Path, made_as: Path| {
                looks.push(Look {
                    path,
                    colour: colour_kind(made_as),
                });
                looks.len() as u32 - 1
            };
            let look = match (coloured, plain) {
                (true, _) => *varying.get_or_insert_with(|| {
                    let white = Shade::new(Color::WHITE, mesh.color_transform, alpha, blend);
                    let path = Path::Varying(white, combine_of(blend));
                    add(path, path)
                }),
                (false, Some((colour, look))) if colour == a.colour => look,
                (false, _) => {
                    let [r, g, b, a_] = a.colour;
                    let path =
                        path_of(Color::rgba(r, g, b, a_), mesh.color_transform, blend, alpha);
                    // An indexed texture draws through a palette where it can.
                    let indexed = match &mesh.texture {
                        RenderTexture::Indexed {
                            palette: page,
                            palette_row,
                            ..
                        } => texels.palette().and_then(|palette| {
                            let from = (page.id, page.revision, *palette_row);
                            palettes.through(path, palette, from, pixels)
                        }),
                        _ => None,
                    };
                    let look = add(indexed.unwrap_or(path), path);
                    plain = Some((a.colour, look));
                    look
                }
            };
            let tints = match planes {
                Some(planes) => {
                    colours.push(planes);
                    colours.len() as u32 - 1
                }
                None => u32::MAX,
            };
            order.push(Item {
                what: PART | parts.len() as u32,
                rows: triangle.rows(),
                fingerprint: match fingerprinted {
                    true => crate::fingerprint::of_part(fingerprint, number),
                    false => 0,
                },
            });
            parts.push(Part {
                triangle,
                shared: shared.len() as u32,
                look,
                colours: tints,
            });
        }
        if parts.len() > first_part {
            shared.push(Shared {
                primitive,
                sampling,
                drawn: AtomicBool::new(false),
            });
        }
    }

    /// Draw what part `part` covers of `rows`. `primitive` is the mesh it
    /// was made from, `palettes` the frame's made palettes, and `lines` the
    /// calling thread's scratch rows.
    pub(crate) fn draw(
        &self,
        part: u32,
        primitive: &RenderPrimitive,
        rows: &mut Rows<'_>,
        palettes: &Palettes,
        lines: &mut Lines,
        drawn: &mut Drawn,
    ) {
        let (Some(part), RenderPrimitive::Mesh(mesh)) = (self.parts.get(part as usize), primitive)
        else {
            return;
        };
        // `add` saw this texture and checked the sampled part against it.
        let Some(texels) = Texels::of(&mesh.texture) else {
            return;
        };
        let look = self.looks[part.look as usize];
        let made = |made: Option<u32>| match made {
            Some(made) => palettes.get(made),
            None => texels.palette(),
        };
        // The palette loops are for indexed texels alone.
        let lookup = match look.path {
            Path::IndexedOpaque => made(None).map(|palette| (Lookup::Opaque, palette)),
            Path::IndexedOver(index) => made(index).map(|palette| (Lookup::Over, palette)),
            Path::IndexedBlended(index) => made(index).map(|palette| (Lookup::Blended, palette)),
            Path::IndexedOverPremultiplied(index) => {
                made(Some(index)).map(|palette| (Lookup::OverPremultiplied, palette))
            }
            Path::IndexedCombined(index, combine) => {
                made(Some(index)).map(|palette| (Lookup::Combined(combine), palette))
            }
            _ => None,
        };
        let Drawn {
            spans,
            pixels,
            census,
        } = drawn;
        let mut reader = Reader {
            texels,
            sampling: self.shared[part.shared as usize].sampling,
            path: look.path,
            lookup,
            colour: look.colour,
            triangle: &part.triangle,
            planes: self.colours.get(part.colours as usize),
            weighed: &self.weighed,
            lines,
            census,
        };
        let before = *spans;
        part.triangle.spans(rows.range(), |x, y, count| {
            *spans += 1;
            *pixels += count as u64;
            reader.run(rows.run(x, y, count), (x, y));
        });
        // Read first: most parts find it set, and a store would take the
        // line from the other thread.
        let drawn = &self.shared[part.shared as usize].drawn;
        if *spans != before && !drawn.load(Ordering::Relaxed) {
            drawn.store(true, Ordering::Relaxed);
        }
    }
}

/// What a palette loop does with the colour an index looks up.
#[derive(Clone, Copy)]
enum Lookup {
    /// Stores it: every colour is opaque.
    Opaque,
    /// Blends a straight-alpha colour over the frame, in the one loop.
    Over,
    /// The same for a premultiplied colour.
    OverPremultiplied,
    /// Looks a row up, then blends it with the vector loop.
    Blended,
    /// Looks a row up, then combines it.
    Combined(Combine),
}

/// Where the census counts a run: the `Census::READS` it was read by.
mod read {
    pub(super) const IN_PLACE: u8 = 0;
    pub(super) const MIRRORED: u8 = 1;
    pub(super) const FETCHED: u8 = 2;
    pub(super) const INDEXED: u8 = 3;
    pub(super) const INDEXED_ENLARGED: u8 = 4;
    pub(super) const INDEXED_REDUCED: u8 = 5;
    pub(super) const INDEXED_GATHERED: u8 = 6;
}

/// One triangle's way from texels to the frame, a run of pixels at a time.
struct Reader<'a> {
    texels: Texels<'a>,
    sampling: Sampling,
    path: Path,
    /// The palette loop and palette, for an indexed texture drawn through
    /// one; otherwise texels are read as four bytes and `path` applied.
    lookup: Option<(Lookup, &'a Palette)>,
    colour: u8,
    triangle: &'a Triangle,
    planes: Option<&'a [Plane; 4]>,
    weighed: &'a [Weighed],
    lines: &'a mut Lines,
    census: &'a mut Census,
}

impl Reader<'_> {
    fn count(&mut self, read: u8, pixels: usize) {
        self.census
            .count(self.colour * Census::READS.len() as u8 + read, pixels);
    }

    /// Draw the run of pixels `target`, whose first is frame pixel `at`.
    fn run(&mut self, target: &mut [u8], at: (i32, i32)) {
        let count = target.len() / 4;
        if count == 0 {
            return;
        }
        match self.triangle.run(at.0, at.1) {
            Run::Stepped { at: texel, step } => self.stepped(target, texel, step, at),
            Run::Each => {
                let (sampling, width) = (self.sampling, self.texels.size().0 as usize);
                let place = |column: usize, row: usize| {
                    (sampling.y as usize + row) * width + sampling.x as usize + column
                };
                let (triangle, texels) = (self.triangle, self.texels);
                let span = (at.0, at.1, count);
                match self.lookup {
                    Some(_) => {
                        let picked = &mut self.lines.indices[..count];
                        triangle.each_texel(&sampling, self.weighed, span, |pixel, column, row| {
                            picked[pixel] = texels.index(place(column, row));
                        });
                    }
                    None => {
                        let (row, _) = self.lines.texels[..count * 4].as_chunks_mut::<4>();
                        triangle.each_texel(
                            &sampling,
                            self.weighed,
                            span,
                            |pixel, column, line| {
                                row[pixel] = texels.texel(place(column, line));
                            },
                        );
                    }
                }
                self.finish(target, at);
            }
        }
    }

    /// A run whose texels are a fixed step apart, the first at `(u, v)` of
    /// the sampled part.
    fn stepped(
        &mut self,
        target: &mut [u8],
        (u, v): (Fixed, Fixed),
        step: (Fixed, Fixed),
        at: (i32, i32),
    ) {
        let count = target.len() / 4;
        let sampling = self.sampling;
        let (limit_u, limit_v) = sampling.limits();
        // Where the run starts: a repeating coordinate inside the part, and
        // one that stays where it is at the edge it is beyond.
        let settle = |value: Fixed, step: Fixed, limit: Fixed, repeats: bool| {
            if (0..limit).contains(&value) {
                value
            } else if repeats {
                value.rem_euclid(limit)
            } else if step == 0 {
                value.clamp(0, limit - 1)
            } else {
                value
            }
        };
        let u = settle(u, step.0, limit_u, sampling.repeats.0);
        let v = settle(v, step.1, limit_v, sampling.repeats.1);
        // A coordinate moves steadily, so a run whose ends are in the part
        // is in it throughout.
        let reach = count as Fixed - 1;
        let stays = |from: Fixed, step: Fixed, limit: Fixed| {
            let last = from.wrapping_add(step.wrapping_mul(reach));
            (0..limit).contains(&from) && (0..limit).contains(&last)
        };
        let origin = |texels: u32| (texels as Fixed) << FIXED_SHIFT;
        let (left, top) = (origin(sampling.x), origin(sampling.y));
        let one_row = step.1 == 0 && (0..limit_v).contains(&v);
        let across = stays(u, step.0, limit_u);
        if one_row && across {
            return self.row(target, (u + left, v + top), step.0, at);
        }
        let long_pieces = step.0.unsigned_abs() <= (limit_u / SHORTEST_PIECE) as u64;
        if one_row && sampling.repeats.0 && step.0 != 0 && long_pieces {
            // Cut where the run leaves the part at a side, to come back at
            // the other.
            let (mut u, mut first) = (u, 0);
            while first < count {
                // Pixels until the coordinate leaves: at least one, and
                // bounded before it is narrowed (32 bits on ARMv7).
                let inside = match step.0 > 0 {
                    true => (limit_u - u + step.0 - 1) / step.0,
                    false => u / -step.0 + 1,
                };
                let piece = inside.clamp(1, (count - first) as Fixed) as usize;
                let pixels = &mut target[first * 4..(first + piece) * 4];
                self.row(
                    pixels,
                    (u + left, v + top),
                    step.0,
                    (at.0 + first as i32, at.1),
                );
                first += piece;
                // Less than a repeat past the side, by `SHORTEST_PIECE`.
                u += step.0 * piece as Fixed;
                if u >= limit_u {
                    u -= limit_u;
                } else if u < 0 {
                    u += limit_u;
                }
                if !(0..limit_u).contains(&u) {
                    u = u.rem_euclid(limit_u);
                }
            }
            return;
        }
        let Lines {
            texels: scratch,
            indices,
            ..
        } = &mut *self.lines;
        let texels = self.texels;
        if across && stays(v, step.1, limit_v) {
            // Inside, across texture rows: the loops quads fetch with.
            match self.lookup {
                Some(_) => texels.gather(&mut indices[..count], (u + left, v + top), step, None),
                None => texels.fetch(&mut scratch[..count * 4], u + left, v + top, step.0, step.1),
            }
            return self.finish(target, at);
        }
        // Anything else, a pixel at a time. A repeating coordinate is kept
        // inside the part, by a step of less than one repeat; one that stays
        // at the edge is free to leave and is brought back for each texel.
        let reduced = |step: Fixed, limit: Fixed, repeats: bool| match repeats {
            true => step.rem_euclid(limit),
            false => step,
        };
        let step = (
            reduced(step.0, limit_u, sampling.repeats.0),
            reduced(step.1, limit_v, sampling.repeats.1),
        );
        let moved = |value: Fixed, step: Fixed, limit: Fixed, repeats: bool| match repeats {
            true => {
                let next = value + step;
                next - if next >= limit { limit } else { 0 }
            }
            false => value.saturating_add(step),
        };
        let texel =
            |value: Fixed, limit: Fixed| (value.clamp(0, limit - 1) >> FIXED_SHIFT) as usize;
        let width = texels.size().0 as usize;
        let (mut u, mut v) = (u, v);
        let (colours, _) = scratch[..count * 4].as_chunks_mut::<4>();
        for pixel in 0..count {
            let place = (sampling.y as usize + texel(v, limit_v)) * width
                + sampling.x as usize
                + texel(u, limit_u);
            match self.lookup {
                Some(_) => indices[pixel] = texels.index(place),
                None => colours[pixel] = texels.texel(place),
            }
            u = moved(u, step.0, limit_u, sampling.repeats.0);
            v = moved(v, step.1, limit_v, sampling.repeats.1);
        }
        self.finish(target, at)
    }

    /// A run along one texture row, every texel of it in the texture: the
    /// first is the texture's fixed-point `(u, v)`, the step `du`. Read
    /// where the texels lie when the step allows, as a quad's rows are.
    fn row(&mut self, target: &mut [u8], (u, v): (Fixed, Fixed), du: Fixed, at: (i32, i32)) {
        let count = target.len() / 4;
        let texels = self.texels;
        let (column, line) = ((u >> FIXED_SHIFT) as usize, (v >> FIXED_SHIFT) as usize);
        let unit = du == FIXED_ONE;
        let mirrored = du == -FIXED_ONE;
        let enlarged = du.unsigned_abs() < FIXED_ONE as u64;
        // A mirrored row's texels in memory order start this far back.
        let back = (column + 1).saturating_sub(count);
        let Lines {
            texels: scratch,
            indices,
            runs,
        } = &mut *self.lines;
        let scratch = &mut scratch[..count * 4];
        if let Some((lookup, palette)) = self.lookup {
            let whole = || {
                let (width, _) = texels.size();
                texels.index_row(0, line, width as usize).unwrap_or(&[])
            };
            let read = if unit {
                let row = texels.index_row(column, line, count).unwrap_or(&[]);
                look_up(lookup, palette, target, row, scratch);
                read::INDEXED
            } else if enlarged {
                runs.prepare(u, du, count);
                let row = (whole(), column, du < 0);
                match lookup {
                    Lookup::Opaque => span::look_up_runs(target, row, palette, runs),
                    Lookup::Over => span::indexed_over_straight_runs(target, row, palette, runs),
                    Lookup::OverPremultiplied => {
                        span::indexed_over_premultiplied_runs(target, row, palette, runs)
                    }
                    Lookup::Blended => {
                        span::look_up_runs(scratch, row, palette, runs);
                        span::over_straight(target, scratch);
                    }
                    Lookup::Combined(combine) => {
                        span::look_up_runs(scratch, row, palette, runs);
                        span::combine_premultiplied(target, scratch, combine, false);
                    }
                }
                read::INDEXED_ENLARGED
            } else {
                match (lookup, mirrored) {
                    (Lookup::Over, true) => {
                        let row = texels.index_row(back, line, count).unwrap_or(&[]);
                        span::indexed_over_straight_reversed(target, row, palette);
                        read::INDEXED
                    }
                    (Lookup::OverPremultiplied, true) => {
                        let row = texels.index_row(back, line, count).unwrap_or(&[]);
                        span::indexed_over_premultiplied_reversed(target, row, palette);
                        read::INDEXED
                    }
                    (Lookup::Over, false) => {
                        span::indexed_over_straight_stepped(target, whole(), palette, (u, du));
                        read::INDEXED_REDUCED
                    }
                    (Lookup::OverPremultiplied, false) => {
                        let step = (u, du);
                        span::indexed_over_premultiplied_stepped(target, whole(), palette, step);
                        read::INDEXED_REDUCED
                    }
                    _ => {
                        let picked = &mut indices[..count];
                        texels.gather(picked, (u, v), (du, 0), None);
                        look_up(lookup, palette, target, picked, scratch);
                        read::INDEXED_GATHERED
                    }
                }
            };
            return self.count(read, count);
        }
        // Four bytes a texel. Those of an RGBA texture can be blended from
        // where they lie; an indexed texture's are looked up as fetched.
        let in_place = match (unit, mirrored) {
            (true, _) => texels.row(column, line, count),
            (_, true) if matches!(self.path, Path::StraightOver) => texels.row(back, line, count),
            _ => None,
        };
        let Some(row) = in_place else {
            texels.fetch(scratch, u, v, du, 0);
            return self.finish(target, at);
        };
        match self.path {
            Path::StraightOver if mirrored => span::over_straight_reversed(target, row),
            Path::StraightOver => span::over_straight(target, row),
            Path::TintedOver(tint) => span::over_straight_tinted(target, row, &tint.bytes),
            Path::Premultiplied(combine) => span::combine_premultiplied(target, row, combine, true),
            Path::Recoloured(stage, combine) => {
                span::recolour(scratch, row, &stage);
                span::combine_premultiplied(target, scratch, combine, false);
            }
            Path::Multiplied(by, combine) => {
                span::multiply_premultiplied(scratch, row, by);
                span::combine_premultiplied(target, scratch, combine, false);
            }
            // The stages that work on a row of their own.
            _ => {
                scratch.copy_from_slice(row);
                return self.finish(target, at);
            }
        }
        let read = match mirrored {
            true => read::MIRRORED,
            false => read::IN_PLACE,
        };
        self.count(read, count)
    }

    /// Colour and blend a run whose texels are in the scratch rows: its
    /// palette indices when it draws through a palette, its four-byte texels
    /// otherwise. `at` is the frame pixel of the first.
    fn finish(&mut self, target: &mut [u8], at: (i32, i32)) {
        let count = target.len() / 4;
        let Lines {
            texels: scratch,
            indices,
            ..
        } = &mut *self.lines;
        let row = &mut scratch[..count * 4];
        if let Some((lookup, palette)) = self.lookup {
            look_up(lookup, palette, target, &indices[..count], row);
            return self.count(read::INDEXED_GATHERED, count);
        }
        match self.path {
            Path::StraightOver => span::over_straight(target, row),
            Path::TintedOver(tint) => span::over_straight_tinted(target, row, &tint.bytes),
            Path::Premultiplied(combine) => span::combine_premultiplied(target, row, combine, true),
            Path::Recoloured(stage, combine) => {
                span::recolour_in_place(row, &stage);
                span::combine_premultiplied(target, row, combine, false);
            }
            Path::Multiplied(by, combine) => {
                span::multiply_premultiplied_in_place(row, by);
                span::combine_premultiplied(target, row, combine, false);
            }
            Path::Shaded(shade, combine) => {
                shade.apply(row);
                span::combine_premultiplied(target, row, combine, false);
            }
            Path::Varying(shade, combine) => {
                if let Some(planes) = self.planes {
                    shade.apply_each(row, &self.triangle.tints(planes, self.weighed, at));
                    span::combine_premultiplied(target, row, combine, false);
                }
            }
            // Drawn through `lookup`, above.
            Path::IndexedOpaque
            | Path::IndexedOver(_)
            | Path::IndexedBlended(_)
            | Path::IndexedOverPremultiplied(_)
            | Path::IndexedCombined(..) => {}
        }
        self.count(read::FETCHED, count)
    }
}

/// Draw `target` from the palette indices `picked`, which are in pixel
/// order; `scratch` is a row to look colours up into, as long as `target`.
fn look_up(
    lookup: Lookup,
    palette: &Palette,
    target: &mut [u8],
    picked: &[u8],
    scratch: &mut [u8],
) {
    match lookup {
        Lookup::Opaque => span::look_up(target, picked, palette),
        Lookup::Over => span::indexed_over_straight(target, picked, palette),
        Lookup::OverPremultiplied => span::indexed_over_premultiplied(target, picked, palette),
        Lookup::Blended => {
            span::look_up(scratch, picked, palette);
            span::over_straight(target, scratch);
        }
        Lookup::Combined(combine) => {
            span::look_up(scratch, picked, palette);
            span::combine_premultiplied(target, scratch, combine, false);
        }
    }
}
