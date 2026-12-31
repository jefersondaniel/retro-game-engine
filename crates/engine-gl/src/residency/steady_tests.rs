//! The steady plan (`steady.rs`) against the full plan.
//!
//! A residency that plans every frame in full and one that tries the steady
//! plan first are given the same frames, which upload, evict under small
//! budgets, defer, free, bump revisions, change filters, apply only part of
//! a plan and lose the context. Their plans must match action for action,
//! with the same counts, deferred draws and sampled textures, and their
//! residents must match after every commit. Hints that point at a slot
//! another texture took must fall back to the key, never to that texture.

use super::*;

use std::sync::Arc;

use engine_core::{
    GlyphAtlasTexture, ImageSnapshot, IndexTextureSnapshot, PalettePageTexture,
    RenderPrimitiveState, SpriteRegionRect, TextureChanges, TextureFilter, PALETTE_PAGE_SIZE,
};

use crate::submission::{BatchIndex, DrawOrdinal};
use crate::{Batch, BatchKey, BatchTexture, SubmissionPath};

/// A small deterministic generator, so a failure replays.
struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        // xorshift64*
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn below(&mut self, bound: u64) -> u64 {
        self.next() % bound.max(1)
    }

    fn chance(&mut self, percent: u64) -> bool {
        self.below(100) < percent
    }
}

/// The game's side of a texture: what a batch extracted now would carry.
#[derive(Clone)]
struct SourceTexture {
    kind: SourceKind,
    id: u64,
    revision: u64,
    side: u32,
    pixels: Arc<[u8]>,
    changes: TextureChanges,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SourceKind {
    Image,
    GlyphPage,
    /// An index texture drawn with the palette page `palette` of the pool.
    Indexed {
        palette: usize,
    },
    PalettePage,
}

impl SourceTexture {
    fn new(kind: SourceKind, id: u64, side: u32) -> Self {
        let mut texture = Self {
            kind,
            id,
            revision: 1,
            side,
            pixels: Arc::from(Vec::new()),
            changes: TextureChanges::none(),
        };
        texture.fill();
        texture
    }

    fn bytes_per_texel(&self) -> u32 {
        match self.kind {
            SourceKind::Indexed { .. } => 1,
            _ => 4,
        }
    }

    fn fill(&mut self) {
        let length = self.side * self.side * self.bytes_per_texel();
        self.pixels = Arc::from(vec![self.revision as u8; length as usize]);
    }

    /// Write a few texels: a new revision, logged for region uploads.
    fn write(&mut self, random: &mut Random) {
        self.revision += 1;
        let width = 1 + random.below(u64::from(self.side / 2)) as u32;
        let height = 1 + random.below(u64::from(self.side / 2)) as u32;
        let rect = SpriteRegionRect {
            x: random.below(u64::from(self.side - width + 1)) as u32,
            y: random.below(u64::from(self.side - height + 1)) as u32,
            width,
            height,
        };
        self.changes.record(self.revision, rect);
        self.fill();
    }

    /// Change size, as a page that grows does: a new revision, no log.
    fn resize(&mut self) {
        self.revision += 1;
        self.side = if self.side == 16 { 32 } else { 16 };
        self.changes = TextureChanges::none();
        self.fill();
    }
}

struct Pool {
    textures: Vec<SourceTexture>,
}

impl Pool {
    fn new() -> Self {
        let mut textures = Vec::new();
        for id in 1..=8 {
            textures.push(SourceTexture::new(SourceKind::Image, id, 8 << (id % 3)));
        }
        for id in 20..=22 {
            textures.push(SourceTexture::new(SourceKind::GlyphPage, id, 16));
        }
        let first_palette = textures.len();
        for id in 40..=41 {
            textures.push(SourceTexture::new(
                SourceKind::PalettePage,
                id,
                PALETTE_PAGE_SIZE,
            ));
        }
        for id in 30..=34 {
            let palette = first_palette + (id as usize % 2);
            textures.push(SourceTexture::new(SourceKind::Indexed { palette }, id, 16));
        }
        Self { textures }
    }

    /// Indices of the textures a batch can draw (not palette pages alone).
    fn drawable(&self) -> Vec<usize> {
        (0..self.textures.len())
            .filter(|&index| self.textures[index].kind != SourceKind::PalettePage)
            .collect()
    }

    fn batch(&self, index: usize, filter: TextureFilter) -> Batch {
        let texture = &self.textures[index];
        let batch_texture = match texture.kind {
            SourceKind::Image => BatchTexture::Image(ImageSnapshot {
                changes: texture.changes.clone(),
                id: texture.id,
                revision: texture.revision,
                width: texture.side,
                height: texture.side,
                pixels: texture.pixels.clone().into(),
            }),
            SourceKind::GlyphPage => BatchTexture::GlyphAtlas(GlyphAtlasTexture {
                changes: texture.changes.clone(),
                id: texture.id,
                version: texture.revision,
                width: texture.side,
                height: texture.side,
                pixels: texture.pixels.clone(),
            }),
            SourceKind::Indexed { palette } => {
                let palette = &self.textures[palette];
                BatchTexture::Indexed {
                    indices: IndexTextureSnapshot {
                        id: texture.id,
                        revision: texture.revision,
                        width: texture.side,
                        height: texture.side,
                        indices: texture.pixels.clone().into(),
                        changes: texture.changes.clone(),
                    },
                    palette: PalettePageTexture {
                        id: palette.id,
                        revision: palette.revision,
                        pixels: palette.pixels.clone(),
                        changes: palette.changes.clone(),
                        solid_rows: Default::default(),
                    },
                }
            }
            SourceKind::PalettePage => unreachable!("palette pages are drawn through indexed ones"),
        };
        batch(batch_texture, filter)
    }
}

fn batch(texture: BatchTexture, filter: TextureFilter) -> Batch {
    Batch {
        key: BatchKey {
            texture: texture.key(),
            filter,
            shader: crate::ShaderVariant::default(),
            wrap: engine_core::MeshWrap::CLAMP_TO_EDGE,
            path: SubmissionPath::DynamicVertex,
            state: RenderPrimitiveState::default(),
        },
        texture,
        geometry: crate::GeometrySlot::default(),
        start_vertex: 0,
        vertex_count: 4,
        start_index: 0,
        index_count: 6,
        transform: crate::LayerTransform::IDENTITY,
        color: engine_core::LayerColor::identity(),
        repeat_rect: engine_core::UvRect::WHOLE,
        repeat_seams: [0.0; 2],
        quad_count: 1,
    }
}

/// An action as hosts read it, without the pixels.
fn describe(action: &TextureAction) -> String {
    let upload = |upload: &TextureUploadSource| {
        format!(
            "{:?} {:?} {:?} {:?} {} {}",
            upload.identity(),
            upload.revision(),
            upload.size(),
            upload.format(),
            upload.bytes(),
            upload.texels().bytes().len()
        )
    };
    match action {
        TextureAction::CreateAndUpload {
            key,
            ordinal,
            upload: source,
            reason,
        } => format!("create {key:?} {ordinal:?} {} {reason:?}", upload(source)),
        TextureAction::UploadExisting {
            key,
            ordinal,
            upload: source,
            reason,
        } => format!("upload {key:?} {ordinal:?} {} {reason:?}", upload(source)),
        TextureAction::UploadRegions {
            key,
            ordinal,
            upload: source,
            since,
        } => {
            let regions: Vec<_> = source.regions_since(*since).collect();
            format!(
                "regions {key:?} {ordinal:?} {} {since:?} {regions:?}",
                upload(source)
            )
        }
        other => format!("{other:?}"),
    }
}

/// What a plan tells a host, in a form two plans compare by.
#[derive(Debug, PartialEq)]
struct PlanRecord {
    actions: Vec<String>,
    stats: TextureResidencyStats,
    deferred: Vec<bool>,
    sampled: Vec<u64>,
}

fn record(plan: &TextureActionPlan<'_>, uses: u32) -> PlanRecord {
    PlanRecord {
        actions: plan.actions().iter().map(describe).collect(),
        stats: plan.stats(),
        deferred: (0..uses)
            .map(|ordinal| plan.is_use_deferred(TextureUseOrdinal::new(ordinal)))
            .collect(),
        sampled: Vec::new(),
    }
}

/// Every resident with its state, in a fixed order.
fn residents(residency: &TextureResidency) -> Vec<String> {
    let mut residents: Vec<String> = residency
        .residents
        .iter()
        .map(|(key, texture)| format!("{key:?} {texture:?}"))
        .collect();
    residents.sort_unstable();
    residents.push(format!(
        "count {} bytes {} rebuild {} released {:?}",
        residency.residents.len(),
        residency.residents.bytes(),
        residency.reset_rebuild_pending,
        residency.released
    ));
    residents
}

fn policy_for(random: &mut Random) -> TextureResidencyPolicy {
    let resident = match random.below(4) {
        0 => TextureResidentBudget::unlimited(),
        1 => TextureResidentBudget::bytes(0),
        2 => TextureResidentBudget::bytes(4 * 1024),
        _ => TextureResidentBudget::bytes(400 * 1024),
    };
    let upload = match random.below(4) {
        0 => TextureUploadBudget::unlimited(),
        1 => TextureUploadBudget::bytes_per_frame(0),
        2 => TextureUploadBudget::bytes_per_frame(2 * 1024),
        _ => TextureUploadBudget::default(),
    };
    TextureResidencyPolicy::new(resident).with_upload_budget(upload)
}

/// A frame as the test hands it to both residencies.
struct Frame<'a> {
    index: u64,
    batches: &'a [Batch],
    first_prewarm_batch: usize,
    through_submission: bool,
    policy: TextureResidencyPolicy,
    /// How many actions apply; all when `None`.
    applied: Option<usize>,
}

/// The two residencies and their scratch, planned and committed alike.
struct Pair {
    steady: TextureResidency,
    full: TextureResidency,
    steady_scratch: TextureResidencyScratch,
    full_scratch: TextureResidencyScratch,
    steady_frames: u32,
}

impl Pair {
    fn new() -> Self {
        let full = TextureResidency {
            always_plan_in_full: true,
            ..TextureResidency::default()
        };
        Self {
            steady: TextureResidency::new(),
            full,
            steady_scratch: TextureResidencyScratch::new(),
            full_scratch: TextureResidencyScratch::new(),
            steady_frames: 0,
        }
    }

    fn both(&mut self, change: impl Fn(&mut TextureResidency, &mut TextureResidencyScratch)) {
        change(&mut self.steady, &mut self.steady_scratch);
        change(&mut self.full, &mut self.full_scratch);
    }

    /// Plan `frame` on both and compare; commit the actions it applies, and
    /// the frame when they are all of them.
    fn run(&mut self, frame: &Frame<'_>) {
        let mut batch_frame = BatchFrame::default();
        let mut drawables = Vec::new();
        if frame.through_submission {
            batch_frame.batches = frame.batches.to_vec();
            batch_frame.first_prewarm_batch = frame.first_prewarm_batch;
            for index in 0..frame.batches.len() {
                let ordinal = drawables.len() as u32;
                drawables.push(DrawableBatch::new(
                    BatchIndex::new(index),
                    DrawOrdinal::new(ordinal),
                    TextureUseOrdinal::new(ordinal),
                ));
            }
        }
        let index = DrawableFrameIndex::new(frame.index);
        let mut records = Vec::new();
        let mut steady = false;
        for (residency, scratch) in [
            (&mut self.steady, &mut self.steady_scratch),
            (&mut self.full, &mut self.full_scratch),
        ] {
            let plan = if frame.through_submission {
                residency.plan_submission_drawable_batches_into(
                    index,
                    &batch_frame,
                    &drawables,
                    &frame.policy,
                    scratch,
                )
            } else {
                residency.plan_drawable_batch_frame_into(
                    index,
                    frame.batches,
                    frame.first_prewarm_batch,
                    &frame.policy,
                    scratch,
                )
            }
            .expect("plan");
            let mut planned = record(&plan, frame.batches.len() as u32);
            let prefix = plan.applied_prefix(frame.applied.unwrap_or(plan.actions().len()));
            let whole = prefix == plan.all_actions_applied();
            drop(plan);
            planned.sampled = scratch.sampled_texture_ids().collect();
            planned.sampled.sort_unstable();
            records.push(planned);
            steady |= !scratch.use_slots.is_empty();
            residency.commit_applied_texture_actions(scratch, prefix);
            if whole {
                residency.commit_planned_frame(scratch);
            }
            residency.discard_unapplied_texture_actions(scratch);
        }
        assert_eq!(records[0], records[1], "plans of {index:?}");
        assert_eq!(
            residents(&self.steady),
            residents(&self.full),
            "residents after {index:?}"
        );
        if steady {
            self.steady_frames += 1;
        }
    }
}

#[test]
fn the_steady_plan_matches_the_full_plan_over_random_frames() {
    for seed in 1..=24u64 {
        let mut random = Random(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let mut pool = Pool::new();
        let drawable = pool.drawable();
        let mut pair = Pair::new();
        let mut policy = TextureResidencyPolicy::default();
        let mut batches: Vec<Batch> = Vec::new();
        let mut first_prewarm_batch = 0;
        for index in 1..=400u64 {
            if random.chance(5) {
                policy = policy_for(&mut random);
            }
            if random.chance(2) {
                pair.both(|residency, scratch| residency.forget_all_after_context_loss(scratch));
            }
            if random.chance(4) {
                let texture = random.below(pool.textures.len() as u64) as usize;
                let id = pool.textures[texture].id;
                pair.both(|residency, _| residency.queue_released_textures(&[id]));
            }
            if random.chance(15) {
                let texture = random.below(pool.textures.len() as u64) as usize;
                if random.chance(15) && pool.textures[texture].kind == SourceKind::GlyphPage {
                    pool.textures[texture].resize();
                } else {
                    pool.textures[texture].write(&mut random);
                }
            }
            // Most frames draw what the last one drew; a new list keeps some
            // batches with older revisions, as reused runs do.
            if random.chance(35) {
                let count = random.below(9) as usize;
                let mut next = Vec::with_capacity(count);
                for position in 0..count {
                    if position < batches.len() && random.chance(50) {
                        next.push(batches[position].clone());
                        continue;
                    }
                    let texture = drawable[random.below(drawable.len() as u64) as usize];
                    let filter = if random.chance(10) {
                        TextureFilter::Linear
                    } else {
                        TextureFilter::Nearest
                    };
                    next.push(pool.batch(texture, filter));
                }
                batches = next;
                first_prewarm_batch = if random.chance(70) {
                    batches.len()
                } else {
                    random.below(batches.len() as u64 + 1) as usize
                };
            }
            let applied = random.chance(8).then(|| random.below(4) as usize);
            let through_submission = random.chance(50);
            pair.run(&Frame {
                index,
                batches: &batches,
                first_prewarm_batch,
                through_submission,
                policy,
                applied,
            });
        }
        assert!(
            pair.steady_frames > 50,
            "seed {seed}: only {} steady frames",
            pair.steady_frames
        );
    }
}

fn image(id: u64) -> Batch {
    let pool = Pool {
        textures: vec![SourceTexture::new(SourceKind::Image, id, 8)],
    };
    pool.batch(0, TextureFilter::Nearest)
}

fn key(id: u64) -> ResidentTextureKey {
    ResidentTextureKey::new(TextureIdentity::Image { id })
}

/// Plan and commit a whole frame; whether it was planned steady.
fn run_whole_frame(
    residency: &mut TextureResidency,
    scratch: &mut TextureResidencyScratch,
    frame: u64,
    batches: &[Batch],
) -> bool {
    let plan = residency
        .plan_drawable_batch_frame_into(
            DrawableFrameIndex::new(frame),
            batches,
            batches.len(),
            &TextureResidencyPolicy::default(),
            scratch,
        )
        .expect("plan");
    let applied = plan.all_actions_applied();
    drop(plan);
    let steady = !scratch.use_slots.is_empty();
    residency.commit_applied_texture_actions(scratch, applied);
    residency.commit_planned_frame(scratch);
    residency.discard_unapplied_texture_actions(scratch);
    steady
}

#[test]
fn a_hint_to_a_slot_another_texture_took_finds_the_texture_by_key() {
    let mut residency = TextureResidency::new();
    let mut scratch = TextureResidencyScratch::new();
    let (a, b, c) = (image(1), image(2), image(3));
    assert!(!run_whole_frame(
        &mut residency,
        &mut scratch,
        1,
        &[a.clone(), b.clone()]
    ));
    // Steady: the hints now say use 0 is in A's slot.
    assert!(run_whole_frame(
        &mut residency,
        &mut scratch,
        2,
        &[a.clone(), b.clone()]
    ));
    let slot_of_a = residency.residents.slot_of(key(1)).expect("A resident");

    // A is freed and C takes its slot.
    residency.queue_released_textures(&[1]);
    assert!(!run_whole_frame(
        &mut residency,
        &mut scratch,
        3,
        std::slice::from_ref(&b)
    ));
    assert!(!run_whole_frame(
        &mut residency,
        &mut scratch,
        4,
        &[c.clone(), b.clone()]
    ));
    assert_eq!(residency.residents.slot_of(key(3)), Some(slot_of_a));

    // A comes back in another slot; the frame uploads it, so it is planned
    // in full, and the hints still point use 0 at C's slot.
    assert!(!run_whole_frame(
        &mut residency,
        &mut scratch,
        5,
        &[a.clone(), b.clone()]
    ));
    let last_drawn_c = residency.residents.get(key(3)).expect("C").last_used;

    assert!(run_whole_frame(
        &mut residency,
        &mut scratch,
        6,
        &[a.clone(), b.clone()]
    ));
    assert_eq!(
        residency.residents.get(key(1)).expect("A").last_used,
        DrawableFrameIndex::new(6)
    );
    assert_eq!(
        residency.residents.get(key(3)).expect("C").last_used,
        last_drawn_c
    );
    let plan = residency
        .plan_drawable_batch_frame_into(
            DrawableFrameIndex::new(7),
            &[a, b],
            2,
            &TextureResidencyPolicy::default(),
            &mut scratch,
        )
        .expect("plan");
    assert!(plan.actions().is_empty());
    drop(plan);
    let sampled: Vec<u64> = scratch.sampled_texture_ids().collect();
    assert_eq!(sampled, [1, 2]);
}

#[test]
fn after_context_loss_no_hint_finds_a_texture() {
    let mut residency = TextureResidency::new();
    let mut scratch = TextureResidencyScratch::new();
    let a = image(1);
    run_whole_frame(&mut residency, &mut scratch, 1, std::slice::from_ref(&a));
    assert!(run_whole_frame(
        &mut residency,
        &mut scratch,
        2,
        std::slice::from_ref(&a)
    ));
    residency.forget_all_after_context_loss(&mut scratch);
    let plan = residency
        .plan_drawable_batch_frame_into(
            DrawableFrameIndex::new(3),
            std::slice::from_ref(&a),
            1,
            &TextureResidencyPolicy::default(),
            &mut scratch,
        )
        .expect("plan");
    assert!(matches!(
        plan.actions().first(),
        Some(TextureAction::CreateAndUpload {
            reason: TextureUploadReason::ResetRebuild,
            ..
        })
    ));
}

#[test]
fn a_warmed_steady_frame_plans_and_commits_without_allocations() {
    let mut residency = TextureResidency::new();
    let mut scratch = TextureResidencyScratch::new();
    let batches: Vec<Batch> = (1..=40).map(image).collect();
    run_whole_frame(&mut residency, &mut scratch, 1, &batches);
    run_whole_frame(&mut residency, &mut scratch, 2, &batches);
    let allocations = crate::allocation_counter::count_allocations(|| {
        assert!(run_whole_frame(&mut residency, &mut scratch, 3, &batches));
    });
    assert_eq!(allocations, 0);
}

#[test]
fn a_kept_draw_at_another_size_is_planned_in_full() {
    // A page grew; a draw kept from before samples it at its old size and
    // revision, which the newer resident covers but does not fit.
    let mut pool = Pool {
        textures: vec![SourceTexture::new(SourceKind::GlyphPage, 9, 16)],
    };
    let kept = pool.batch(0, TextureFilter::Nearest);
    pool.textures[0].resize();
    let grown = pool.batch(0, TextureFilter::Nearest);
    let mut pair = Pair::new();
    for (index, batches) in [
        (1, std::slice::from_ref(&kept)),
        (2, std::slice::from_ref(&grown)),
        (3, std::slice::from_ref(&grown)),
        (4, std::slice::from_ref(&kept)),
    ] {
        pair.run(&Frame {
            index,
            batches,
            first_prewarm_batch: 1,
            through_submission: index % 2 == 0,
            policy: TextureResidencyPolicy::default(),
            applied: None,
        });
    }
    assert_eq!(pair.steady_frames, 1);
}
