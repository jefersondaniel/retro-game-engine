//! `LayerRunCache` with a real renderer and real batch, submission, buffer
//! and residency plans, applied as a host would apply them.

use std::collections::HashMap;

use engine_core::host::{begin_render_frame, RendererOutputContext, RunList, RuntimeBuilder};
use engine_core::{uvec2, vec2};
use engine_core::{
    Color, ImageData, ItemId, LayerColor, LayerConfig, LayerId, MeshGeometry, MeshInit, MeshSource,
    MeshVertex, Renderer, RendererConfig, SpriteInit, SpriteMutation, SpriteSource, Transform2D,
    ViewportConfig,
};

use super::*;
use crate::test_support::drawable_target;
use crate::{
    BufferAction, BufferKind, DrawableFrameIndex, GeometrySlot, GlCapabilities, GlClearColor,
    GlLimits, ShaderVariant, StateCommand, SubmissionCommand, SubmissionPlanner, SubmissionScratch,
    TextureAction, TextureResidencyPolicy, TextureResidencyScratch,
};

struct Host {
    renderer: Renderer,
    planner: BatchPlanner,
    cache: LayerRunCache,
    runs: RunList,
    residency: TextureResidency,
    texture_scratch: TextureResidencyScratch,
    submission_scratch: SubmissionScratch,
    frame: u64,
    /// What the GPU buffers hold: the planned actions applied literally, so
    /// every frame of every test checks that they leave the right geometry.
    gpu: GpuBuffers,
    /// The runs the last frame extracted, in the order it did.
    extracted: Vec<usize>,
}

/// A run source that notes which runs the cache extracts, in order.
pub(super) struct RecordingSource<'a> {
    pub(super) inner: RendererRunSource<'a>,
    pub(super) extracted: &'a mut Vec<usize>,
}

impl RunSource for RecordingSource<'_> {
    fn extract_run(&mut self, index: usize, sink: &mut dyn PrimitiveSink) -> RunExtraction {
        self.extracted.push(index);
        self.inner.extract_run(index, sink)
    }

    fn extract_prewarm(&mut self, primitives: &mut Vec<RenderPrimitive>) {
        self.inner.extract_prewarm(primitives);
    }
}

/// A frame extracts runs in draw order, each at most once, so a layer's
/// first run comes before its others: the first resets what the layer's
/// runs report (`volatile`, in `engine_core`'s `extract_run_into`).
pub(super) fn assert_extracted_in_draw_order(extracted: &[usize]) {
    assert!(
        extracted.windows(2).all(|pair| pair[0] < pair[1]),
        "runs extracted out of draw order: {extracted:?}"
    );
}

/// Every upload applied sends as many bytes as its texture holds. A kept
/// batch whose texture left the GPU and whose run was not extracted again
/// has dropped its pixels, and would upload none.
pub(super) fn assert_uploads_carry_their_pixels(actions: &[TextureAction]) {
    for action in actions {
        let upload = match action {
            TextureAction::CreateAndUpload { upload, .. }
            | TextureAction::UploadExisting { upload, .. }
            | TextureAction::UploadRegions { upload, .. } => upload,
            _ => continue,
        };
        assert_eq!(
            upload.texels().bytes().len() as u64,
            upload.bytes(),
            "upload of {:?} at {:?}",
            upload.identity(),
            upload.revision()
        );
    }
}

/// The buffers of each slot, as a host would hold them.
pub(super) type GpuBuffers = HashMap<GeometrySlot, (Vec<u8>, Vec<u8>)>;

pub(super) fn apply_actions(gpu: &mut GpuBuffers, actions: &[BufferAction], frame: &BatchFrame) {
    let vertices = vertex_bytes(frame.vertices());
    let indices = index_bytes(frame.indices());
    for action in actions {
        match *action {
            BufferAction::Release { slot } => {
                gpu.remove(&slot);
            }
            BufferAction::Replace {
                slot,
                kind,
                offset,
                bytes,
            } => {
                let (start, end) = (offset.get() as usize, (offset.get() + bytes.get()) as usize);
                let buffers = gpu.entry(slot).or_default();
                match kind {
                    BufferKind::Vertex => buffers.0 = vertices[start..end].to_vec(),
                    BufferKind::Index => buffers.1 = indices[start..end].to_vec(),
                }
            }
        }
    }
}

/// What a draw of each of the frame's batches reads from the buffers.
#[derive(Debug, PartialEq)]
pub(super) struct ResolvedDraw {
    pub(super) vertices: Vec<u8>,
    pub(super) indices: Vec<u8>,
    pub(super) transform: LayerTransform,
    pub(super) color: LayerColor,
}

pub(super) fn resolve_draws(gpu: &GpuBuffers, frame: &BatchFrame) -> Vec<ResolvedDraw> {
    frame
        .batches()
        .iter()
        .map(|batch| {
            let (vertices, indices) = gpu.get(&batch.geometry).expect("the batch's slot exists");
            let vertex_size = crate::FLOATS_PER_VERTEX * std::mem::size_of::<f32>();
            let vertex_start = batch.start_vertex * vertex_size;
            let index_start = batch.start_index * std::mem::size_of::<u16>();
            ResolvedDraw {
                vertices: vertices[vertex_start..vertex_start + batch.vertex_count * vertex_size]
                    .to_vec(),
                indices: indices
                    [index_start..index_start + batch.index_count * std::mem::size_of::<u16>()]
                    .to_vec(),
                transform: batch.transform,
                color: batch.color,
            }
        })
        .collect()
}

/// What one frame planned.
struct Frame {
    stats: crate::BatchStats,
    /// (slot, kind, bytes) of each buffer replaced.
    replaced: Vec<(GeometrySlot, BufferKind, u64)>,
    released: Vec<GeometrySlot>,
    transforms: Vec<LayerTransform>,
    colors: Vec<LayerColor>,
    /// The color and program commands the host receives, in order.
    color_commands: Vec<LayerColor>,
    program_commands: Vec<ShaderVariant>,
}

impl Host {
    fn new() -> Self {
        let renderer = RuntimeBuilder::new()
            .expect("runtime")
            .take_renderer(RendererConfig {
                viewport: ViewportConfig::stretch(uvec2(100, 100)),
                ..RendererConfig::default()
            })
            .expect("renderer");
        Self {
            renderer,
            planner: BatchPlanner::new(GlCapabilities::webgl1(GlLimits::baseline_2d()))
                .expect("planner"),
            cache: LayerRunCache::new(),
            runs: RunList::new(),
            residency: TextureResidency::new(),
            texture_scratch: TextureResidencyScratch::new(),
            submission_scratch: SubmissionScratch::new(),
            frame: 0,
            gpu: GpuBuffers::new(),
            extracted: Vec::new(),
        }
    }

    fn layer_with_sprites(&mut self, priority: i32, sprites: usize) -> (LayerId, Vec<ItemId>) {
        let image = self
            .renderer
            .create_image(ImageData::rgba8(2, 2, vec![255; 16]).expect("image"))
            .expect("image");
        let layer = self
            .renderer
            .create_layer(LayerConfig { priority })
            .expect("layer");
        let items = (0..sprites)
            .map(|index| {
                self.renderer
                    .create_sprite(
                        SpriteSource::Image(image),
                        SpriteInit::new(layer).position(vec2(index as f32 * 3.0, 0.0)),
                    )
                    .expect("sprite")
            })
            .collect();
        (layer, items)
    }

    /// Plan and apply a whole frame, as a host whose GL calls all succeed.
    fn frame(&mut self) -> Frame {
        self.frame += 1;
        let context = RendererOutputContext::from_projection_fit(
            self.renderer
                .viewport()
                .fit_to_physical_output(uvec2(100, 100)),
        );
        begin_render_frame(&mut self.renderer, context, &mut self.runs);
        self.extracted.clear();
        let batch_frame = self
            .cache
            .build_frame(
                &self.runs,
                &mut RecordingSource {
                    inner: RendererRunSource::new(&mut self.renderer, context),
                    extracted: &mut self.extracted,
                },
                &self.planner,
                &self.residency,
            )
            .expect("frame");
        assert_extracted_in_draw_order(&self.extracted);
        let stats = batch_frame.stats();
        let transforms = batch_frame
            .batches()
            .iter()
            .map(|batch| batch.transform)
            .collect();
        let colors = batch_frame
            .batches()
            .iter()
            .map(|batch| batch.color)
            .collect();
        let submission = SubmissionPlanner::new()
            .plan_frame_into(
                drawable_target(100, 100),
                Some(GlClearColor::rgba(0.0, 0.0, 0.0, 1.0)),
                batch_frame,
                &mut self.submission_scratch,
            )
            .expect("submission");
        let buffer_plan = submission.buffer_upload_plan();
        let actions = buffer_plan.actions();
        let replaced = actions
            .iter()
            .filter_map(|action| match *action {
                BufferAction::Replace {
                    slot, kind, bytes, ..
                } => Some((slot, kind, bytes.get())),
                BufferAction::Release { .. } => None,
            })
            .collect();
        let released: Vec<_> = actions
            .iter()
            .filter_map(|action| match *action {
                BufferAction::Release { slot } => Some(slot),
                BufferAction::Replace { .. } => None,
            })
            .collect();
        assert_each_slot_released_once(&released);
        apply_actions(&mut self.gpu, actions, batch_frame);
        // Every batch can be drawn from what the buffers now hold.
        resolve_draws(&self.gpu, batch_frame);
        let color_commands = submission
            .commands()
            .iter()
            .filter_map(|command| match command {
                SubmissionCommand::State(StateCommand::LayerColor(color)) => Some(*color),
                _ => None,
            })
            .collect();
        let program_commands = submission
            .commands()
            .iter()
            .filter_map(|command| match command {
                SubmissionCommand::State(StateCommand::Program(variant)) => Some(*variant),
                _ => None,
            })
            .collect();
        let layer_transform_commands = submission
            .commands()
            .iter()
            .filter(|command| {
                matches!(
                    command,
                    SubmissionCommand::State(StateCommand::LayerTransform(_))
                )
            })
            .count();
        assert!(layer_transform_commands >= 1 || batch_frame.batches().is_empty());
        let textures = self
            .residency
            .plan_submission_drawable_batches_into(
                DrawableFrameIndex::new(self.frame),
                batch_frame,
                submission.drawable_batches(),
                &TextureResidencyPolicy::default(),
                &mut self.texture_scratch,
            )
            .expect("textures");
        assert_uploads_carry_their_pixels(textures.actions());
        let applied = textures.all_actions_applied();
        drop(textures);
        self.residency
            .commit_applied_texture_actions(&self.texture_scratch, applied);
        self.residency.commit_planned_frame(&self.texture_scratch);
        self.residency
            .discard_unapplied_texture_actions(&mut self.texture_scratch);
        self.submission_scratch.clear();
        self.cache.commit_uploaded();
        self.cache.release_snapshots();
        Frame {
            stats,
            replaced,
            released,
            transforms,
            colors,
            color_commands,
            program_commands,
        }
    }

    /// Check what the frame's draws read from the buffers against a frame
    /// built from nothing, which has no cached runs to get wrong.
    fn assert_matches_a_fresh_build(&mut self) {
        let context = RendererOutputContext::from_projection_fit(
            self.renderer
                .viewport()
                .fit_to_physical_output(uvec2(100, 100)),
        );
        let mut fresh = LayerRunCache::new();
        let frame = fresh
            .build_frame(
                &self.runs,
                &mut RendererRunSource::new(&mut self.renderer, context),
                &self.planner,
                &self.residency,
            )
            .expect("fresh frame");
        let mut fresh_gpu = GpuBuffers::new();
        let mut actions = Vec::new();
        crate::buffer::plan_buffer_actions_into(frame, &mut actions).expect("fresh actions");
        apply_actions(&mut fresh_gpu, &actions, frame);
        assert_eq!(
            resolve_draws(&self.gpu, &self.cache.frame),
            resolve_draws(&fresh_gpu, frame)
        );
    }

    /// Two runs sharing a slot would overwrite each other.
    fn assert_slots_are_unique(&self) {
        let mut slots: Vec<_> = self.cache.runs.iter().map(|run| run.slot).collect();
        slots.sort();
        slots.dedup();
        assert_eq!(slots.len(), self.cache.runs.len());
        assert!(self
            .cache
            .runs
            .iter()
            .all(|run| { !self.cache.slots.free.contains(&run.slot) }));
    }

    fn move_sprite(&mut self, sprite: ItemId, x: f32) {
        self.renderer
            .update_sprite(sprite, SpriteMutation::new().position(vec2(x, 9.0)))
            .expect("update");
    }
}

/// A slot released twice in one frame means the cache counted it twice: a
/// failed frame handed it on both as a release and as a run's slot.
fn assert_each_slot_released_once(released: &[GeometrySlot]) {
    let mut sorted = released.to_vec();
    sorted.sort();
    sorted.dedup();
    assert_eq!(
        sorted.len(),
        released.len(),
        "slots released twice: {released:?}"
    );
}

fn vertex_bytes(vertices: &[f32]) -> Vec<u8> {
    vertices
        .iter()
        .flat_map(|value| value.to_ne_bytes())
        .collect()
}

fn index_bytes(indices: &[u16]) -> Vec<u8> {
    indices
        .iter()
        .flat_map(|value| value.to_ne_bytes())
        .collect()
}

fn kinds(frame: &Frame, kind: BufferKind) -> Vec<u64> {
    frame
        .replaced
        .iter()
        .filter(|replaced| replaced.1 == kind)
        .map(|replaced| replaced.2)
        .collect()
}

/// Bytes of vertex data one quad takes.
const QUAD_VERTEX_BYTES: u64 = 4 * 68;

#[test]
fn an_unchanged_frame_reuses_every_run_and_uploads_nothing() {
    let mut host = Host::new();
    host.layer_with_sprites(0, 3);
    host.layer_with_sprites(10, 2);

    let first = host.frame();
    assert_eq!(
        (first.stats.layers_rebuilt, first.stats.layers_reused),
        (2, 0)
    );
    assert_eq!(first.replaced.len(), 4, "two runs, each two buffers");
    assert_eq!(first.stats.extracted_primitives.quads, 5);

    let second = host.frame();
    assert_eq!(
        (second.stats.layers_rebuilt, second.stats.layers_reused),
        (0, 2)
    );
    assert!(second.replaced.is_empty());
    assert_eq!(second.stats.uploaded_vertex_bytes, 0);
    assert_eq!(second.stats.extracted_primitives.quads, 5, "it still draws");
}

#[test]
fn moving_a_layer_only_changes_its_batches_transform() {
    let mut host = Host::new();
    host.layer_with_sprites(0, 2);
    let (world, _) = host.layer_with_sprites(10, 2);
    host.frame();

    let camera = Transform2D::translation(vec2(-12.0, 4.0));
    host.renderer
        .set_layer_transform(world, camera)
        .expect("transform");
    let moved = host.frame();

    assert_eq!(moved.stats.layers_rebuilt, 0);
    assert!(moved.replaced.is_empty());
    assert_eq!(moved.transforms.first(), Some(&LayerTransform::IDENTITY));
    assert_eq!(
        moved.transforms.last(),
        Some(&LayerTransform::from_transform(camera))
    );
}

/// What white sprites with no color transform draw with while their layer's
/// color leaves them unchanged.
const UNTINTED: ShaderVariant = ShaderVariant::new(false, false).with_untinted(true);

#[test]
fn recoloring_a_layer_only_changes_its_batches_color() {
    let mut host = Host::new();
    host.layer_with_sprites(0, 2);
    let (world, _) = host.layer_with_sprites(10, 2);
    let first = host.frame();
    assert_eq!(
        first.colors,
        [LayerColor::identity(), LayerColor::identity()]
    );
    assert_eq!(first.program_commands, [UNTINTED]);

    let dark = LayerColor::fade_to(Color::BLACK, 0.5);
    host.renderer.set_layer_color(world, dark).expect("color");
    let faded = host.frame();

    assert_eq!(faded.stats.layers_rebuilt, 0);
    assert!(faded.replaced.is_empty());
    assert_eq!(faded.colors, [LayerColor::identity(), dark]);
    assert_eq!(faded.color_commands, [LayerColor::identity(), dark]);
    assert_eq!(
        faded.program_commands,
        [UNTINTED, ShaderVariant::default()],
        "a multiply takes the faded layer's batches off the untinted program, \
         and needs no color effects"
    );

    // Back to the identity, from the kept batches.
    host.renderer
        .set_layer_color(world, LayerColor::identity())
        .expect("color");
    let restored = host.frame();
    assert_eq!(restored.stats.layers_rebuilt, 0);
    assert!(restored.replaced.is_empty());
    assert_eq!(restored.program_commands, [UNTINTED]);
}

#[test]
fn every_frame_of_a_fade_draws_tinted_and_its_end_untinted_again() {
    let mut host = Host::new();
    let (world, _) = host.layer_with_sprites(0, 3);
    host.frame();
    for step in 1..=4 {
        let alpha = 1.0 - step as f32 / 4.0;
        host.renderer
            .set_layer_color(world, LayerColor::opacity(alpha))
            .expect("color");
        let frame = host.frame();
        assert_eq!(frame.stats.layers_rebuilt, 0, "step {step}");
        assert_eq!(
            frame.program_commands,
            [ShaderVariant::default()],
            "step {step}"
        );
    }
    // Faded back in: an opacity of exactly one is the identity.
    host.renderer
        .set_layer_color(world, LayerColor::opacity(1.0))
        .expect("color");
    let faded_in = host.frame();
    assert_eq!(faded_in.stats.layers_rebuilt, 0);
    assert_eq!(faded_in.program_commands, [UNTINTED]);
}

#[test]
fn a_layer_color_that_adds_draws_with_the_effects_program() {
    let mut host = Host::new();
    host.layer_with_sprites(0, 2);
    let (world, _) = host.layer_with_sprites(10, 2);
    host.frame();

    let white = LayerColor::fade_to(Color::WHITE, 0.5);
    host.renderer.set_layer_color(world, white).expect("color");
    let faded = host.frame();

    assert_eq!(faded.stats.layers_rebuilt, 0);
    assert!(faded.replaced.is_empty());
    assert_eq!(
        faded.program_commands,
        [UNTINTED, ShaderVariant::new(false, true)]
    );

    // And back, from the cached batches.
    host.renderer
        .set_layer_color(world, LayerColor::identity())
        .expect("color");
    let restored = host.frame();
    assert_eq!(restored.program_commands, [UNTINTED]);
}

#[test]
fn a_rebuilt_or_copied_run_keeps_its_layer_color() {
    let mut host = Host::new();
    let (first, first_sprite) = host.layer_with_sprites(0, 1);
    let (second, _) = host.layer_with_sprites(10, 1);
    let tint = LayerColor::tint(Color::rgb(0.5, 0.5, 0.5));
    let other = LayerColor::tint(Color::rgb(0.25, 0.25, 0.25));
    host.renderer.set_layer_color(first, tint).expect("color");
    host.renderer.set_layer_color(second, other).expect("color");
    assert_eq!(host.frame().colors, [tint, other], "first extraction");

    // Rebuilding the first run copies the second out of the old tail.
    host.renderer
        .update_sprite(
            first_sprite[0],
            SpriteMutation::new().position(vec2(3.0, 0.0)),
        )
        .expect("update");
    host.renderer.set_layer_color(second, tint).expect("color");
    let rebuilt = host.frame();
    assert_eq!(rebuilt.stats.layers_rebuilt, 1);
    assert_eq!(rebuilt.colors, [tint, tint]);
}

#[test]
fn a_changed_layer_sends_only_its_own_vertices() {
    let mut host = Host::new();
    host.layer_with_sprites(0, 4);
    let (_, world) = host.layer_with_sprites(10, 2);
    host.layer_with_sprites(20, 8);
    host.frame();

    host.move_sprite(world[0], 40.0);
    let second = host.frame();

    assert_eq!(
        (second.stats.layers_rebuilt, second.stats.layers_reused),
        (1, 2)
    );
    // Two quads have the same indices wherever they are.
    assert_eq!(kinds(&second, BufferKind::Vertex), [2 * QUAD_VERTEX_BYTES]);
    assert!(kinds(&second, BufferKind::Index).is_empty());
    assert_eq!(
        second.stats.uploaded_vertex_bytes as u64,
        2 * QUAD_VERTEX_BYTES
    );
    host.assert_matches_a_fresh_build();
}

#[test]
fn several_changed_layers_each_send_their_own_vertices() {
    let mut host = Host::new();
    let (_, a) = host.layer_with_sprites(0, 1);
    let (_, b) = host.layer_with_sprites(10, 2);
    host.layer_with_sprites(20, 1);
    let (_, d) = host.layer_with_sprites(30, 3);
    host.frame();

    host.move_sprite(a[0], 40.0);
    host.move_sprite(b[0], 40.0);
    host.move_sprite(d[0], 40.0);
    let second = host.frame();

    assert_eq!(
        kinds(&second, BufferKind::Vertex),
        [
            QUAD_VERTEX_BYTES,
            2 * QUAD_VERTEX_BYTES,
            3 * QUAD_VERTEX_BYTES
        ]
    );
    assert_eq!(second.stats.buffer_uploads, 3);
    host.assert_matches_a_fresh_build();
}

#[test]
fn a_layer_that_changes_size_moves_nothing_else() {
    let mut host = Host::new();
    host.layer_with_sprites(0, 4);
    let (world, sprites) = host.layer_with_sprites(10, 2);
    host.layer_with_sprites(20, 8);
    host.frame();

    let image = host
        .renderer
        .create_image(ImageData::rgba8(2, 2, vec![255; 16]).expect("image"))
        .expect("image");
    let added = host
        .renderer
        .create_sprite(SpriteSource::Image(image), SpriteInit::new(world))
        .expect("sprite");
    let grown = host.frame();
    assert_eq!(
        (grown.stats.layers_rebuilt, grown.stats.layers_reused),
        (1, 2)
    );
    assert_eq!(kinds(&grown, BufferKind::Vertex), [3 * QUAD_VERTEX_BYTES]);
    assert_eq!(kinds(&grown, BufferKind::Index), [3 * 6 * 2]);
    host.assert_matches_a_fresh_build();

    host.renderer.destroy_item(added).expect("destroy");
    host.renderer.destroy_item(sprites[0]).expect("destroy");
    let shrunk = host.frame();
    assert_eq!(kinds(&shrunk, BufferKind::Vertex), [QUAD_VERTEX_BYTES]);
    assert_eq!(kinds(&shrunk, BufferKind::Index), [6 * 2]);
    host.assert_matches_a_fresh_build();
}

#[test]
fn a_layer_with_nothing_to_draw_gives_its_memory_back() {
    let mut host = Host::new();
    let (_, sprites) = host.layer_with_sprites(0, 2);
    host.layer_with_sprites(10, 1);
    host.frame();
    let slot = host.cache.runs[0].slot;

    // Hidden items stay in the draw order, so the run stays and draws nothing.
    for &sprite in &sprites {
        host.renderer
            .update_sprite(sprite, SpriteMutation::new().visible(false))
            .expect("hide");
    }
    let hidden = host.frame();
    assert_eq!(kinds(&hidden, BufferKind::Vertex), [0]);
    assert_eq!(kinds(&hidden, BufferKind::Index), [0]);
    assert!(host.frame().replaced.is_empty(), "only once");
    host.assert_matches_a_fresh_build();

    // With no items at all the layer has no run, and its slot goes.
    for sprite in sprites {
        host.renderer.destroy_item(sprite).expect("destroy");
    }
    assert_eq!(host.frame().released, [slot]);
    host.assert_matches_a_fresh_build();
    host.assert_slots_are_unique();
}

#[test]
fn adding_a_layer_below_the_others_sends_only_it() {
    let mut host = Host::new();
    host.layer_with_sprites(10, 4);
    host.layer_with_sprites(20, 8);
    host.frame();
    let slots: Vec<_> = host.cache.runs.iter().map(|run| run.slot).collect();

    host.layer_with_sprites(0, 1);
    let added = host.frame();

    assert_eq!(
        (added.stats.layers_rebuilt, added.stats.layers_reused),
        (1, 2)
    );
    assert_eq!(kinds(&added, BufferKind::Vertex), [QUAD_VERTEX_BYTES]);
    assert_eq!(host.cache.runs[1].slot, slots[0]);
    assert_eq!(host.cache.runs[2].slot, slots[1]);
    host.assert_matches_a_fresh_build();
    host.assert_slots_are_unique();
}

#[test]
fn a_destroyed_layer_releases_its_slot_for_the_next_one() {
    let mut host = Host::new();
    let (below, _) = host.layer_with_sprites(0, 1);
    host.layer_with_sprites(10, 1);
    host.frame();
    let slot = host.cache.runs[0].slot;

    host.renderer.destroy_layer(below).expect("destroy");
    let destroyed = host.frame();
    assert_eq!(destroyed.released, [slot]);
    assert!(destroyed.replaced.is_empty());
    assert!(!host.gpu.contains_key(&slot));

    host.layer_with_sprites(20, 1);
    let added = host.frame();
    assert!(added.released.is_empty());
    assert_eq!(host.cache.runs[1].slot, slot);
    host.assert_matches_a_fresh_build();
    host.assert_slots_are_unique();
}

#[test]
fn a_layer_of_the_same_size_can_change_its_number_of_batches() {
    let mut host = Host::new();
    let (_, sprites) = host.layer_with_sprites(0, 3);
    let (top, _) = host.layer_with_sprites(10, 1);
    let tint = LayerColor::tint(Color::rgb(0.5, 0.5, 0.5));
    host.renderer.set_layer_color(top, tint).expect("color");
    assert_eq!(host.frame().stats.batches, 2);

    // Another picture in the middle splits one batch into three.
    let image = host
        .renderer
        .create_image(ImageData::rgba8(2, 2, vec![0; 16]).expect("image"))
        .expect("image");
    host.renderer
        .update_sprite(
            sprites[1],
            SpriteMutation::new().source(SpriteSource::Image(image)),
        )
        .expect("update");
    let split = host.frame();

    assert_eq!(split.stats.batches, 4);
    assert_eq!(kinds(&split, BufferKind::Vertex).len(), 1);
    assert_eq!(split.colors[3], tint, "the top layer keeps its batch");
    host.assert_matches_a_fresh_build();

    // The next frame finds every run's batches where it left them.
    let top_moved = Transform2D::translation(vec2(5.0, 0.0));
    host.renderer
        .set_layer_transform(top, top_moved)
        .expect("transform");
    let moved = host.frame();
    assert_eq!(moved.stats.layers_rebuilt, 0);
    assert_eq!(
        moved.transforms[3],
        LayerTransform::from_transform(top_moved)
    );
    assert_eq!(moved.transforms[0], LayerTransform::IDENTITY);
}

/// A small generator, so a failing sequence can be replayed from its seed.
struct Sequence(u64);

impl Sequence {
    fn below(&mut self, limit: usize) -> usize {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1);
        ((self.0 >> 33) as usize) % limit
    }
}

#[test]
fn the_buffers_stay_right_through_any_sequence_of_changes() {
    for seed in 0..20 {
        let mut host = Host::new();
        let mut random = Sequence(seed);
        let images: Vec<_> = (0..3)
            .map(|shade| {
                host.renderer
                    .create_image(ImageData::rgba8(2, 2, vec![shade * 80; 16]).expect("image"))
                    .expect("image")
            })
            .collect();
        // Layers 2 and 3 share a priority, so they interleave as several runs.
        let layers: Vec<_> = [0, 10, 20, 20, 30]
            .into_iter()
            .map(|priority| {
                host.renderer
                    .create_layer(LayerConfig { priority })
                    .expect("layer")
            })
            .collect();
        let mut sprites: Vec<ItemId> = Vec::new();
        for _ in 0..200 {
            // Mostly one change a frame, the usual case the cache optimizes.
            for _ in 0..1 + random.below(3) {
                let sprite = (!sprites.is_empty()).then(|| sprites[random.below(sprites.len())]);
                let layer = layers[random.below(layers.len())];
                let image = images[random.below(images.len())];
                let x = random.below(90) as f32;
                let z = random.below(5) as i32;
                let mutation = match random.below(10) {
                    0..=3 => SpriteMutation::new().position(vec2(x, 9.0)),
                    4 => SpriteMutation::new().source(SpriteSource::Image(image)),
                    // Off the screen culls it, which changes its run's size.
                    5 => SpriteMutation::new().position(vec2(1000.0, 9.0)),
                    6 => SpriteMutation::new().visible(x < 45.0),
                    7 => SpriteMutation::new().z(z),
                    8 => {
                        let init = SpriteInit::new(layer).position(vec2(x, 9.0)).z(z);
                        sprites.push(
                            host.renderer
                                .create_sprite(SpriteSource::Image(image), init)
                                .expect("sprite"),
                        );
                        continue;
                    }
                    _ => {
                        if let Some(sprite) = sprite {
                            host.renderer.destroy_item(sprite).expect("destroy");
                            sprites.retain(|&other| other != sprite);
                        }
                        continue;
                    }
                };
                if let Some(sprite) = sprite {
                    host.renderer
                        .update_sprite(sprite, mutation)
                        .expect("update");
                }
            }
            if random.below(20) == 0 {
                let layer = layers[random.below(layers.len())];
                // Within the half screen a moved layer's cached run keeps
                // what it culled against (ADR 0046); past it a fresh build
                // would rightly differ until the layer is extracted again.
                let transform = Transform2D::translation(vec2(random.below(40) as f32 - 20.0, 0.0));
                host.renderer
                    .set_layer_transform(layer, transform)
                    .expect("transform");
            }
            if random.below(40) == 0 {
                // A reset: what the buffers hold can no longer be trusted.
                host.cache.forget();
                for (vertices, indices) in host.gpu.values_mut() {
                    vertices.fill(0xAA);
                    indices.fill(0xAA);
                }
            }
            if random.below(20) == 0 {
                host.renderer.prewarm(&SpriteSource::Image(images[0]));
            }
            if random.below(40) == 0 {
                host.residency
                    .forget_all_after_context_loss(&mut host.texture_scratch);
            }
            host.frame();
            host.assert_matches_a_fresh_build();
            host.assert_slots_are_unique();
        }
    }
}

#[test]
fn runs_whose_textures_left_the_gpu_are_extracted_again() {
    let mut host = Host::new();
    host.layer_with_sprites(0, 1);
    host.frame();

    host.residency
        .forget_all_after_context_loss(&mut host.texture_scratch);
    let again = host.frame();

    assert_eq!(again.stats.layers_rebuilt, 1);
}

#[test]
fn culled_items_are_counted_on_reused_frames_too() {
    let mut host = Host::new();
    let (_, items) = host.layer_with_sprites(0, 3);
    host.renderer
        .update_sprite(items[2], SpriteMutation::new().position(vec2(5_000.0, 0.0)))
        .expect("move");
    let first = host.frame();
    assert_eq!(first.stats.culled_items, 1);
    assert_eq!(first.stats.extracted_primitives.quads, 2);

    let second = host.frame();
    assert_eq!(second.stats.layers_reused, 1);
    assert_eq!(
        second.stats.culled_items, 1,
        "the reused run still culls it"
    );
}

#[test]
fn forgetting_sends_everything_again_and_releases_the_old_slots() {
    let mut host = Host::new();
    host.layer_with_sprites(0, 2);
    host.layer_with_sprites(10, 1);
    host.frame();
    let old: Vec<_> = host.cache.runs.iter().map(|run| run.slot).collect();

    host.cache.forget();
    let next = host.frame();

    assert_eq!(next.stats.layers_rebuilt, 2);
    assert_eq!(
        kinds(&next, BufferKind::Vertex),
        [2 * QUAD_VERTEX_BYTES, QUAD_VERTEX_BYTES]
    );
    let mut released = next.released.clone();
    released.sort();
    assert_eq!(released, old);
    host.assert_matches_a_fresh_build();
    host.assert_slots_are_unique();
}

#[test]
fn a_frame_built_but_never_applied_is_sent_again_whole() {
    let mut host = Host::new();
    let (_, sprites) = host.layer_with_sprites(0, 2);
    host.layer_with_sprites(10, 1);
    host.frame();

    // A host that stops after building the frame: its geometry reaches no buffer.
    host.move_sprite(sprites[0], 40.0);
    let context = RendererOutputContext::from_projection_fit(
        host.renderer
            .viewport()
            .fit_to_physical_output(uvec2(100, 100)),
    );
    begin_render_frame(&mut host.renderer, context, &mut host.runs);
    host.cache
        .build_frame(
            &host.runs,
            &mut RendererRunSource::new(&mut host.renderer, context),
            &host.planner,
            &host.residency,
        )
        .expect("frame");
    host.cache.release_snapshots();

    let next = host.frame();

    assert_eq!(next.stats.layers_rebuilt, 2);
    assert_eq!(kinds(&next, BufferKind::Vertex).len(), 2);
    host.assert_matches_a_fresh_build();
    host.assert_slots_are_unique();
}

#[test]
fn prewarm_geometry_takes_a_slot_only_while_requested() {
    let mut host = Host::new();
    let (_, _) = host.layer_with_sprites(0, 1);
    let image = host
        .renderer
        .create_image(ImageData::rgba8(2, 2, vec![255; 16]).expect("image"))
        .expect("image");
    host.frame();

    host.renderer.prewarm(&SpriteSource::Image(image));
    let warming = host.frame();
    assert_eq!(warming.stats.layers_reused, 1);
    assert_eq!(kinds(&warming, BufferKind::Vertex).len(), 1);
    let slot = warming.replaced[0].0;

    let done = host.frame();
    assert_eq!(done.released, [slot]);
    assert!(done.replaced.is_empty());
    assert_eq!(done.stats.batches, 1);
}

#[test]
fn prewarm_batches_keep_the_general_program() {
    let mut host = Host::new();
    host.layer_with_sprites(0, 1);
    let image = host
        .renderer
        .create_image(ImageData::rgba8(2, 2, vec![255; 16]).expect("image"))
        .expect("image");
    host.frame();

    // White, flat and untransformed like the sprite, but it draws nothing,
    // so it costs no untinted compile and no switch of its own.
    host.renderer.prewarm(&SpriteSource::Image(image));
    let warming = host.frame();
    assert_eq!(warming.stats.batches, 2);
    assert_eq!(
        warming.program_commands,
        [UNTINTED, ShaderVariant::default()]
    );
}

/// Whether a batch still holds its texture's CPU pixels.
fn holds_pixels(batch: &Batch) -> bool {
    match &batch.texture {
        crate::BatchTexture::Image(snapshot) => !snapshot.pixels.is_empty(),
        crate::BatchTexture::Indexed { indices, palette } => {
            !indices.indices.is_empty() || !palette.pixels.is_empty()
        }
        crate::BatchTexture::GlyphAtlas(page) => !page.pixels.is_empty(),
        crate::BatchTexture::BitmapFontPage(page) => !page.pixels.is_empty(),
    }
}

#[test]
fn kept_batches_hold_no_pixels_after_their_frame_whether_rebuilt_or_reused() {
    let mut host = Host::new();
    let (_, moving) = host.layer_with_sprites(0, 2);
    host.layer_with_sprites(10, 1);
    let first = host.frame();
    assert_eq!(first.stats.layers_rebuilt, 2);
    assert!(!host.cache.frame.batches.iter().any(holds_pixels));

    host.move_sprite(moving[0], 30.0);
    let next = host.frame();
    assert_eq!(
        (next.stats.layers_rebuilt, next.stats.layers_reused),
        (1, 1)
    );
    assert!(!host.cache.frame.batches.iter().any(holds_pixels));
}

#[test]
fn a_rebuilt_run_holds_its_pixels_until_the_frame_is_released() {
    let mut host = Host::new();
    host.layer_with_sprites(0, 1);
    let context = RendererOutputContext::from_projection_fit(
        host.renderer
            .viewport()
            .fit_to_physical_output(uvec2(100, 100)),
    );
    begin_render_frame(&mut host.renderer, context, &mut host.runs);
    let frame = host
        .cache
        .build_frame(
            &host.runs,
            &mut RendererRunSource::new(&mut host.renderer, context),
            &host.planner,
            &host.residency,
        )
        .expect("frame");
    // Uploads read the pixels from the batches.
    assert!(frame.batches().iter().all(holds_pixels));
    host.cache.commit_uploaded();
    host.cache.release_snapshots();
    assert!(!host.cache.frame.batches.iter().any(holds_pixels));
}

/// A batch byte limit a quad (284 bytes) fits under and a five-vertex mesh
/// (358 bytes) does not.
const BYTES_FOR_A_QUAD: usize = 300;

impl Host {
    /// A host whose batch limit a five-vertex mesh exceeds.
    fn with_small_batches() -> Self {
        let mut host = Host::new();
        host.planner = BatchPlanner::new(GlCapabilities::webgl1(
            GlLimits::baseline_2d().with_max_geometry_bytes_per_batch(BYTES_FOR_A_QUAD),
        ))
        .expect("planner");
        host
    }

    /// A five-vertex mesh drawn over `layer`'s sprites.
    fn add_too_large_mesh(&mut self, layer: LayerId) -> ItemId {
        let image = self
            .renderer
            .create_image(ImageData::rgba8(2, 2, vec![255; 16]).expect("image"))
            .expect("image");
        let vertex = |x: f32, y: f32| MeshVertex::new(vec2(x, y), vec2(0.0, 0.0), Color::WHITE);
        let geometry = MeshGeometry::indexed_triangles(
            vec![
                vertex(5.0, 0.0),
                vertex(10.0, 4.0),
                vertex(8.0, 10.0),
                vertex(2.0, 10.0),
                vertex(0.0, 4.0),
            ],
            vec![0, 1, 2, 0, 2, 3, 0, 3, 4],
        )
        .expect("geometry");
        self.renderer
            .create_mesh(MeshInit::new(layer, MeshSource::Image(image), geometry).z(10))
            .expect("mesh")
    }

    /// Build a frame and stop there, as a host does when planning fails.
    fn build_only(&mut self) -> anyhow::Result<()> {
        let context = RendererOutputContext::from_projection_fit(
            self.renderer
                .viewport()
                .fit_to_physical_output(uvec2(100, 100)),
        );
        begin_render_frame(&mut self.renderer, context, &mut self.runs);
        self.cache
            .build_frame(
                &self.runs,
                &mut RendererRunSource::new(&mut self.renderer, context),
                &self.planner,
                &self.residency,
            )
            .map(|_| ())
    }

    fn assert_frame_is_empty(&self) {
        assert!(self.cache.frame.vertices().is_empty());
        assert!(self.cache.frame.indices().is_empty());
        assert!(self.cache.frame.batches().is_empty());
    }
}

#[test]
fn a_run_that_fails_after_a_quad_fails_the_frame_and_the_next_one_plans_whole() {
    let mut host = Host::with_small_batches();
    let (layer, _) = host.layer_with_sprites(0, 1);
    host.layer_with_sprites(10, 1);
    host.frame();

    // The runs line up with the cached ones: the first is rebuilt in place.
    let mesh = host.add_too_large_mesh(layer);
    let error = host.build_only().expect_err("the mesh is over the limit");
    assert!(
        error.to_string().contains("per-batch geometry"),
        "{error:#}"
    );
    host.assert_frame_is_empty();

    host.renderer.destroy_item(mesh).expect("destroy");
    let next = host.frame();
    assert_eq!(next.stats.layers_rebuilt, 2);
    host.assert_matches_a_fresh_build();
    host.assert_slots_are_unique();
}

#[test]
fn a_new_run_that_fails_after_a_quad_fails_the_frame_and_the_next_one_plans_whole() {
    let mut host = Host::with_small_batches();
    host.layer_with_sprites(0, 1);
    host.layer_with_sprites(10, 1);
    host.frame();

    // A layer between the two: the runs are rearranged.
    let (between, _) = host.layer_with_sprites(5, 1);
    let mesh = host.add_too_large_mesh(between);
    let error = host.build_only().expect_err("the mesh is over the limit");
    assert!(
        error.to_string().contains("per-batch geometry"),
        "{error:#}"
    );
    host.assert_frame_is_empty();

    host.renderer.destroy_item(mesh).expect("destroy");
    let next = host.frame();
    assert_eq!(next.stats.layers_rebuilt, 3);
    host.assert_matches_a_fresh_build();
    host.assert_slots_are_unique();
}

impl Host {
    /// Every buffer the host holds belongs to a run or to the prewarm
    /// geometry: none was left behind by a slot the cache forgot.
    fn assert_no_buffers_left_behind(&self) {
        let mut live: Vec<_> = self.cache.runs.iter().map(|run| run.slot).collect();
        live.extend(self.cache.prewarm_slot);
        let mut left_behind: Vec<_> = self
            .gpu
            .keys()
            .filter(|slot| !live.contains(slot))
            .collect();
        left_behind.sort();
        assert!(
            left_behind.is_empty(),
            "buffers of unused slots: {left_behind:?}"
        );
    }
}

#[test]
fn a_frame_that_fails_while_rearranging_gives_back_every_slot() {
    let mut host = Host::with_small_batches();
    let (first, _) = host.layer_with_sprites(0, 1);
    let (last, _) = host.layer_with_sprites(10, 1);
    host.frame();
    host.assert_no_buffers_left_behind();

    // The first run goes, so the runs are rearranged; the last one is found
    // and rebuilt, and fails.
    host.renderer.destroy_layer(first).expect("destroy");
    let mesh = host.add_too_large_mesh(last);
    host.build_only().expect_err("the mesh is over the limit");

    host.renderer.destroy_item(mesh).expect("destroy");
    host.frame();
    host.assert_matches_a_fresh_build();
    host.assert_slots_are_unique();
    host.assert_no_buffers_left_behind();
}

#[test]
fn a_frame_that_fails_after_a_forget_still_releases_what_was_forgotten() {
    let mut host = Host::with_small_batches();
    let (layer, _) = host.layer_with_sprites(0, 1);
    host.layer_with_sprites(10, 1);
    host.frame();

    host.cache.forget();
    let mesh = host.add_too_large_mesh(layer);
    host.build_only().expect_err("the mesh is over the limit");

    host.renderer.destroy_item(mesh).expect("destroy");
    host.renderer.destroy_layer(layer).expect("destroy");
    host.frame();
    host.assert_matches_a_fresh_build();
    host.assert_slots_are_unique();
    host.assert_no_buffers_left_behind();
}

#[test]
fn failing_frames_one_after_another_release_each_slot_once() {
    let mut host = Host::with_small_batches();
    let (layer, _) = host.layer_with_sprites(0, 1);
    host.layer_with_sprites(10, 1);
    host.frame();

    host.cache.forget();
    let mesh = host.add_too_large_mesh(layer);
    for _ in 0..8 {
        host.build_only().expect_err("the mesh is over the limit");
        // Every slot it holds is one the allocator handed out.
        assert!(host.cache.released.len() <= host.cache.slots.next as usize);
    }

    host.renderer.destroy_item(mesh).expect("destroy");
    host.frame();
    host.assert_matches_a_fresh_build();
    host.assert_slots_are_unique();
    host.assert_no_buffers_left_behind();
}

#[test]
fn a_frame_never_applied_that_reused_a_released_slot_releases_it_once() {
    let mut host = Host::new();
    let (first, _) = host.layer_with_sprites(0, 1);
    host.layer_with_sprites(10, 1);
    host.frame();

    // The first run goes and a new one after the last takes its slot, in a
    // frame the host builds but never applies.
    host.renderer.destroy_layer(first).expect("destroy");
    host.layer_with_sprites(20, 1);
    host.build_only().expect("frame");
    host.cache.release_snapshots();

    host.frame();
    host.assert_matches_a_fresh_build();
    host.assert_slots_are_unique();
    host.assert_no_buffers_left_behind();
}

#[test]
fn a_new_residency_has_every_kept_run_checked_again() {
    let mut host = Host::new();
    host.layer_with_sprites(0, 2);
    host.layer_with_sprites(10, 1);
    host.frame();
    // The runs written by the first frame are checked, and found resident.
    let steady = host.frame();
    assert_eq!(steady.stats.layers_rebuilt, 0);

    // A host that starts over with a new residency, which holds nothing.
    host.residency = TextureResidency::new();
    let next = host.frame();
    assert_eq!(next.stats.layers_rebuilt, 2);
    host.assert_matches_a_fresh_build();
}

impl Host {
    /// A level and its bullets share a priority, and the level's sprites
    /// draw on both sides of the bullet's, so the runs are the level's
    /// first, the bullets', and the level's second. Returns the level's
    /// sprites, one per run, and the bullet.
    fn split_level(&mut self, second: SpriteSource) -> (LayerId, [ItemId; 2], ItemId) {
        let image = self
            .renderer
            .create_image(ImageData::rgba8(2, 2, vec![255; 16]).expect("image"))
            .expect("image");
        let level = self
            .renderer
            .create_layer(LayerConfig { priority: 0 })
            .expect("layer");
        let bullets = self
            .renderer
            .create_layer(LayerConfig { priority: 0 })
            .expect("layer");
        let mut sprite = |layer, source, z| {
            self.renderer
                .create_sprite(source, SpriteInit::new(layer).z(z))
                .expect("sprite")
        };
        let first = sprite(level, SpriteSource::Image(image), 0);
        let bullet = sprite(bullets, SpriteSource::Image(image), 1);
        let second = sprite(level, second, 2);
        (level, [first, second], bullet)
    }
}

/// The runs of the level of `Host::split_level`.
const LEVEL_RUNS: [usize; 2] = [0, 2];

#[test]
fn a_changed_split_layer_has_all_its_runs_extracted_first_one_first() {
    let mut host = Host::new();
    let image = host
        .renderer
        .create_image(ImageData::rgba8(2, 2, vec![255; 16]).expect("image"))
        .expect("image");
    let (_, [_, second], bullet) = host.split_level(SpriteSource::Image(image));
    host.frame();
    assert_eq!(host.extracted, [0, 1, 2]);

    // A change to the level's second run alone restamps all of its runs.
    host.move_sprite(second, 20.0);
    let changed = host.frame();
    assert_eq!(host.extracted, LEVEL_RUNS);
    assert_eq!(changed.stats.layers_rebuilt, 2);

    // So does a change to where its runs end: the bullet moving above the
    // level joins them into one, extracted with the bullets' changed run.
    host.renderer
        .update_sprite(bullet, SpriteMutation::new().z(3))
        .expect("update");
    host.frame();
    assert_eq!(host.extracted, [0, 1]);
    host.assert_matches_a_fresh_build();
}

#[test]
fn a_split_layer_still_loading_has_all_its_runs_extracted_every_frame_first_one_first() {
    let mut runtime = RuntimeBuilder::new().expect("runtime");
    let mut assets = runtime.take_assets().expect("assets");
    // Kept open, so the load stays pending.
    let _channels = assets.load_channels().expect("channels");
    let late = assets.load_image("late.png");
    let mut host = Host::new();
    host.renderer = runtime
        .take_renderer(RendererConfig {
            viewport: ViewportConfig::stretch(uvec2(100, 100)),
            ..RendererConfig::default()
        })
        .expect("renderer");
    host.split_level(SpriteSource::Image(late));
    host.frame();
    assert_eq!(host.extracted, [0, 1, 2]);

    // The level waits for its file: it is extracted again every frame, its
    // first run first, which keeps it waiting.
    for _ in 0..3 {
        host.frame();
        assert_eq!(host.extracted, LEVEL_RUNS);
    }
}
