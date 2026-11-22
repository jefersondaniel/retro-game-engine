//! Frames planned from a run list kept from frame to frame (ADR 0087) against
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
//! what kept shows, read back from the buffers its actions fill, must be
//! what fresh shows, and every texture upload a host applies must carry its
//! texture's pixels: a kept run whose texture left the GPU and that nobody
//! extracted again has dropped them, and would upload nothing. Only
//! what can show is compared there: a kept run culled against the view it
//! was extracted for, and one that culled nothing is kept wherever its
//! layer goes (ADR 0046), so kept may draw quads off the view that fresh
//! culls. Scenes keep items either well inside the view or far beyond any
//! view a layer can have (`scene::FAR`), and layers move between the two.

use std::collections::HashMap;

use engine_core::host::{begin_render_frame, RendererOutputContext, RunList};
use engine_core::{uvec2, vec2, UVec2, Vec2};

mod scene;

use scene::*;

use super::tests::{
    apply_actions, assert_extracted_in_draw_order, assert_uploads_carry_their_pixels,
    resolve_draws, GpuBuffers, RecordingSource, ResolvedDraw,
};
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
    shown: Vec<ShownQuad>,
}

/// A quad a frame draws where it can show, in draw order.
#[derive(Debug, PartialEq)]
struct ShownQuad {
    /// What its batch draws it with (`Planned::batches`).
    batch: String,
    vertices: Vec<u8>,
    /// Its indices, from its first vertex.
    indices: Vec<u16>,
}

/// The quads of `draws` that meet a view of `view` logical units.
fn shown_quads(batches: &[String], draws: &[ResolvedDraw], view: UVec2) -> Vec<ShownQuad> {
    const FLOAT: usize = std::mem::size_of::<f32>();
    const INDEX: usize = std::mem::size_of::<u16>();
    let quad_bytes = crate::VERTICES_PER_QUAD * crate::FLOATS_PER_VERTEX * FLOAT;
    let mut shown = Vec::new();
    for (batch, draw) in batches.iter().zip(draws) {
        let indices: Vec<u16> = draw
            .indices
            .chunks_exact(INDEX)
            .map(|bytes| u16::from_ne_bytes([bytes[0], bytes[1]]))
            .collect();
        let first_vertex = indices.iter().copied().min().unwrap_or(0);
        for (quad, (vertices, quad_indices)) in draw
            .vertices
            .chunks_exact(quad_bytes)
            .zip(indices.chunks_exact(crate::INDICES_PER_QUAD))
            .enumerate()
        {
            let float = |vertex: usize, component: usize| {
                let start = (vertex * crate::FLOATS_PER_VERTEX + component) * FLOAT;
                f32::from_ne_bytes(vertices[start..start + FLOAT].try_into().expect("float"))
            };
            let transform = draw.transform;
            let corners = (0..crate::VERTICES_PER_QUAD).map(|vertex| {
                let (x, y) = (float(vertex, 0), float(vertex, 1));
                vec2(
                    transform.x[0] * x + transform.x[1] * y + transform.x[2],
                    transform.y[0] * x + transform.y[1] * y + transform.y[2],
                )
            });
            let (min, max) = corners.fold(
                (Vec2::splat(f32::INFINITY), Vec2::splat(f32::NEG_INFINITY)),
                |(min, max), corner| (min.min(corner), max.max(corner)),
            );
            let view = view.as_vec2();
            if max.x <= 0.0 || max.y <= 0.0 || min.x >= view.x || min.y >= view.y {
                continue;
            }
            let start = first_vertex + (quad * crate::VERTICES_PER_QUAD) as u16;
            shown.push(ShownQuad {
                batch: batch.clone(),
                vertices: vertices.to_vec(),
                indices: quad_indices.iter().map(|index| index - start).collect(),
            });
        }
    }
    shown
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
    released_textures: Vec<u64>,
    /// Sampler changes the last planned frame applied.
    sampler_updates: u32,
    /// The runs the last frame extracted, in the order it did.
    extracted: Vec<usize>,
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
            released_textures: Vec::new(),
            sampler_updates: 0,
            extracted: Vec::new(),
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
        // As hosts do: taken first, whether the frame is planned or not.
        let repeat = engine_core::host::take_repeat_request(&mut self.world.renderer);
        if end == FrameEnd::Skipped {
            SubmissionPlanner::new().skip_surface_unavailable(&mut self.submission_scratch);
            self.residency
                .skip_surface_unavailable(&mut self.texture_scratch);
            return None;
        }
        engine_core::host::take_released_textures(
            &mut self.world.renderer,
            &mut self.released_textures,
        );
        self.residency
            .queue_released_textures(&self.released_textures);
        self.released_textures.clear();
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
        self.extracted.clear();
        let frame = self
            .cache
            .build_frame(
                &self.runs,
                &mut RecordingSource {
                    inner: RendererRunSource::new(&mut self.world.renderer, context),
                    extracted: &mut self.extracted,
                },
                &self.planner,
                &self.residency,
            )
            .expect("frame");
        assert_extracted_in_draw_order(&self.extracted);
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
        let submission = if repeat {
            SubmissionPlanner::new().plan_repeat_frame_into(
                drawable_target(VIEW, VIEW),
                frame,
                &mut self.submission_scratch,
            )
        } else {
            SubmissionPlanner::new().plan_frame_into(
                drawable_target(VIEW, VIEW),
                Some(GlClearColor::rgba(0.0, 0.0, 0.0, 1.0)),
                frame,
                &mut self.submission_scratch,
            )
        }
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
                shown: Vec::new(),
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
        self.sampler_updates = textures.stats().sampler_updates;
        let applied = if end == FrameEnd::TexturesNotApplied {
            self.sampler_updates = 0;
            textures.applied_prefix(0)
        } else {
            // A resident check after the frame could not tell: the plan
            // uploads every texture a drawn batch samples, from whatever
            // pixels the batch holds.
            assert_uploads_carry_their_pixels(textures.actions());
            textures.all_actions_applied()
        };
        self.residency
            .commit_applied_texture_actions(&self.texture_scratch, applied);
        self.residency.commit_planned_frame(&self.texture_scratch);
        self.residency
            .discard_unapplied_texture_actions(&mut self.texture_scratch);
        let shown = shown_quads(&batches, &draws, self.world.renderer.viewport().size);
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
            shown,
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
            assert_eq!(kept.shown, fresh.shown, "{}", context());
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

/// A layer that changes to a texture never drawn before, on a frame the
/// game repeats: the frame builds the layer's run but draws none of it, so
/// the texture does not upload, and the run's pixel snapshots are dropped
/// all the same. The next frame that draws must look at the run again.
#[test]
fn a_layer_changed_to_a_new_texture_on_repeated_frames_draws_it_on_the_next() {
    compare_hosts(
        |frame, _| {
            let sprite = |layer, source| Change::CreateSprite {
                layer,
                source,
                z: 0,
                x: 40.0,
                y: 50.0,
            };
            let new_image = |seed, item, index| {
                vec![
                    Change::NewImage { seed },
                    Change::SetSource {
                        item,
                        source: Source::Image(index),
                    },
                ]
            };
            match frame {
                0 => (
                    vec![sprite(1, Source::Image(0)), sprite(5, Source::Image(1))],
                    FrameEnd::Whole,
                ),
                // Once repeated, then twice in a row.
                4 => (new_image(500, 0, IMAGES), FrameEnd::Repeated),
                8 => (new_image(501, 1, IMAGES + 1), FrameEnd::Repeated),
                9 => (Vec::new(), FrameEnd::Repeated),
                _ => (Vec::new(), FrameEnd::Whole),
            }
        },
        12,
    );
}

/// One atlas page drawn with two filters sets its sampler every frame.
/// That changes no resident, so a frame where one layer moves still looks
/// at that layer's run alone.
#[test]
fn a_texture_sampled_two_ways_leaves_unchanged_runs_unvisited() {
    let mut host = Host::new(Planning::Kept, TextureResidencyPolicy::default());
    for layer in 0..LAYERS {
        host.world.change(Change::CreateSprite {
            layer,
            source: Source::Image(layer),
            z: 0,
            x: 30.0,
            y: 30.0,
        });
    }
    for (layer, image) in [(0, 0), (1, 1)] {
        host.world.change(Change::CreateSprite {
            layer,
            source: Source::Atlas(image),
            z: 1,
            x: 50.0,
            y: 40.0,
        });
    }
    // The first frame uploads, the second looks at what it wrote.
    host.plan(FrameEnd::Whole);
    host.plan(FrameEnd::Whole);
    let runs = host.runs.runs().len();
    assert!(runs >= LAYERS, "{runs} runs");
    // Alone at its priority, so it has one run.
    let moving = LAYERS - 1;
    for step in 0..8 {
        host.world.change(Change::MoveLayer {
            layer: moving,
            x: (step + 1) as f32,
            y: 0.0,
            scale: 1.0,
            far: false,
        });
        host.plan(FrameEnd::Whole);
        assert!(host.sampler_updates > 0, "step {step}");
        assert_eq!(host.cache.visited, 1, "step {step}, of {runs} runs");
    }
}
