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
//! Later scenes reach what those leave out: atlas neighbors that differ only
//! in filter, alpha mode, region or palette row; palette and atlas page
//! changes under drawn sprites; images drawn as tiles; repeating meshes with
//! seams or differing only in wrap; meshes of three and five vertices;
//! batches split by each of a host's limits (quads, bytes, 16-bit indices)
//! in the second run rebuilt in a frame; a run culled whole; screen-space
//! item clips alone; bitmap text mixing palette and RGBA pages with
//! non-ASCII and missing letters; wrapped text that shrinks to nothing and
//! grows; and TrueType letters spread over several glyph pages. Their hashes
//! too were taken from the planning before the rework, on the same scenes.
//!
//! Rotations are by 2^-13 radians, whose sine every math library returns as
//! the angle and whose cosine as 1: what the platform's `sin_cos` returns for
//! larger angles may differ in its last bit, which would make the hashes
//! depend on where the test runs. Everything else is plain IEEE arithmetic.

use engine_core::host::{begin_render_frame, RenderRun, RendererOutputContext, RuntimeBuilder};
use engine_core::{
    uvec2, vec2, Atlas, AtlasConfig, BitmapFontColorMode, BitmapFontData, BitmapFontMetrics,
    BitmapFontPageData, BitmapFontPageId, BitmapGlyph, BitmapGlyphRect, BlendMode, ClipRect, Color,
    ColorTransform, ImageData, IndexedImageData, ItemClip, ItemId, LayerClip, LayerColor,
    LayerConfig, LayerId, MaskPolicy, MeshGeometry, MeshInit, MeshMutation, MeshSource, MeshVertex,
    MeshWrap, Palette, Renderer, RendererBackendCaps, RendererConfig, SpriteInit, SpriteMutation,
    SpriteRegionRect, SpriteSource, TextInit, TextOptions, TextSnap, TextureFilter, TextureWrap,
    Transform2D, TtfFontData, ViewportConfig,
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

/// What a scene's host differs in: its batch limits and the largest texture
/// its renderer may make.
#[derive(Clone, Copy)]
struct HostSetup {
    limits: GlLimits,
    max_texture_size: u32,
}

impl HostSetup {
    const DEFAULT: Self = Self {
        limits: GlLimits::baseline_2d(),
        max_texture_size: 4096,
    };
}

impl PlanningHost {
    fn new(setup: HostSetup) -> Self {
        let renderer = RuntimeBuilder::new()
            .expect("runtime")
            .take_renderer(RendererConfig {
                viewport: ViewportConfig::letterbox(uvec2(VIEW_WIDTH, VIEW_HEIGHT)),
                backend_caps: RendererBackendCaps {
                    max_texture_size: uvec2(setup.max_texture_size, setup.max_texture_size),
                    ..RendererBackendCaps::default()
                },
                ..RendererConfig::default()
            })
            .expect("renderer");
        Self {
            renderer,
            planner: BatchPlanner::new(GlCapabilities::webgl1(setup.limits)).expect("planner"),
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

mod edge_scenes;
mod scenes;

use edge_scenes::*;
use scenes::*;

type SceneBuilder = fn(&mut Renderer) -> Update;

/// A scene, the host it plans on, and the hash of everything its frames
/// planned, taken from the planning before the layer run rebuild was
/// reworked.
struct PinnedScene {
    name: &'static str,
    build: SceneBuilder,
    setup: HostSetup,
    expected: u64,
}

const fn pinned(name: &'static str, build: SceneBuilder, expected: u64) -> PinnedScene {
    PinnedScene {
        name,
        build,
        setup: HostSetup::DEFAULT,
        expected,
    }
}

const PINNED: [PinnedScene; 14] = [
    pinned("sprites", sprites_scene, 0x5f52_1be4_e02e_8cff),
    pinned("blends", blend_scene, 0x9dfc_7ec2_44c2_9045),
    pinned("clips", clip_scene, 0x2fd8_479a_3ccb_1b70),
    pinned("meshes", mesh_scene, 0xa4ae_9eb5_6f5e_4006),
    pinned("text", text_scene, 0x1664_599d_9f73_3724),
    pinned(
        "palette and color",
        palette_and_color_scene,
        0xf95f_0567_f6a3_1ec5,
    ),
    pinned("layers", layers_scene, 0x0f07_e4c8_48df_938e),
    pinned(
        "atlas variants",
        atlas_variants_scene,
        0x188b_e83c_bde2_451c,
    ),
    PinnedScene {
        name: "tiles and seams",
        build: tiled_and_seams_scene,
        setup: HostSetup {
            max_texture_size: TILED_MAX_TEXTURE_SIZE,
            ..HostSetup::DEFAULT
        },
        expected: 0x71ee_9cf5_271d_504a,
    },
    pinned(
        "batch limits, default",
        batch_limit_scene,
        0xf2d9_6723_9881_9599,
    ),
    PinnedScene {
        name: "batch limits, three quads",
        build: batch_limit_scene,
        setup: THREE_QUADS,
        expected: 0x2d8b_aabe_bf46_0ed9,
    },
    PinnedScene {
        name: "batch limits, bytes",
        build: batch_bytes_scene,
        setup: SMALL_BATCH_BYTES,
        expected: 0x7b3e_14b6_ce42_13e8,
    },
    PinnedScene {
        name: "index limit",
        build: index_limit_scene,
        setup: LARGE_BATCH_BYTES,
        expected: 0xad3c_a121_07df_ac8c,
    },
    pinned("extended text", extended_text_scene, 0x8801_b799_50b5_d640),
];

fn scene_hash(scene: &PinnedScene) -> u64 {
    let mut host = PlanningHost::new(scene.setup);
    let mut update = (scene.build)(&mut host.renderer);
    let mut hash = Fnv::new();
    for frame in 0..FRAMES {
        update(&mut host.renderer, frame);
        host.plan_frame(&mut hash);
    }
    hash.state
}

#[test]
fn every_scene_plans_what_it_planned_before() {
    let actual: Vec<(&str, u64, u64)> = PINNED
        .iter()
        .map(|scene| (scene.name, scene_hash(scene), scene.expected))
        .collect();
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
const PINNED_UNTINTED: [(&str, usize, usize); 14] = [
    ("sprites", 20, 25),
    // The three `AlphaSrcDst` weights scale the source.
    ("blends", 30, 45),
    ("clips", 20, 20),
    // Every mesh has a gradient of vertex colors.
    ("meshes", 0, 30),
    ("text", 15, 30),
    ("palette and color", 15, 20),
    // Its one prewarm batch keeps the general program.
    ("layers", 31, 32),
    ("atlas variants", 35, 35),
    // Its meshes have gradients of vertex colors.
    ("tiles and seams", 150, 175),
    ("batch limits, default", 43, 43),
    ("batch limits, three quads", 58, 58),
    ("batch limits, bytes", 71, 71),
    ("index limit", 15, 15),
    ("extended text", 61, 61),
];

#[test]
fn every_scene_draws_untinted_what_it_did_when_untinted_programs_came() {
    let mut actual = Vec::new();
    for (scene, (pinned_name, ..)) in PINNED.iter().zip(PINNED_UNTINTED) {
        assert_eq!(scene.name, pinned_name);
        let mut host = PlanningHost::new(scene.setup);
        let mut update = (scene.build)(&mut host.renderer);
        let mut hash = Fnv::new();
        for frame in 0..FRAMES {
            update(&mut host.renderer, frame);
            host.plan_frame(&mut hash);
        }
        actual.push((scene.name, host.untinted_batches, host.batches));
    }
    let table: String = actual
        .iter()
        .map(|(name, untinted, batches)| format!("    ({name:?}, {untinted}, {batches}),\n"))
        .collect();
    assert_eq!(actual, PINNED_UNTINTED, "this run's counts:\n{table}");
}

#[test]
fn a_scene_plans_the_same_every_time() {
    for scene in &PINNED {
        assert_eq!(scene_hash(scene), scene_hash(scene), "{}", scene.name);
    }
}
