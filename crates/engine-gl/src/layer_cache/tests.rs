//! `LayerRunCache` with a real renderer and real batch, submission, buffer
//! and residency plans, applied as a host would apply them.

use engine_core::host::{begin_render_frame, RenderRun, RendererOutputContext, RuntimeBuilder};
use engine_core::{uvec2, vec2};
use engine_core::{
    Color, ImageData, ItemId, LayerColor, LayerConfig, LayerId, Renderer, RendererConfig,
    SpriteInit, SpriteMutation, SpriteSource, Transform2D, ViewportConfig,
};

use super::*;
use crate::test_support::drawable_target;
use crate::{
    BufferAction, BufferCapacityState, BufferKind, DrawableFrameIndex, GlCapabilities,
    GlClearColor, GlLimits, ShaderVariant, StateCommand, SubmissionCommand, SubmissionPlanner,
    SubmissionScratch, TextureResidencyPolicy, TextureResidencyScratch,
};

struct Host {
    renderer: Renderer,
    planner: BatchPlanner,
    cache: LayerRunCache,
    runs: Vec<RenderRun>,
    residency: TextureResidency,
    texture_scratch: TextureResidencyScratch,
    capacity: BufferCapacityState,
    submission_scratch: SubmissionScratch,
    frame: u64,
}

/// What one frame planned.
struct Frame {
    stats: crate::BatchStats,
    uploads: Vec<(BufferKind, u64, u64)>,
    transforms: Vec<LayerTransform>,
    colors: Vec<LayerColor>,
    /// The color and program commands the host receives, in order.
    color_commands: Vec<LayerColor>,
    program_commands: Vec<ShaderVariant>,
    total_vertex_bytes: u64,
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
            runs: Vec::new(),
            residency: TextureResidency::new(),
            texture_scratch: TextureResidencyScratch::new(),
            capacity: BufferCapacityState::new(),
            submission_scratch: SubmissionScratch::new(),
            frame: 0,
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
        let batch_frame = self
            .cache
            .build_frame(
                &self.runs,
                &mut RendererRunSource::new(&mut self.renderer, context),
                &self.planner,
                &self.residency,
            )
            .expect("frame");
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
        let total_vertex_bytes = std::mem::size_of_val(batch_frame.vertices()) as u64;
        let submission = SubmissionPlanner::new()
            .plan_frame_into(
                drawable_target(100, 100),
                GlClearColor::rgba(0.0, 0.0, 0.0, 1.0),
                batch_frame,
                &self.capacity,
                &mut self.submission_scratch,
            )
            .expect("submission");
        let buffer_plan = submission.buffer_upload_plan();
        let uploads = buffer_plan
            .actions()
            .iter()
            .filter_map(|action| match *action {
                BufferAction::UploadSubData {
                    kind,
                    offset,
                    bytes,
                } => Some((kind, offset.get(), bytes.get())),
                BufferAction::Grow { .. } => None,
            })
            .collect();
        self.capacity.commit_applied_buffer_actions(
            buffer_plan.actions(),
            buffer_plan.all_actions_applied(),
        );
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
        assert!(layer_transform_commands >= 1);
        let textures = self
            .residency
            .plan_submission_drawable_batches_into(
                DrawableFrameIndex::new(self.frame),
                batch_frame.batches(),
                submission.drawable_batches(),
                &TextureResidencyPolicy::default(),
                &mut self.texture_scratch,
            )
            .expect("textures");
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
            uploads,
            transforms,
            colors,
            color_commands,
            program_commands,
            total_vertex_bytes,
        }
    }
}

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
    assert!(first.uploads.iter().all(|&(_, offset, _)| offset == 0));
    assert_eq!(first.stats.extracted_primitives.quads, 5);

    let second = host.frame();
    assert_eq!(
        (second.stats.layers_rebuilt, second.stats.layers_reused),
        (0, 2)
    );
    assert!(second.uploads.is_empty());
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
    assert!(moved.uploads.is_empty());
    assert_eq!(moved.transforms.first(), Some(&LayerTransform::IDENTITY));
    assert_eq!(
        moved.transforms.last(),
        Some(&LayerTransform::from_transform(camera))
    );
}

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

    let dark = LayerColor::fade_to(Color::BLACK, 0.5);
    host.renderer.set_layer_color(world, dark).expect("color");
    let faded = host.frame();

    assert_eq!(faded.stats.layers_rebuilt, 0);
    assert!(faded.uploads.is_empty());
    assert_eq!(faded.colors, [LayerColor::identity(), dark]);
    assert_eq!(faded.color_commands, [LayerColor::identity(), dark]);
    assert_eq!(
        faded.program_commands,
        [ShaderVariant::default()],
        "a multiply needs no per-pixel math"
    );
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
    assert!(faded.uploads.is_empty());
    assert_eq!(
        faded.program_commands,
        [ShaderVariant::default(), ShaderVariant::new(false, true)]
    );

    // And back, from the cached batches.
    host.renderer
        .set_layer_color(world, LayerColor::identity())
        .expect("color");
    let restored = host.frame();
    assert_eq!(restored.program_commands, [ShaderVariant::default()]);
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
fn a_changed_layer_uploads_from_its_run_on() {
    let mut host = Host::new();
    host.layer_with_sprites(0, 4);
    let (_, world) = host.layer_with_sprites(10, 2);
    host.layer_with_sprites(20, 1);
    let first = host.frame();

    host.renderer
        .update_sprite(world[0], SpriteMutation::new().position(vec2(40.0, 9.0)))
        .expect("update");
    let second = host.frame();

    assert_eq!(
        (second.stats.layers_rebuilt, second.stats.layers_reused),
        (1, 2)
    );
    let (_, offset, bytes) = second
        .uploads
        .iter()
        .copied()
        .find(|&(kind, _, _)| kind == BufferKind::Vertex)
        .expect("vertex upload");
    // The sky's four quads stay in the buffer; the world and HUD upload.
    assert!(offset > 0);
    assert_eq!(offset + bytes, first.total_vertex_bytes);
    assert_eq!(second.stats.uploaded_vertex_bytes as u64, bytes);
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
fn a_frame_the_host_did_not_upload_is_uploaded_whole_next_time() {
    let mut host = Host::new();
    host.layer_with_sprites(0, 2);
    host.layer_with_sprites(10, 1);
    host.frame();
    host.cache.forget_gpu();

    let next = host.frame();

    assert_eq!(next.stats.layers_rebuilt, 0);
    assert!(next
        .uploads
        .iter()
        .any(|&(kind, offset, _)| kind == BufferKind::Vertex && offset == 0));
}
