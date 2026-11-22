//! What `LayerRunCache::build_frame` plans for a set of scenes, pinned bit
//! for bit: the vertices, indices, batches and buffer uploads of every frame,
//! hashed per scene. The hashes were taken from the planning as it was before
//! the layer run rebuild was reworked for speed, so any change to what a
//! scene draws, however small, fails here: a changed float, a vertex or batch
//! in another order, a batch split or merged differently.
//!
//! The scenes cover sprites (own images, atlas images, sprite regions),
//! flips, scale, origin, local transforms, rotation, meshes (clamped,
//! repeating, with `w`, from palette variants), bitmap and TrueType text,
//! layer and item clips in both spaces, culling, palette variants, color
//! transforms and layer colors, every blend mode, premultiplied and linearly
//! filtered images, hidden layers, interleaved layers, prewarm, and frames
//! that rebuild, reuse and rearrange runs.
//!
//! Rotations are by 2^-13 radians, whose sine every math library returns as
//! the angle and whose cosine as 1: what the platform's `sin_cos` returns for
//! larger angles may differ in its last bit, which would make the hashes
//! depend on where the test runs. Everything else is plain IEEE arithmetic.

use engine_core::host::{begin_render_frame, RenderRun, RendererOutputContext, RuntimeBuilder};
use engine_core::{
    uvec2, vec2, Atlas, BitmapFontData, BitmapFontMetrics, BitmapFontPageData, BitmapFontPageId,
    BitmapGlyph, BitmapGlyphRect, BlendMode, ClipRect, Color, ColorTransform, ImageData,
    IndexedImageData, ItemClip, ItemId, LayerClip, LayerColor, LayerConfig, LayerId, MaskPolicy,
    MeshGeometry, MeshInit, MeshMutation, MeshSource, MeshVertex, MeshWrap, Palette, Renderer,
    RendererConfig, SpriteInit, SpriteMutation, SpriteRegionRect, SpriteSource, TextInit,
    TextOptions, TextSnap, TextureFilter, TextureWrap, Transform2D, TtfFontData, ViewportConfig,
};

use std::collections::HashMap;

use super::*;
use crate::{
    BatchTextureKey, DrawableFrameIndex, GlCapabilities, GlClearColor, GlLimits, SubmissionPlanner,
    SubmissionScratch, TextureResidencyPolicy, TextureResidencyScratch,
};

/// A rotation whose sine and cosine every math library computes exactly
/// (see the module comment).
const SMALL_ROTATION: f32 = 1.0 / 8192.0;
const FRAMES: u64 = 5;
const VIEW_WIDTH: u32 = 160;
const VIEW_HEIGHT: u32 = 120;

/// FNV-1a, 64-bit: stable across platforms and Rust versions, unlike the
/// standard library's hasher. Texture ids come from a counter every
/// renderer of the process shares, so they are hashed as the order in which
/// the scene first drew them.
struct Fnv {
    state: u64,
    texture_ordinals: HashMap<u64, u64>,
}

impl Fnv {
    const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIME: u64 = 0x0000_0100_0000_01b3;

    fn new() -> Self {
        Self {
            state: Self::OFFSET,
            texture_ordinals: HashMap::new(),
        }
    }

    fn texture(&mut self, id: u64) {
        let next = self.texture_ordinals.len() as u64;
        let ordinal = *self.texture_ordinals.entry(id).or_insert(next);
        self.number(ordinal);
    }

    fn texture_key(&mut self, key: &BatchTextureKey) {
        match *key {
            BatchTextureKey::Image { id, revision } => {
                self.number(0);
                self.texture(id);
                self.number(revision);
            }
            BatchTextureKey::Indexed {
                id,
                revision,
                palette_page,
                palette_revision,
            } => {
                self.number(1);
                self.texture(id);
                self.number(revision);
                self.texture(palette_page);
                self.number(palette_revision);
            }
            BatchTextureKey::GlyphAtlas { id, version } => {
                self.number(2);
                self.texture(id);
                self.number(version);
            }
            BatchTextureKey::BitmapFontPage {
                font_id,
                page_id,
                revision,
            } => {
                self.number(3);
                self.texture(font_id);
                self.number(page_id as u64);
                self.number(revision);
            }
        }
    }

    fn bytes(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.state ^= byte as u64;
            self.state = self.state.wrapping_mul(Self::PRIME);
        }
    }

    fn number(&mut self, value: u64) {
        self.bytes(&value.to_le_bytes());
    }

    /// `Debug` prints floats so that they read back to the same bits, the
    /// sign of zero included.
    fn debug(&mut self, value: &impl std::fmt::Debug) {
        self.bytes(format!("{value:?}").as_bytes());
    }
}

/// Hash what a frame plans: geometry by its bits, batches field by field
/// (not by `Debug`, so a field added to `Batch` doesn't move the hashes),
/// and the uploads. The submission is planned from the batches alone, so
/// the same batches make the same draws.
fn hash_frame(hash: &mut Fnv, frame: &BatchFrame) {
    hash.number(frame.vertices().len() as u64);
    for value in frame.vertices() {
        hash.bytes(&value.to_bits().to_le_bytes());
    }
    hash.number(frame.indices().len() as u64);
    for index in frame.indices() {
        hash.bytes(&index.to_le_bytes());
    }
    hash.number(frame.batches().len() as u64);
    for batch in frame.batches() {
        let key = &batch.key;
        hash.texture_key(&key.texture);
        hash.debug(&(
            key.filter,
            as_pinned(key.shader),
            key.wrap,
            key.path,
            key.state,
        ));
        hash.texture_key(&batch.texture.key());
        hash.debug(&batch.geometry);
        for count in [
            batch.start_vertex,
            batch.vertex_count,
            batch.start_index,
            batch.index_count,
            batch.quad_count,
        ] {
            hash.number(count as u64);
        }
        hash.debug(&batch.transform);
        hash.debug(&batch.color);
        hash.debug(&batch.repeat_rect);
        hash.debug(&batch.repeat_seams);
        hash.debug(&as_pinned(batch.program()));
    }
    hash.number(frame.first_prewarm_batch as u64);
    hash.debug(&frame.uploads.runs);
    hash.debug(&frame.uploads.releases);
    let stats = frame.stats();
    hash.debug(&(
        stats.extracted_primitives,
        stats.batches,
        stats.layers_reused,
        stats.layers_rebuilt,
        stats.culled_items,
        stats.uploaded_vertex_bytes,
        stats.uploaded_index_bytes,
        stats.total_geometry_bytes,
    ));
}

/// The shader variant as the pins hashed it, before `untinted` existed: the
/// same `Debug` text, of the five fields it had then, so the hashes still
/// prove every other part of the batches unchanged. Which batches draw
/// untinted is pinned apart (`PINNED_UNTINTED`).
fn as_pinned(variant: crate::ShaderVariant) -> pinned::ShaderVariant {
    pinned::ShaderVariant {
        repeat: variant.repeat,
        color_effects: variant.color_effects,
        palette: variant.palette,
        premultiplied: variant.premultiplied,
        seams: variant.seams,
    }
}

mod pinned {
    /// Read only through its `Debug` text, which carries the type's name.
    #[derive(Debug)]
    #[allow(dead_code)]
    pub(super) struct ShaderVariant {
        pub(super) repeat: bool,
        pub(super) color_effects: bool,
        pub(super) palette: bool,
        pub(super) premultiplied: bool,
        pub(super) seams: bool,
    }
}

/// Plans frames as a host whose GL calls all succeed, so textures become
/// resident and unchanged runs are reused from the second frame on.
struct PlanningHost {
    renderer: Renderer,
    planner: BatchPlanner,
    cache: LayerRunCache,
    runs: Vec<RenderRun>,
    residency: TextureResidency,
    texture_scratch: TextureResidencyScratch,
    submission_scratch: SubmissionScratch,
    frame: u64,
    /// Batches planned so far, and how many of them draw untinted.
    batches: usize,
    untinted_batches: usize,
}

impl PlanningHost {
    fn new() -> Self {
        let renderer = RuntimeBuilder::new()
            .expect("runtime")
            .take_renderer(RendererConfig {
                viewport: ViewportConfig::letterbox(uvec2(VIEW_WIDTH, VIEW_HEIGHT)),
                ..RendererConfig::default()
            })
            .expect("renderer");
        Self {
            renderer,
            planner: BatchPlanner::new(GlCapabilities::webgl1(GlLimits::baseline_2d()))
                .expect("planner"),
            cache: LayerRunCache::new(),
            runs: Vec::new(),
            residency: TextureResidency::new(),
            texture_scratch: TextureResidencyScratch::new(),
            submission_scratch: SubmissionScratch::new(),
            frame: 0,
            batches: 0,
            untinted_batches: 0,
        }
    }

    fn plan_frame(&mut self, hash: &mut Fnv) {
        self.frame += 1;
        let fit = self
            .renderer
            .viewport()
            .fit_to_physical_output(uvec2(VIEW_WIDTH * 3, VIEW_HEIGHT * 2));
        let context = RendererOutputContext::from_projection_fit(fit);
        begin_render_frame(&mut self.renderer, context, &mut self.runs);
        let frame = self
            .cache
            .build_frame(
                &self.runs,
                &mut RendererRunSource::new(&mut self.renderer, context),
                &self.planner,
                &self.residency,
            )
            .expect("frame");
        hash_frame(hash, frame);
        self.batches += frame.batches().len();
        self.untinted_batches += frame
            .batches()
            .iter()
            .filter(|batch| batch.program().untinted)
            .count();
        let submission = SubmissionPlanner::new()
            .plan_frame_into(
                crate::test_support::drawable_target(VIEW_WIDTH * 3, VIEW_HEIGHT * 2),
                Some(GlClearColor::rgba(0.0, 0.0, 0.0, 1.0)),
                frame,
                &mut self.submission_scratch,
            )
            .expect("submission");
        let textures = self
            .residency
            .plan_submission_drawable_batches_into(
                DrawableFrameIndex::new(self.frame),
                frame,
                submission.drawable_batches(),
                &TextureResidencyPolicy::default(),
                &mut self.texture_scratch,
            )
            .expect("textures");
        let applied = textures.all_actions_applied();
        self.residency
            .commit_applied_texture_actions(&self.texture_scratch, applied);
        self.residency.commit_planned_frame(&self.texture_scratch);
        self.residency
            .discard_unapplied_texture_actions(&mut self.texture_scratch);
        self.texture_scratch.clear();
        self.submission_scratch.clear();
        self.cache.commit_uploaded();
        self.cache.release_snapshots();
    }
}

/// RGBA pixels in a pattern that differs with `seed`, some of them
/// transparent.
fn pixels(width: u32, height: u32, seed: u32) -> Vec<u8> {
    let mut pixels = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        for x in 0..width {
            let value = (x * 31 + y * 17 + seed * 7) as u8;
            let alpha = if (x + y + seed).is_multiple_of(3) {
                0
            } else {
                255
            };
            pixels.extend_from_slice(&[value, value ^ 0x55, seed as u8, alpha]);
        }
    }
    pixels
}

fn rgba_image(width: u32, height: u32, seed: u32) -> ImageData {
    ImageData::rgba8(width, height, pixels(width, height, seed)).expect("image")
}

fn layer(renderer: &mut Renderer, priority: i32) -> LayerId {
    renderer
        .create_layer(LayerConfig { priority })
        .expect("layer")
}

fn palette(seed: u32) -> Palette {
    let colors: Vec<Color> = (0..256u32)
        .map(|index| {
            let value = ((index * 5 + seed * 40) % 256) as f32 / 255.0;
            Color::rgba(value, 1.0 - value, value * 0.25, 1.0)
        })
        .collect();
    Palette::from_colors(colors).expect("palette")
}

fn indexed(width: u32, height: u32, seed: u32) -> IndexedImageData {
    let indices = (0..width * height)
        .map(|texel| ((texel * 3 + seed) % 256) as u8)
        .collect();
    IndexedImageData::new(width, height, indices).expect("indexed image")
}

fn bitmap_font() -> BitmapFontData {
    const SIDE: u32 = 8;
    let pages: [&[char]; 2] = [
        &['0', '1', '2', '3', '4', '5', '6', '7', '8', '9'],
        &['A', 'B', 'C', 'D', 'E', 'a', 'b', 'c', 'd', 'e'],
    ];
    let mut builder = BitmapFontData::builder(BitmapFontMetrics::native_glyph_height_px(SIDE))
        .default_advance_px(SIDE as f32)
        .space_advance_px(5.0);
    for (page_index, characters) in pages.iter().enumerate() {
        let page = BitmapFontPageId::new(page_index as u32);
        builder = builder.page(
            BitmapFontPageData::rgba(page, uvec2(64, 16), pixels(64, 16, 70 + page_index as u32))
                .expect("page"),
        );
        for (index, &character) in characters.iter().enumerate() {
            let index = index as u32;
            builder = builder.glyph(
                BitmapGlyph::new(character)
                    .page(page)
                    .source_rect(
                        BitmapGlyphRect::xywh((index % 8) * SIDE, (index / 8) * SIDE, SIDE, SIDE)
                            .expect("glyph rect"),
                    )
                    .advance_px(SIDE as f32 - 1.0),
            );
        }
    }
    builder.build().expect("font")
}

/// A scene: built once, then changed before each frame.
type Update = Box<dyn FnMut(&mut Renderer, u64)>;

fn sprites_scene(renderer: &mut Renderer) -> Update {
    let back = layer(renderer, 1);
    let front = layer(renderer, 2);
    let atlas: Atlas = renderer.create_atlas().expect("atlas");
    let own = renderer.create_image(rgba_image(20, 12, 1)).expect("image");
    let packed: Vec<_> = (0..4)
        .map(|seed| {
            renderer
                .create_image_in(atlas, rgba_image(6 + seed, 5, 10 + seed))
                .expect("packed")
        })
        .collect();
    let sheet_image = renderer.create_image(rgba_image(32, 16, 3)).expect("image");
    let sheet = renderer.create_sprite_sheet(sheet_image).expect("sheet");
    let region = renderer
        .sprite_region(&sheet, SpriteRegionRect::new(8, 4, 12, 9).expect("rect"))
        .expect("region");
    let linear = renderer
        .create_image(rgba_image(9, 7, 4).with_filter(TextureFilter::Linear))
        .expect("image");
    let premultiplied = renderer
        .create_image(ImageData::premultiplied_rgba8(5, 5, pixels(5, 5, 5)).expect("image"))
        .expect("image");
    let mut items: Vec<ItemId> = Vec::new();
    let mut add = |renderer: &mut Renderer, source: SpriteSource, init: SpriteInit| {
        items.push(renderer.create_sprite(source, init).expect("sprite"));
    };
    add(
        renderer,
        SpriteSource::Image(own),
        SpriteInit::new(back).position(vec2(3.25, 4.5)),
    );
    for (index, &image) in packed.iter().enumerate() {
        add(
            renderer,
            SpriteSource::Image(image),
            SpriteInit::new(back)
                .z(index as i32 + 1)
                .position(vec2(10.0 + index as f32 * 7.5, 30.0))
                .flip_h(index % 2 == 0)
                .flip_v(index % 3 == 0)
                .color_mod(Color::rgba(1.0, 0.5, 0.25, 0.75)),
        );
    }
    add(
        renderer,
        SpriteSource::SpriteRegion(region),
        SpriteInit::new(back)
            .z(10)
            .position(vec2(60.0, 10.0))
            .scale(vec2(2.0, -1.5))
            .origin(vec2(6.0, 4.5)),
    );
    add(
        renderer,
        SpriteSource::Image(linear),
        SpriteInit::new(front)
            .position(vec2(80.0, 60.0))
            .rotation(SMALL_ROTATION)
            .scale_uniform(3.0),
    );
    add(
        renderer,
        SpriteSource::Image(premultiplied),
        SpriteInit::new(front)
            .z(1)
            .position(vec2(20.0, 70.0))
            .local_transform(Transform2D {
                m11: 1.0,
                m12: 0.25,
                m21: -0.5,
                m22: 1.25,
                tx: 3.0,
                ty: -2.0,
            }),
    );
    // Off the view: culled.
    add(
        renderer,
        SpriteSource::Image(own),
        SpriteInit::new(front).z(2).position(vec2(500.0, 500.0)),
    );
    Box::new(move |renderer, frame| {
        renderer
            .set_layer_transform(
                back,
                Transform2D::translation(vec2(-(frame as f32) * 1.5, 0.5)),
            )
            .expect("move");
        if frame == 2 {
            renderer
                .update_sprite(
                    items[1],
                    SpriteMutation::new()
                        .flip_h(true)
                        .position(vec2(12.0, 31.0)),
                )
                .expect("update");
        }
        if frame == 3 {
            renderer
                .update_sprite(items[6], SpriteMutation::new().rotation(-SMALL_ROTATION))
                .expect("update");
        }
    })
}

fn blend_scene(renderer: &mut Renderer) -> Update {
    let layer = layer(renderer, 0);
    let atlas = renderer.create_atlas().expect("atlas");
    let image = renderer
        .create_image_in(atlas, rgba_image(8, 8, 20))
        .expect("image");
    let blends = [
        BlendMode::None,
        BlendMode::Alpha,
        BlendMode::Add,
        BlendMode::Subtract,
        BlendMode::Multiply,
        BlendMode::alpha_src_dst_u8(128, 128),
        BlendMode::alpha_src_dst_u8(255, 255),
        BlendMode::alpha_src_dst_u8(64, 192),
        BlendMode::Alpha,
    ];
    let mut items = Vec::new();
    for (index, blend) in blends.into_iter().enumerate() {
        // Two of each, so neighbours with one blend batch together.
        for copy in 0..2 {
            items.push(
                renderer
                    .create_sprite(
                        SpriteSource::Image(image),
                        SpriteInit::new(layer)
                            .z((index * 2 + copy) as i32)
                            .blend(blend)
                            .position(vec2(index as f32 * 9.0, copy as f32 * 9.0)),
                    )
                    .expect("sprite"),
            );
        }
    }
    Box::new(move |renderer, frame| {
        if frame % 2 == 1 {
            renderer
                .update_sprite(
                    items[frame as usize],
                    SpriteMutation::new().position(vec2(frame as f32, 50.0)),
                )
                .expect("update");
        }
    })
}

fn clip_scene(renderer: &mut Renderer) -> Update {
    let layer_clipped = layer(renderer, 0);
    let screen_clipped = layer(renderer, 1);
    let items_clipped = layer(renderer, 2);
    let image = renderer
        .create_image(rgba_image(16, 16, 30))
        .expect("image");
    renderer
        .set_layer_clip(
            layer_clipped,
            LayerClip::layer(ClipRect::xywh(4.0, 4.0, 40.0, 30.0).expect("clip")),
        )
        .expect("clip");
    renderer
        .set_layer_clip(
            screen_clipped,
            LayerClip::screen(ClipRect::xywh(50.0, 10.0, 60.0, 50.0).expect("clip")),
        )
        .expect("clip");
    for (index, layer) in [layer_clipped, screen_clipped].into_iter().enumerate() {
        for column in 0..4 {
            renderer
                .create_sprite(
                    SpriteSource::Image(image),
                    SpriteInit::new(layer)
                        .z(column)
                        .position(vec2(column as f32 * 14.0 + index as f32 * 45.0, 8.0)),
                )
                .expect("sprite");
        }
    }
    let local = renderer
        .create_sprite(
            SpriteSource::Image(image),
            SpriteInit::new(items_clipped)
                .position(vec2(10.0, 70.0))
                .clip(ItemClip::local_xywh(2.0, 2.0, 9.0, 11.0).expect("clip")),
        )
        .expect("sprite");
    renderer
        .create_sprite(
            SpriteSource::Image(image),
            SpriteInit::new(items_clipped)
                .z(1)
                .position(vec2(40.0, 70.0))
                .clip(ItemClip::screen_xywh(42.5, 71.0, 6.0, 30.0).expect("clip")),
        )
        .expect("sprite");
    // Clipped away entirely.
    renderer
        .create_sprite(
            SpriteSource::Image(image),
            SpriteInit::new(items_clipped)
                .z(2)
                .position(vec2(70.0, 70.0))
                .clip(ItemClip::screen_xywh(400.0, 400.0, 6.0, 6.0).expect("clip")),
        )
        .expect("sprite");
    Box::new(move |renderer, frame| {
        renderer
            .set_layer_transform(
                layer_clipped,
                Transform2D::translation(vec2(frame as f32 * 2.0, 0.0)),
            )
            .expect("move");
        renderer
            .set_layer_transform(
                screen_clipped,
                Transform2D::translation(vec2(0.0, frame as f32 * 3.0)),
            )
            .expect("move");
        if frame == 3 {
            renderer
                .update_sprite(local, SpriteMutation::new().position(vec2(12.0, 71.0)))
                .expect("update");
        }
    })
}

fn mesh_scene(renderer: &mut Renderer) -> Update {
    let layer = layer(renderer, 0);
    let atlas = renderer.create_atlas().expect("atlas");
    let own = renderer.create_image(rgba_image(16, 8, 40)).expect("image");
    let packed = renderer
        .create_image_in(atlas, rgba_image(8, 8, 41))
        .expect("image");
    let linear = renderer
        .create_image(rgba_image(8, 4, 42).with_filter(TextureFilter::Linear))
        .expect("image");
    let indexed_image = renderer
        .create_indexed_image(indexed(8, 8, 43))
        .expect("indexed");
    let variant = renderer
        .palette_variant(indexed_image, palette(0), MaskPolicy::Index0Transparent)
        .expect("variant");
    let vertex = |x: f32, y: f32, u: f32, v: f32| {
        MeshVertex::new(vec2(x, y), vec2(u, v), Color::rgba(1.0, u, v, 1.0))
    };
    let quad = |uv: f32| {
        MeshGeometry::indexed_triangles(
            vec![
                vertex(0.0, 0.0, 0.0, 0.0),
                vertex(20.0, 0.0, uv, 0.0),
                vertex(0.0, 12.0, 0.0, uv),
                vertex(20.0, 12.0, uv, uv),
            ],
            vec![0, 1, 2, 2, 1, 3],
        )
        .expect("geometry")
    };
    let fan = MeshGeometry::indexed_triangles(
        vec![
            vertex(0.0, 0.0, 0.5, 0.5).w(0.5),
            vertex(10.0, -5.0, 1.0, 0.0).w(1.0),
            vertex(12.0, 6.0, 1.0, 1.0).w(2.0),
            vertex(-4.0, 8.0, 0.0, 1.0),
        ],
        vec![0, 1, 2, 0, 2, 3],
    )
    .expect("geometry");
    let mut meshes = Vec::new();
    let mut add = |renderer: &mut Renderer, init: MeshInit| {
        meshes.push(renderer.create_mesh(init).expect("mesh"));
    };
    add(
        renderer,
        MeshInit::new(layer, MeshSource::Image(own), quad(1.0)).position(vec2(2.0, 2.0)),
    );
    add(
        renderer,
        MeshInit::new(layer, MeshSource::Image(packed), quad(1.0))
            .z(1)
            .position(vec2(30.0, 2.0))
            .rotation(SMALL_ROTATION)
            .color_transform(ColorTransform::grayscale(0.5)),
    );
    add(
        renderer,
        MeshInit::new(layer, MeshSource::Image(packed), quad(2.5))
            .z(2)
            .position(vec2(60.0, 2.0))
            .wrap(MeshWrap::both(TextureWrap::Repeat)),
    );
    add(
        renderer,
        MeshInit::new(layer, MeshSource::Image(linear), quad(3.0))
            .z(3)
            .position(vec2(90.0, 2.0))
            .wrap(MeshWrap::new(TextureWrap::Repeat, TextureWrap::ClampToEdge)),
    );
    add(
        renderer,
        MeshInit::new(layer, MeshSource::PaletteVariant(variant), fan)
            .z(4)
            .position(vec2(20.0, 50.0))
            .scale(vec2(2.0, 1.5)),
    );
    add(
        renderer,
        MeshInit::new(layer, MeshSource::PaletteVariant(variant), quad(1.5))
            .z(5)
            .position(vec2(60.0, 50.0))
            .wrap(MeshWrap::both(TextureWrap::Repeat))
            .blend(BlendMode::Add),
    );
    Box::new(move |renderer, frame| {
        if frame == 2 {
            renderer
                .update_mesh(meshes[0], MeshMutation::new().position(vec2(4.0, 3.0)))
                .expect("update");
        }
        renderer
            .set_layer_transform(
                layer,
                Transform2D::translation(vec2(0.0, frame as f32 * 0.5)),
            )
            .expect("move");
    })
}

fn text_scene(renderer: &mut Renderer) -> Update {
    let hud = layer(renderer, 0);
    let free = layer(renderer, 1);
    let bitmap = renderer.create_bitmap_font(bitmap_font()).expect("font");
    let ttf = renderer
        .create_ttf_font(
            TtfFontData::from_bytes(include_bytes!(
                "../../../../examples/assets/kenney-fonts/Fonts/Kenney Pixel.ttf"
            ))
            .expect("ttf"),
        )
        .expect("font");
    let counter = renderer
        .create_text(
            TextInit::new(bitmap, hud)
                .text("0123")
                .font_size_px(8)
                .position(vec2(4.0, 4.0)),
        )
        .expect("text");
    renderer
        .create_text(
            TextInit::new(bitmap, hud)
                .text("AB cd 12\nEab")
                .font_size_px(16)
                .z(1)
                .position(vec2(4.5, 20.25))
                .color(Color::rgba(1.0, 1.0, 0.5, 0.5))
                .blend(BlendMode::alpha_src_dst_u8(200, 100)),
        )
        .expect("text");
    renderer
        .create_text(
            TextInit::new(ttf, free)
                .text("Hello, run")
                .font_size_px(12)
                .position(vec2(10.3, 60.6))
                .options(TextOptions::default().snap(TextSnap::Never)),
        )
        .expect("text");
    renderer
        .create_text(
            TextInit::new(ttf, hud)
                .text("snapped text that wraps")
                .font_size_px(10)
                .z(2)
                .position(vec2(30.3, 80.6))
                .options(TextOptions::default().max_width(60.0)),
        )
        .expect("text");
    Box::new(move |renderer, frame| {
        renderer
            .set_text(counter, &format!("{}", 1000 + frame * 7))
            .expect("text");
        renderer
            .set_layer_transform(free, Transform2D::translation(vec2(frame as f32, 0.0)))
            .expect("move");
    })
}

fn palette_and_color_scene(renderer: &mut Renderer) -> Update {
    let characters = layer(renderer, 0);
    let effects = layer(renderer, 1);
    let palettes = [palette(1), palette(2)];
    let mut frames = Vec::new();
    for seed in 0..4 {
        let indexed_image = renderer
            .create_indexed_image(indexed(12, 10, 50 + seed))
            .expect("indexed");
        frames.push(
            renderer
                .palette_variant(
                    indexed_image,
                    palettes[seed as usize % 2].clone(),
                    MaskPolicy::Index0Transparent,
                )
                .expect("variant"),
        );
    }
    let animated: Vec<ItemId> = (0..3)
        .map(|index| {
            renderer
                .create_sprite(
                    SpriteSource::PaletteVariant(frames[index]),
                    SpriteInit::new(characters)
                        .z(index as i32)
                        .position(vec2(10.0 + index as f32 * 20.0, 30.0))
                        .flip_h(index == 1),
                )
                .expect("sprite")
        })
        .collect();
    let image = renderer
        .create_image(rgba_image(10, 10, 60))
        .expect("image");
    let transforms = [
        ColorTransform::identity(),
        ColorTransform::flash(Color::rgb(0.25, -0.5, 0.125)),
        ColorTransform::grayscale(0.75),
        ColorTransform::inverted(),
        ColorTransform::identity()
            .desaturate(0.5)
            .add(Color::rgb(0.1, 0.2, 0.3)),
    ];
    for (index, transform) in transforms.into_iter().enumerate() {
        renderer
            .create_sprite(
                SpriteSource::Image(image),
                SpriteInit::new(effects)
                    .z(index as i32)
                    .position(vec2(index as f32 * 12.0, 70.0))
                    .color_transform(transform),
            )
            .expect("sprite");
    }
    Box::new(move |renderer, frame| {
        let sprite = animated[frame as usize % animated.len()];
        renderer
            .update_sprite(
                sprite,
                SpriteMutation::new().source(SpriteSource::PaletteVariant(
                    frames[frame as usize % frames.len()],
                )),
            )
            .expect("update");
        let color = match frame % 3 {
            0 => LayerColor::identity(),
            1 => LayerColor::tint(Color::rgba(0.5, 1.0, 0.75, 0.5)),
            _ => LayerColor::fade_to(Color::rgb(1.0, 0.0, 0.0), 0.25).with_invert(),
        };
        renderer.set_layer_color(effects, color).expect("color");
    })
}

fn layers_scene(renderer: &mut Renderer) -> Update {
    // Two layers sharing a priority interleave by z into several runs each.
    let first = layer(renderer, 5);
    let second = layer(renderer, 5);
    let hidden = layer(renderer, 6);
    let late = layer(renderer, 7);
    let image = renderer.create_image(rgba_image(6, 6, 70)).expect("image");
    let other = renderer.create_image(rgba_image(7, 5, 71)).expect("image");
    let mut sprites = Vec::new();
    for index in 0..6 {
        let layer = if index % 2 == 0 { first } else { second };
        sprites.push(
            renderer
                .create_sprite(
                    SpriteSource::Image(image),
                    SpriteInit::new(layer)
                        .z(index)
                        .position(vec2(index as f32 * 8.0, 4.0)),
                )
                .expect("sprite"),
        );
    }
    renderer
        .create_sprite(SpriteSource::Image(other), SpriteInit::new(hidden))
        .expect("sprite");
    renderer.set_layer_visible(hidden, false).expect("hide");
    let late_sprite = renderer
        .create_sprite(
            SpriteSource::Image(other),
            SpriteInit::new(late).position(vec2(30.0, 30.0)),
        )
        .expect("sprite");
    let prewarmed = renderer.create_image(rgba_image(4, 4, 72)).expect("image");
    renderer.prewarm(&SpriteSource::Image(prewarmed));
    Box::new(move |renderer, frame| match frame {
        2 => {
            renderer.set_layer_visible(hidden, true).expect("show");
        }
        3 => {
            // Moves run boundaries: the interleaving changes.
            renderer
                .update_sprite(sprites[1], SpriteMutation::new().z(10))
                .expect("update");
            renderer.destroy_item(late_sprite).expect("destroy");
        }
        4 => {
            renderer.set_layer_visible(hidden, false).expect("hide");
            renderer.set_layer_visible(late, false).expect("hide");
        }
        _ => {}
    })
}

type SceneBuilder = fn(&mut Renderer) -> Update;

/// Each scene and the hash of everything its frames planned, taken from the
/// planning before the layer run rebuild was reworked.
const PINNED: [(&str, SceneBuilder, u64); 7] = [
    ("sprites", sprites_scene, 0x5f52_1be4_e02e_8cff),
    ("blends", blend_scene, 0x9dfc_7ec2_44c2_9045),
    ("clips", clip_scene, 0x2fd8_479a_3ccb_1b70),
    ("meshes", mesh_scene, 0xa4ae_9eb5_6f5e_4006),
    ("text", text_scene, 0x1664_599d_9f73_3724),
    (
        "palette and color",
        palette_and_color_scene,
        0xf95f_0567_f6a3_1ec5,
    ),
    ("layers", layers_scene, 0x0f07_e4c8_48df_938e),
];

fn scene_hash(build: SceneBuilder) -> u64 {
    let mut host = PlanningHost::new();
    let mut update = build(&mut host.renderer);
    let mut hash = Fnv::new();
    for frame in 0..FRAMES {
        update(&mut host.renderer, frame);
        host.plan_frame(&mut hash);
    }
    hash.state
}

#[test]
fn every_scene_plans_what_it_planned_before() {
    let mut actual = Vec::new();
    for (name, build, expected) in PINNED {
        let hash = scene_hash(build);
        actual.push((name, hash, expected));
    }
    let table: String = actual
        .iter()
        .map(|(name, hash, _)| format!("    {name:?}: 0x{hash:016x},\n"))
        .collect();
    assert!(
        actual.iter().all(|(_, hash, expected)| hash == expected),
        "planned output changed; this run's hashes:\n{table}"
    );
}

/// Each scene, how many of its frames' batches draw untinted, and of how
/// many, taken when untinted programs were added: everything white with no
/// color transform, no layer color and no weighted blend that scales the
/// source (`Batch::program`).
const PINNED_UNTINTED: [(&str, usize, usize); 7] = [
    ("sprites", 20, 25),
    // The three `AlphaSrcDst` weights scale the source.
    ("blends", 30, 45),
    ("clips", 20, 20),
    // Every mesh has a gradient of vertex colors.
    ("meshes", 0, 30),
    ("text", 15, 30),
    ("palette and color", 15, 20),
    ("layers", 32, 32),
];

#[test]
fn every_scene_draws_untinted_what_it_did_when_untinted_programs_came() {
    let mut actual = Vec::new();
    for ((name, build, _), (pinned_name, ..)) in PINNED.into_iter().zip(PINNED_UNTINTED) {
        assert_eq!(name, pinned_name);
        let mut host = PlanningHost::new();
        let mut update = build(&mut host.renderer);
        let mut hash = Fnv::new();
        for frame in 0..FRAMES {
            update(&mut host.renderer, frame);
            host.plan_frame(&mut hash);
        }
        actual.push((name, host.untinted_batches, host.batches));
    }
    let table: String = actual
        .iter()
        .map(|(name, untinted, batches)| format!("    ({name:?}, {untinted}, {batches}),\n"))
        .collect();
    assert_eq!(actual, PINNED_UNTINTED, "this run's counts:\n{table}");
}

#[test]
fn a_scene_plans_the_same_every_time() {
    for (_, build, _) in PINNED {
        assert_eq!(scene_hash(build), scene_hash(build));
    }
}
