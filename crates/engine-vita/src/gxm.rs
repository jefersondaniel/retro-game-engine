//! Drawing the engine's scene with GXM, the Vita's own graphics interface.
//!
//! `Renderer` takes the primitives `engine_core::host` extracts and draws
//! them with one shader pair (`crate::gxp`). It shares no code with
//! `engine-gl`: what the two have in common, the drawing order, clips, tints
//! and projection, is already settled in the core before either sees it.
//!
//! A frame:
//!
//! 1. Wait for the GPU to finish the frame before last, whose buffers are
//!    used again.
//! 2. Extract the primitives, bring their textures up to date, and turn
//!    them into vertices and batches. Draws next to each other that share a
//!    texture and a blend mode become one batch.
//! 3. Copy vertices, indices and palettes into the frame's buffer. Palettes
//!    travel with the frame: a palette is one kilobyte, games change them
//!    while the last frame is still being drawn, and this way none waits.
//! 4. One scene to the screen, or two when the core asks for an image
//!    (`ViewportConfig::offscreen_fit`): the image, then the image on the
//!    screen.
//!
//! The scene is drawn at the panel's own 960x544, so scaled sprites and text
//! are as sharp as the panel allows, unless the game asks for its logical
//! resolution.

mod context;
mod memory;
mod textures;

use std::collections::HashMap;
use std::ops::Range;

use anyhow::Result;
use engine_core::host::{
    extract_render_primitives_into, record_gpu_completion, record_gpu_submission, repeated_part,
    take_released_textures, take_repeat_request, RenderPrimitiveScratch, RendererOutputContext,
};
use engine_core::{
    BlendMode, ClearMode, Color, GpuCompletion, GpuSubmission, MeshWrap, PhysicalScissorRect,
    PresentFilter, RenderMesh, RenderPrimitive, RenderStats, RenderTexture, Renderer,
    RendererBackendCaps, TextureFilter, UVec2, Vec2,
};

use crate::geometry::{
    nearest_nudge, ColorTerms, Point, Surface, Triangles, Vertex, NEAREST_NUDGE, QUAD_INDICES,
};
use crate::sys;
use crate::texels::{self, Edit, EditKey, PALETTE_BYTES};
use context::{Blend, Gxm, Target, FRAMES_IN_FLIGHT};
use memory::{GpuMemory, Place};
use textures::{linear_texture, sampled, Region, Sampling, Textures, MAX_TEXTURE_SIZE};

pub(crate) const SCREEN: UVec2 = UVec2::new(sys::SCREEN_WIDTH, sys::SCREEN_HEIGHT);

/// Side of the plain white texture that solid colours are drawn from.
const WHITE_SIDE: u32 = 8;
/// First size of a frame's buffer; it grows to what frames need.
const FRAME_BUFFER_BYTES: usize = 512 * 1024;
/// The one GXM context there is, in reports to the engine.
const GPU_CONTEXT: u64 = 1;

/// Consecutive draws the GPU takes in one call.
struct Batch {
    texture: sys::Texture,
    /// Offset of the palette in the frame's palettes.
    palette: Option<usize>,
    blend: Blend,
    /// The vertex that index 0 means.
    block: usize,
    indices: Range<usize>,
}

/// A frame as it is put together on the CPU.
#[derive(Default)]
struct Frame {
    triangles: Triangles,
    batches: Vec<Batch>,
    palettes: Vec<u8>,
    /// Where each palette used is in `palettes`: page, row, edit.
    palette_at: HashMap<(u64, u32, Option<EditKey>), usize>,
}

impl Frame {
    fn clear(&mut self) {
        self.triangles.clear();
        self.batches.clear();
        self.palettes.clear();
        self.palette_at.clear();
    }

    /// Put the indices from `start` on in a batch, the last one if it draws
    /// the same way and is among `scene`'s.
    fn batch(
        &mut self,
        scene: usize,
        start: usize,
        texture: sys::Texture,
        palette: Option<usize>,
        blend: Blend,
    ) {
        let indices = start..self.triangles.indices.len();
        for (block, indices) in self.triangles.runs(indices) {
            let in_scene = self.batches.len() > scene;
            if let Some(last) = self.batches.last_mut().filter(|_| in_scene) {
                if (last.texture, last.palette, last.blend, last.block)
                    == (texture, palette, blend, block)
                {
                    last.indices.end = indices.end;
                    continue;
                }
            }
            self.batches.push(Batch {
                texture,
                palette,
                blend,
                block,
                indices,
            });
        }
    }

    /// Where the palette `texture` is drawn with is in this frame's.
    fn palette(&mut self, texture: &RenderTexture, edit: Option<Edit>) -> Option<usize> {
        let RenderTexture::Indexed {
            palette,
            palette_row,
            ..
        } = texture
        else {
            return None;
        };
        let key = (palette.id, *palette_row, edit.map(Edit::key));
        Some(*self.palette_at.entry(key).or_insert_with(|| {
            let at = self.palettes.len();
            self.palettes.resize(at + PALETTE_BYTES, 0);
            let row = *palette_row as usize * PALETTE_BYTES;
            texels::convert(
                &palette.pixels[row..row + PALETTE_BYTES],
                &mut self.palettes[at..],
                texture.alpha_mode(),
                edit,
            );
            at
        }))
    }
}

/// The image the scene is drawn into when it does not go straight to the
/// screen.
struct Image {
    target: Target,
    texture: sys::Texture,
    /// It holds a frame.
    drawn: bool,
}

pub(crate) struct GxmRenderer {
    // Before the context: they go once its drop has waited for the GPU, and
    // fields are dropped in order, so `drop` below waits first.
    textures: Textures,
    image: Option<Image>,
    buffers: [GpuMemory; FRAMES_IN_FLIGHT],
    white: sys::Texture,
    _white_memory: GpuMemory,
    gxm: Gxm,
    frame: Frame,
    scratch: RenderPrimitiveScratch,
    released: Vec<u64>,
    /// What the last frame drew from.
    drawn: Vec<u64>,
    /// Counts from `FRAMES_IN_FLIGHT`, so that waiting for the frame that
    /// many back is always meaningful.
    number: u32,
}

impl Drop for GxmRenderer {
    fn drop(&mut self) {
        self.gxm.wait_idle();
    }
}

fn blend_of(mode: BlendMode) -> Blend {
    match mode {
        BlendMode::None => Blend::Replace,
        // The weights are in the colours (`ColorTerms`).
        BlendMode::Alpha | BlendMode::AlphaSrcDst { .. } => Blend::Over,
        BlendMode::Add => Blend::Add,
        BlendMode::Subtract => Blend::Subtract,
        BlendMode::Multiply => Blend::Multiply,
    }
}

fn filter_of(texture: &RenderTexture) -> TextureFilter {
    match texture {
        RenderTexture::Image { filter, .. }
        | RenderTexture::GlyphAtlas { filter, .. }
        | RenderTexture::BitmapFontPage { filter, .. } => *filter,
        RenderTexture::Indexed { .. } => TextureFilter::Nearest,
    }
}

fn whole(size: UVec2) -> PhysicalScissorRect {
    PhysicalScissorRect {
        x: 0,
        y: 0,
        width: size.x,
        height: size.y,
    }
}

impl GxmRenderer {
    pub(crate) fn new() -> Result<Self> {
        let gxm = Gxm::new()?;
        let mut white_memory = GpuMemory::new(Place::Main, (WHITE_SIDE * WHITE_SIDE * 4) as usize)?;
        white_memory.bytes_mut().fill(u8::MAX);
        let white = linear_texture(
            &white_memory,
            sys::TEXTURE_FORMAT_RGBA8,
            UVec2::splat(WHITE_SIDE),
        )?;
        let buffer = || GpuMemory::new(Place::Main, FRAME_BUFFER_BYTES);
        Ok(Self {
            textures: Textures::default(),
            image: None,
            buffers: [buffer()?, buffer()?],
            white,
            _white_memory: white_memory,
            gxm,
            frame: Frame::default(),
            scratch: RenderPrimitiveScratch::new(),
            released: Vec::new(),
            drawn: Vec::new(),
            number: FRAMES_IN_FLIGHT as u32,
        })
    }

    pub(crate) fn backend_caps() -> RendererBackendCaps {
        RendererBackendCaps {
            max_texture_size: UVec2::splat(MAX_TEXTURE_SIZE),
            max_logical_viewport_size: UVec2::splat(MAX_TEXTURE_SIZE),
            uploads_textures: true,
            grey_textures: false,
        }
    }

    /// Tell the engine which frames the GPU has drawn, without waiting. Called before
    /// the game's frame, so what is added in it goes on pages the GPU is done with
    /// (ADR 0071).
    pub(crate) fn report_drawn(&self, renderer: &mut Renderer) {
        let completion = GpuCompletion {
            context: GPU_CONTEXT,
            finished_through: self.gxm.drawn_through().into(),
        };
        record_gpu_completion(renderer, completion);
    }

    /// Draw a frame and queue it for the screen, waiting while the screen is
    /// behind.
    pub(crate) fn render(&mut self, renderer: &mut Renderer) -> Result<RenderStats> {
        // Taken every render, honoured or not.
        let repeat = take_repeat_request(renderer);
        let number = self.number;
        if number >= 2 * FRAMES_IN_FLIGHT as u32 {
            self.gxm.wait_for(number - FRAMES_IN_FLIGHT as u32)?;
        }
        take_released_textures(renderer, &mut self.released);
        self.textures.release(&self.released);
        self.released.clear();
        self.textures.collect(number, renderer.texture_budget());
        self.frame.clear();

        let viewport = renderer.viewport();
        let screen_fit = viewport.fit_to_physical_output(SCREEN);
        let image_fit = viewport.offscreen_fit(
            renderer.render_resolution(),
            renderer.required_frame_image(),
            SCREEN,
        );
        self.size_image(image_fit.map(|fit| fit.physical_output_size))?;
        let image_holds = self.image.as_ref().is_some_and(|image| image.drawn);

        let mut stats = RenderStats::default();
        let budget = renderer.texture_budget().upload_bytes_per_frame;
        // The scene, wherever it goes. An image that already shows it is
        // left as it is, and what was prewarmed has the whole upload budget: a
        // game may be repeating the frame until it is ready (ADR 0075).
        let fit = image_fit.unwrap_or(screen_fit);
        let scene_drawn = !(repeat && image_holds);
        if scene_drawn && (!image_holds || renderer.clear_mode() != ClearMode::Never) {
            self.fill(0, fit.physical_output_size, renderer.clear_color());
        }
        let context = RendererOutputContext::from_projection_fit(fit);
        extract_render_primitives_into(renderer, context, &mut self.scratch);
        stats.culled_items = self.scratch.culled_items();
        let scratch = std::mem::take(&mut self.scratch);
        let built = if scene_drawn {
            self.build(&scratch, &Surface::new(fit), number)
        } else {
            Ok(())
        };
        let result = built.and_then(|()| {
            stats.texture_bytes_over_upload_budget =
                self.textures.uploads.bytes.saturating_sub(budget);
            stats.deferred_texture_uploads =
                self.prewarm(renderer, scratch.prewarm(), number, budget)?;
            Ok(())
        });
        self.scratch = scratch;
        // Snapshots held longer would make the engine copy whole pages.
        self.scratch.clear();
        result?;
        let scene = 0..self.frame.batches.len();

        // The image on the screen, with the colour change it is shown with.
        let shown = scene.end;
        if let Some(image) = &self.image {
            let (filter, nudge) = match renderer.present_filter() {
                PresentFilter::Nearest => (
                    TextureFilter::Nearest,
                    NEAREST_NUDGE / image.target.size.as_vec2(),
                ),
                PresentFilter::Linear => (TextureFilter::Linear, Vec2::ZERO),
            };
            let texture = sampled(
                image.texture,
                Sampling {
                    filter,
                    wrap: MeshWrap::CLAMP_TO_EDGE,
                },
            )?;
            self.fill(shown, SCREEN, renderer.clear_color());
            let color = renderer.present_color();
            let (multiply, add) = (color.multiply_color(), color.add_color());
            let start = self.frame.triangles.indices.len();
            self.frame.triangles.push_rectangle(
                SCREEN,
                screen_fit.content_rect_physical(),
                nudge,
                ColorTerms {
                    multiply: [multiply.r, multiply.g, multiply.b, 1.0],
                    add: [add.r, add.g, add.b, 1.0],
                },
            );
            self.frame
                .batch(shown, start, texture, None, Blend::Replace);
        }

        self.submit(scene, scene_drawn)?;
        self.textures.drawn_in(number, &mut self.drawn);
        record_gpu_submission(
            renderer,
            &GpuSubmission {
                context: GPU_CONTEXT,
                serial: number.into(),
                textures: &self.drawn,
            },
        );
        self.gxm.show()?;
        self.number += 1;

        stats.batches = self.frame.batches.len() as u32;
        stats.draw_calls = stats.batches;
        stats.texture_uploads = self.textures.uploads.count;
        stats.uploaded_texture_bytes = self.textures.uploads.bytes;
        stats.resident_texture_bytes = self.textures.resident_bytes();
        stats.buffer_uploads = 1;
        stats.uploaded_vertex_bytes = size_of_val(&self.frame.triangles.vertices[..]) as u32;
        renderer.record_render(&stats);
        Ok(stats)
    }

    /// Have an image of `size`, or none.
    fn size_image(&mut self, size: Option<UVec2>) -> Result<()> {
        if self.image.as_ref().map(|image| image.target.size) == size {
            return Ok(());
        }
        if self.image.is_some() {
            self.gxm.wait_idle();
            self.image = None;
        }
        if let Some(size) = size {
            let target = Target::new(size)?;
            self.image = Some(Image {
                // Shown opaque, so what the present color adds is added in
                // full where the scene left alpha below 1.
                texture: linear_texture(&target.memory, sys::TEXTURE_FORMAT_RGBX8, size)?,
                target,
                drawn: false,
            });
        }
        Ok(())
    }

    /// Cover a surface with one colour. GXM has no clear: this is how it is
    /// done, and a tile-based GPU skips reading what is covered.
    fn fill(&mut self, scene: usize, size: UVec2, color: Color) {
        let start = self.frame.triangles.indices.len();
        self.frame.triangles.push_rectangle(
            size,
            whole(size),
            Vec2::ZERO,
            ColorTerms::solid(color),
        );
        self.frame
            .batch(scene, start, self.white, None, Blend::Replace);
    }

    /// Turn the frame's primitives into batches.
    fn build(
        &mut self,
        scratch: &RenderPrimitiveScratch,
        surface: &Surface,
        number: u32,
    ) -> Result<()> {
        for primitive in scratch.drawn() {
            let (texture, transform, state) = match primitive {
                RenderPrimitive::Quad(quad) => (&quad.texture, quad.color_transform, quad.state),
                RenderPrimitive::Mesh(mesh) => (&mesh.texture, mesh.color_transform, mesh.state),
            };
            let edit = match primitive {
                RenderPrimitive::Quad(quad) => Edit::of(transform, quad.color_mod.a),
                RenderPrimitive::Mesh(mesh) => Edit::of(transform, mesh_alpha(mesh)),
            };
            let size = texture_size(texture);
            let filter = filter_of(texture);
            let (wrap, part) = match primitive {
                RenderPrimitive::Mesh(mesh) if mesh.wrap != MeshWrap::CLAMP_TO_EDGE => {
                    (mesh.wrap, Some(Region::of(mesh.repeat_rect, size)))
                }
                // Edited texels are made anew at every step of a fade: only
                // the sprite's own, not its whole atlas. A smooth sprite also
                // samples the texel past its edges.
                RenderPrimitive::Quad(quad)
                    if edit.is_some() && !matches!(texture, RenderTexture::Indexed { .. }) =>
                {
                    let source = quad.source_rect;
                    let part = Region {
                        x: source.x,
                        y: source.y,
                        width: source.width,
                        height: source.height,
                    };
                    let border = match filter {
                        TextureFilter::Nearest => 0,
                        TextureFilter::Linear => 1,
                    };
                    (
                        MeshWrap::CLAMP_TO_EDGE,
                        Some(part.with_border(border, size)),
                    )
                }
                _ => (MeshWrap::CLAMP_TO_EDGE, None),
            };
            let sampling = Sampling { filter, wrap };
            let words = self
                .textures
                .resident(&self.gxm, number, texture, part, edit, sampling)?;
            let palette = self.frame.palette(texture, edit);

            let triangles = &mut self.frame.triangles;
            let start = triangles.indices.len();
            match primitive {
                RenderPrimitive::Quad(quad) => {
                    let source = quad.source_rect;
                    // Counted in the texture drawn from, a part or the whole.
                    let (x, y, size) = match part {
                        Some(part) => (
                            source.x - part.x,
                            source.y - part.y,
                            UVec2::new(part.width, part.height),
                        ),
                        None => (source.x, source.y, size),
                    };
                    let size = size.as_vec2();
                    let [origin, right, below, _] = quad.positions;
                    let nudge = match sampling.filter {
                        TextureFilter::Nearest => {
                            Vec2::new(nearest_nudge(right - origin), nearest_nudge(below - origin))
                        }
                        TextureFilter::Linear => Vec2::ZERO,
                    };
                    let u0 = (x as f32 + nudge.x) / size.x;
                    let v0 = (y as f32 + nudge.y) / size.y;
                    let u1 = ((x + source.width) as f32 + nudge.x) / size.x;
                    let v1 = ((y + source.height) as f32 + nudge.y) / size.y;
                    let color = ColorTerms::new(quad.color_mod, transform, state.blend);
                    let corners = [[u0, v0], [u1, v0], [u0, v1], [u1, v1]];
                    let points = quad.positions.into_iter().zip(corners);
                    triangles.push(
                        surface,
                        state,
                        points.map(|(position, uv)| Point {
                            position,
                            w: 1.0,
                            uv,
                            color,
                        }),
                        &QUAD_INDICES,
                    );
                }
                RenderPrimitive::Mesh(mesh) => {
                    // A repeating mesh counts repeats in its UVs, and the part
                    // it repeats is a whole texture here: they fit as they are.
                    triangles.push(
                        surface,
                        state,
                        mesh.vertices().map(|vertex| Point {
                            position: vertex.position,
                            w: vertex.w,
                            uv: vertex.uv.to_array(),
                            color: ColorTerms::new(vertex.color, transform, state.blend),
                        }),
                        mesh.indices(),
                    );
                }
            }
            self.frame
                .batch(0, start, words, palette, blend_of(state.blend));
        }
        Ok(())
    }

    /// Upload pictures the game asked to have ready, within what is left of
    /// the frame's budget. Returns how many wait for a later frame.
    fn prewarm(
        &mut self,
        renderer: &Renderer,
        primitives: &[RenderPrimitive],
        number: u32,
        budget: u64,
    ) -> Result<u32> {
        let mut deferred = 0;
        for primitive in primitives {
            let texture = match primitive {
                RenderPrimitive::Quad(quad) => &quad.texture,
                RenderPrimitive::Mesh(mesh) => &mesh.texture,
            };
            // A copy made for a repeating mesh is drawn from its inner part.
            let part = match texture {
                RenderTexture::Image { snapshot, .. } => repeated_part(renderer, snapshot.id)
                    .map(|part| Region::of(part, texture_size(texture))),
                _ => None,
            };
            // The first upload of a frame always goes, however large. Edited texels do
            // not count, or a long fade would put a large picture off until its end.
            let bytes = self.textures.upload_bytes(texture, part);
            let (all, edited) = (self.textures.uploads, self.textures.edited_uploads);
            let used = all.bytes - edited.bytes;
            if bytes > 0 && all.count > edited.count && used + bytes > budget {
                deferred += 1;
                continue;
            }
            let sampling = Sampling {
                filter: filter_of(texture),
                wrap: MeshWrap::CLAMP_TO_EDGE,
            };
            self.textures
                .resident(&self.gxm, number, texture, part, None, sampling)?;
        }
        Ok(deferred)
    }

    /// Hand the frame to the GPU. `scene` are the batches of the scene; the
    /// rest show the image.
    fn submit(&mut self, scene: Range<usize>, scene_drawn: bool) -> Result<()> {
        let vertices = as_bytes(&self.frame.triangles.vertices);
        let indices = as_bytes(&self.frame.triangles.indices);
        let palettes = &self.frame.palettes[..];
        // Palettes first: they need the coarsest alignment, 64 bytes, which
        // the start of a block has.
        let vertices_at = palettes.len();
        let indices_at = vertices_at + vertices.len();
        let bytes = indices_at + indices.len();
        let buffer = &mut self.buffers[self.number as usize % FRAMES_IN_FLIGHT];
        if buffer.size() < bytes {
            // The frame that used it is drawn: `render` waited for it.
            *buffer = GpuMemory::new(Place::Main, bytes.next_power_of_two())?;
        }
        let memory = buffer.bytes_mut();
        memory[..vertices_at].copy_from_slice(palettes);
        memory[vertices_at..indices_at].copy_from_slice(vertices);
        memory[indices_at..bytes].copy_from_slice(indices);

        let base: *const u8 = buffer.base().cast_const().cast();
        let draw = |batches: Range<usize>| -> Result<()> {
            for batch in &self.frame.batches[batches] {
                let mut texture = batch.texture;
                if let Some(at) = batch.palette {
                    // SAFETY: `at` is a palette's offset, copied above.
                    sys::check("sceGxmTextureSetPalette", unsafe {
                        sys::sceGxmTextureSetPalette(&mut texture, base.add(at).cast())
                    })?;
                }
                let vertex = vertices_at + batch.block * size_of::<Vertex>();
                let index = indices_at + batch.indices.start * size_of::<u16>();
                // SAFETY: both are inside the buffer, copied above.
                let (vertex, index) = unsafe { (base.add(vertex), base.add(index)) };
                self.gxm.draw(
                    batch.blend,
                    &texture,
                    vertex.cast(),
                    index.cast(),
                    batch.indices.len(),
                )?;
            }
            Ok(())
        };
        let rest = scene.end..self.frame.batches.len();
        // A scene is ended even when a draw in it failed: waiting for the GPU,
        // as leaving does, is not allowed inside one.
        let drawn = match &mut self.image {
            Some(image) => {
                if scene_drawn {
                    self.gxm.begin(Some(&image.target))?;
                    let drawn = draw(scene);
                    self.gxm.end(None)?;
                    drawn?;
                    image.drawn = true;
                }
                self.gxm.begin(None)?;
                draw(rest)
            }
            None => {
                self.gxm.begin(None)?;
                draw(scene)
            }
        };
        self.gxm.end(Some(self.number))?;
        drawn
    }
}

/// The tint alpha of a mesh's texels. Where vertices disagree, one above 1 is
/// taken as 1: the texels would need a different edit at every point.
fn mesh_alpha(mesh: &RenderMesh) -> f32 {
    let mut alphas = mesh.vertices().map(|vertex| vertex.color.a);
    let Some(first) = alphas.next().filter(|alpha| *alpha > 1.0) else {
        return 1.0;
    };
    if alphas.all(|alpha| alpha == first) {
        first
    } else {
        1.0
    }
}

fn texture_size(texture: &RenderTexture) -> UVec2 {
    match texture {
        RenderTexture::Image { snapshot, .. } => UVec2::new(snapshot.width, snapshot.height),
        RenderTexture::Indexed { indices, .. } => UVec2::new(indices.width, indices.height),
        RenderTexture::GlyphAtlas { page, .. } => UVec2::new(page.width, page.height),
        RenderTexture::BitmapFontPage { page, .. } => UVec2::new(page.width, page.height),
    }
}

/// Vertices or indices as the bytes the GPU reads.
fn as_bytes<T: Copy>(values: &[T]) -> &[u8] {
    // SAFETY: only `Vertex` and `u16` come here; neither has padding.
    unsafe { std::slice::from_raw_parts(values.as_ptr().cast(), size_of_val(values)) }
}
