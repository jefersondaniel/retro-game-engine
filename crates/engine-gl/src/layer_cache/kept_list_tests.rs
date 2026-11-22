//! Frames planned from a run list kept from frame to frame (ADR 0082) against
//! frames planned the way they were before it.
//!
//! Three hosts plan the same scene, changed the same way before each frame:
//! - **kept** keeps its `RunList` and its `LayerRunCache`, as hosts do, so
//!   the list is updated in place and the cache looks at the runs it names;
//! - **listed** keeps its cache but lists every frame into a new `RunList`,
//!   so the cache compares every run, as it did before lists were kept;
//! - **fresh** plans every frame from scratch, with a new list and a new
//!   cache.
//!
//! Frame by frame, kept and listed must plan the same thing: the same runs
//! reused and rebuilt, the same batches, buffer actions and statistics. And
//! what kept draws, read back from the buffers its actions fill, must be what
//! fresh draws. Scenes keep every item well inside the view, so that culling,
//! which a kept run does against the view it was extracted for, drops nothing
//! in either.

use std::collections::HashMap;

use engine_core::host::{begin_render_frame, RendererOutputContext, RunList};
use engine_core::uvec2;

mod scene;

use scene::*;

use super::tests::{apply_actions, resolve_draws, GpuBuffers, ResolvedDraw};
use super::*;
use crate::test_support::drawable_target;
use crate::{
    BatchTextureKey, BufferAction, BufferKind, DrawableFrameIndex, GeometrySlot, GlCapabilities,
    GlClearColor, GlLimits, SubmissionPlanner, SubmissionScratch, TextureResidencyPolicy,
    TextureResidencyScratch, TextureResidentBudget,
};

#[derive(Debug, Clone, Copy, PartialEq)]
enum Planning {
    Kept,
    Listed,
    Fresh,
}

/// What one host planned for a frame, in terms that compare across
/// renderers: textures by the order the host first drew them.
#[derive(Debug, PartialEq)]
struct Planned {
    /// Reused, rebuilt and culled runs, and the frame's other statistics.
    stats: String,
    batches: Vec<String>,
    /// The parts of each batch that depend on when its run was built: its
    /// slot and the texture revisions it was built at.
    batch_placement: Vec<String>,
    replaced: Vec<(GeometrySlot, BufferKind, u64)>,
    released: Vec<GeometrySlot>,
    draws: Vec<ResolvedDraw>,
}

struct Host {
    world: World,
    planning: Planning,
    planner: BatchPlanner,
    cache: LayerRunCache,
    runs: RunList,
    residency: TextureResidency,
    texture_scratch: TextureResidencyScratch,
    submission_scratch: SubmissionScratch,
    gpu: GpuBuffers,
    frame: u64,
    textures: HashMap<u64, usize>,
    policy: TextureResidencyPolicy,
}

impl Host {
    fn new(planning: Planning, policy: TextureResidencyPolicy) -> Self {
        Self {
            world: World::new(),
            planning,
            planner: BatchPlanner::new(GlCapabilities::webgl1(GlLimits::baseline_2d()))
                .expect("planner"),
            cache: LayerRunCache::new(),
            runs: RunList::new(),
            residency: TextureResidency::new(),
            texture_scratch: TextureResidencyScratch::new(),
            submission_scratch: SubmissionScratch::new(),
            gpu: GpuBuffers::new(),
            frame: 0,
            textures: HashMap::new(),
            policy,
        }
    }

    fn plan(&mut self, end: FrameEnd) -> Option<Planned> {
        self.frame += 1;
        if end == FrameEnd::ContextLost {
            self.cache.forget();
            self.residency
                .forget_all_after_context_loss(&mut self.texture_scratch);
            self.gpu.clear();
        }
        if end == FrameEnd::ResidentsLost {
            self.residency
                .forget_all_after_context_loss(&mut self.texture_scratch);
        }
        if end == FrameEnd::Repeated {
            self.world.renderer.repeat_frame();
        }
        engine_core::host::take_repeat_request(&mut self.world.renderer);
        if self.planning != Planning::Kept {
            self.runs = RunList::new();
        }
        if self.planning == Planning::Fresh {
            self.cache = LayerRunCache::new();
        }
        let context = RendererOutputContext::from_projection_fit(
            self.world
                .renderer
                .viewport()
                .fit_to_physical_output(uvec2(VIEW, VIEW)),
        );
        begin_render_frame(&mut self.world.renderer, context, &mut self.runs);
        if end == FrameEnd::ListedOnly {
            return None;
        }
        let frame = self
            .cache
            .build_frame(
                &self.runs,
                &mut RendererRunSource::new(&mut self.world.renderer, context),
                &self.planner,
                &self.residency,
            )
            .expect("frame");
        let stats = frame.stats();
        let stats = format!(
            "reused {} rebuilt {} culled {} primitives {:?} batches {} vertex bytes {} index bytes {} geometry bytes {}",
            stats.layers_reused,
            stats.layers_rebuilt,
            stats.culled_items,
            stats.extracted_primitives,
            stats.batches,
            stats.uploaded_vertex_bytes,
            stats.uploaded_index_bytes,
            stats.total_geometry_bytes,
        );
        let mut batches = Vec::new();
        let mut batch_placement = Vec::new();
        for batch in frame.batches() {
            let key = &batch.key;
            let (textures, revisions) = texture_key(&mut self.textures, &key.texture);
            let (sampled, sampled_revisions) =
                texture_key(&mut self.textures, &batch.texture.key());
            batches.push(format!(
                "{textures:?} {sampled:?} {:?} quads {} vertices {} indices {} {:?} {:?} {:?} {:?} {:?}",
                (key.filter, key.shader, key.wrap, key.path, key.state),
                batch.quad_count,
                batch.vertex_count,
                batch.index_count,
                batch.transform,
                batch.color,
                batch.repeat_rect,
                batch.repeat_seams,
                batch.program(),
            ));
            batch_placement.push(format!(
                "{:?} at {} {} revisions {revisions:?} {sampled_revisions:?}",
                batch.geometry, batch.start_vertex, batch.start_index,
            ));
        }
        let submission = SubmissionPlanner::new()
            .plan_frame_into(
                drawable_target(VIEW, VIEW),
                Some(GlClearColor::rgba(0.0, 0.0, 0.0, 1.0)),
                frame,
                &mut self.submission_scratch,
            )
            .expect("submission");
        let actions = submission.buffer_upload_plan().actions();
        let replaced = actions
            .iter()
            .filter_map(|action| match *action {
                BufferAction::Replace {
                    slot, kind, bytes, ..
                } => Some((slot, kind, bytes.get())),
                BufferAction::Release { .. } => None,
            })
            .collect();
        let released = actions
            .iter()
            .filter_map(|action| match *action {
                BufferAction::Release { slot } => Some(slot),
                BufferAction::Replace { .. } => None,
            })
            .collect();
        if end == FrameEnd::NotApplied {
            self.submission_scratch.clear();
            self.cache.release_snapshots();
            return Some(Planned {
                stats,
                batches,
                batch_placement,
                replaced,
                released,
                draws: Vec::new(),
            });
        }
        apply_actions(&mut self.gpu, actions, frame);
        let draws = resolve_draws(&self.gpu, frame);
        let textures = self
            .residency
            .plan_submission_drawable_batches_into(
                DrawableFrameIndex::new(self.frame),
                frame,
                submission.drawable_batches(),
                &self.policy,
                &mut self.texture_scratch,
            )
            .expect("textures");
        let applied = if end == FrameEnd::TexturesNotApplied {
            textures.applied_prefix(0)
        } else {
            textures.all_actions_applied()
        };
        self.residency
            .commit_applied_texture_actions(&self.texture_scratch, applied);
        self.residency.commit_planned_frame(&self.texture_scratch);
        self.residency
            .discard_unapplied_texture_actions(&mut self.texture_scratch);
        self.texture_scratch.clear();
        self.submission_scratch.clear();
        self.cache.commit_uploaded();
        self.cache.release_snapshots();
        Some(Planned {
            stats,
            batches,
            batch_placement,
            replaced,
            released,
            draws,
        })
    }
}

/// The textures of `key` by the order a host first drew them, and their
/// revisions apart.
fn texture_key(
    textures: &mut HashMap<u64, usize>,
    key: &BatchTextureKey,
) -> (Vec<usize>, Vec<u64>) {
    let mut texture = |id: u64| {
        let next = textures.len();
        *textures.entry(id).or_insert(next)
    };
    match *key {
        BatchTextureKey::Image { id, revision } => (vec![0, texture(id)], vec![revision]),
        BatchTextureKey::Indexed {
            id,
            revision,
            palette_page,
            palette_revision,
        } => (
            vec![1, texture(id), texture(palette_page)],
            vec![revision, palette_revision],
        ),
        BatchTextureKey::GlyphAtlas { id, version } => (vec![2, texture(id)], vec![version]),
        BatchTextureKey::BitmapFontPage {
            font_id,
            page_id,
            revision,
        } => (vec![3, texture(font_id), page_id as usize], vec![revision]),
    }
}

/// Plan `frames` frames of `changes` in the three hosts and compare them.
fn compare_hosts(changes: impl FnMut(u64, usize) -> (Vec<Change>, FrameEnd), frames: u64) {
    compare_hosts_with(TextureResidencyPolicy::default(), changes, frames);
}

fn compare_hosts_with(
    policy: TextureResidencyPolicy,
    mut changes: impl FnMut(u64, usize) -> (Vec<Change>, FrameEnd),
    frames: u64,
) {
    let mut hosts = [
        Host::new(Planning::Kept, policy),
        Host::new(Planning::Listed, policy),
        Host::new(Planning::Fresh, policy),
    ];
    for frame in 0..frames {
        let (changes, end) = changes(frame, hosts[0].world.items.len());
        for host in &mut hosts {
            for &change in &changes {
                host.world.change(change);
            }
        }
        let [kept, listed, fresh] = &mut hosts;
        let planned_kept = kept.plan(end);
        let planned_listed = listed.plan(end);
        let planned_fresh = fresh.plan(end);
        let context = || format!("frame {frame}, {end:?}, after {changes:?}");
        assert_eq!(planned_kept, planned_listed, "{}", context());
        if let (Some(kept), Some(fresh)) = (planned_kept, planned_fresh) {
            assert_eq!(kept.batches, fresh.batches, "{}", context());
            assert_eq!(kept.draws, fresh.draws, "{}", context());
        }
    }
}

#[test]
fn a_kept_list_plans_what_a_new_list_plans_and_draws_what_planning_afresh_draws() {
    for seed in SEEDS {
        random_frames(seed, TextureResidencyPolicy::default());
    }
}

/// With room for few textures, residents are evicted and uploaded again all
/// the time, under runs the list does not name.
#[test]
fn a_kept_list_follows_textures_evicted_under_kept_runs() {
    for seed in SEEDS {
        random_frames(
            seed,
            TextureResidencyPolicy::new(TextureResidentBudget::bytes(SMALL_RESIDENT_BUDGET)),
        );
    }
}

/// Enough for a few of the scene's textures at once.
const SMALL_RESIDENT_BUDGET: u64 = 512;

fn random_frames(seed: u64, policy: TextureResidencyPolicy) {
    let mut random = Random(seed);
    compare_hosts_with(
        policy,
        |frame, items| {
            if frame == 0 {
                // Start with something on most layers.
                let changes = (0..LAYERS * 2)
                    .map(|index| Change::CreateSprite {
                        layer: index % LAYERS,
                        source: Source::Image(index % IMAGES),
                        z: (index % 5) as i32,
                        x: random.position(),
                        y: random.position(),
                    })
                    .collect();
                return (changes, FrameEnd::Whole);
            }
            // Steady stretches, where the kept list matters most.
            let count = if random.chance(30) {
                0
            } else {
                random.below(4) + 1
            };
            let changes = (0..count)
                .map(|_| random_change(&mut random, items))
                .collect();
            (changes, random_frame_end(&mut random))
        },
        FRAMES as u64,
    );
}

#[test]
fn a_hidden_layer_draws_on_the_frame_it_is_shown() {
    compare_hosts(
        |frame, _| {
            let changes = match frame {
                0 => vec![
                    Change::CreateSprite {
                        layer: 0,
                        source: Source::Image(0),
                        z: 0,
                        x: 30.0,
                        y: 30.0,
                    },
                    Change::CreateSprite {
                        layer: 4,
                        source: Source::Variant(0),
                        z: 0,
                        x: 50.0,
                        y: 40.0,
                    },
                    Change::ShowLayer {
                        layer: 4,
                        visible: false,
                    },
                ],
                // Hidden for a while, then shown, then hidden and shown on
                // consecutive frames.
                6 | 8 => vec![Change::ShowLayer {
                    layer: 4,
                    visible: true,
                }],
                7 => vec![Change::ShowLayer {
                    layer: 4,
                    visible: false,
                }],
                _ => Vec::new(),
            };
            (changes, FrameEnd::Whole)
        },
        12,
    );
}

#[test]
fn a_layer_emptied_and_filled_again_draws_on_that_frame() {
    compare_hosts(
        |frame, _| {
            let sprite = |x| Change::CreateSprite {
                layer: 2,
                source: Source::Image(1),
                z: 0,
                x,
                y: 60.0,
            };
            let changes = match frame {
                0 => vec![sprite(30.0), sprite(50.0)],
                4 => vec![Change::EmptyLayer { layer: 2 }],
                7 => vec![sprite(70.0)],
                9 => vec![Change::EmptyLayer { layer: 2 }, sprite(40.0)],
                _ => Vec::new(),
            };
            (changes, FrameEnd::Whole)
        },
        12,
    );
}
