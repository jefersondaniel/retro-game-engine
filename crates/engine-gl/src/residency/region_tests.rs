//! Region upload planning tests (ADR 0045).
//!
//! A resident texture of the same size whose snapshot logs the rectangles
//! written since the resident's revision catches up with `UploadRegions`,
//! spending only those bytes from the upload budget. Everything else (no
//! log, a log trimmed past the resident, many or large rectangles, no
//! resident after context loss) falls back to a whole upload.

use super::*;

use std::sync::Arc;

use engine_core::{
    ImageSnapshot, IndexTextureSnapshot, PalettePageTexture, RenderPrimitiveState,
    SpriteRegionRect, TextureChanges, TextureFilter, PALETTE_PAGE_SIZE,
};

use crate::{region_texels, Batch, BatchKey, BatchTexture, SubmissionPath, TextureFormat};

fn rect(x: u32, y: u32, width: u32, height: u32) -> SpriteRegionRect {
    SpriteRegionRect {
        x,
        y,
        width,
        height,
    }
}

/// A `side` square RGBA atlas page at `revision` with `changes`.
fn page(id: u64, side: u32, revision: u64, changes: TextureChanges) -> Batch {
    batch(BatchTexture::Image(ImageSnapshot {
        changes,
        id,
        revision,
        width: side,
        height: side,
        pixels: Arc::from(vec![revision as u8; (side * side * 4) as usize].into_boxed_slice()),
    }))
}

fn image(id: u64, side: u32) -> Batch {
    page(id, side, 0, TextureChanges::none())
}

fn batch(texture: BatchTexture) -> Batch {
    Batch {
        key: BatchKey {
            texture: texture.key(),
            filter: TextureFilter::Nearest,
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

fn changes(writes: &[(u64, SpriteRegionRect)]) -> TextureChanges {
    let mut changes = TextureChanges::none();
    for (revision, rect) in writes {
        changes.record(*revision, *rect);
    }
    changes
}

/// Plan, apply, and commit one frame whose batches all draw; returns the
/// planned actions and stats.
fn run_frame(
    residency: &mut TextureResidency,
    scratch: &mut TextureResidencyScratch,
    frame: u64,
    batches: &[Batch],
    policy: &TextureResidencyPolicy,
) -> (Vec<TextureAction>, TextureUploadStats) {
    run_frame_with_prewarm_from(residency, scratch, frame, batches, batches.len(), policy)
}

/// As `run_frame`, with the batches from `first_prewarm_batch` on prewarm
/// requests.
fn run_frame_with_prewarm_from(
    residency: &mut TextureResidency,
    scratch: &mut TextureResidencyScratch,
    frame: u64,
    batches: &[Batch],
    first_prewarm_batch: usize,
    policy: &TextureResidencyPolicy,
) -> (Vec<TextureAction>, TextureUploadStats) {
    let plan = residency
        .plan_drawable_batch_frame_into(
            DrawableFrameIndex::new(frame),
            batches,
            first_prewarm_batch,
            policy,
            scratch,
        )
        .expect("plan");
    let actions = plan.actions().to_vec();
    let stats = plan.stats().uploads;
    let applied = plan.all_actions_applied();
    drop(plan);
    residency.commit_applied_texture_actions(scratch, applied);
    residency.commit_planned_frame(scratch);
    residency.discard_unapplied_texture_actions(scratch);
    (actions, stats)
}

fn uploads(actions: &[TextureAction]) -> Vec<&TextureAction> {
    actions
        .iter()
        .filter(|action| {
            matches!(
                action,
                TextureAction::CreateAndUpload { .. }
                    | TextureAction::UploadExisting { .. }
                    | TextureAction::UploadRegions { .. }
            )
        })
        .collect()
}

#[test]
fn an_image_added_to_a_resident_index_page_uploads_only_its_cell() {
    let mut residency = TextureResidency::new();
    let mut scratch = TextureResidencyScratch::default();
    let palette = PalettePageTexture {
        changes: TextureChanges::none(),
        id: 2,
        revision: 1,
        pixels: Arc::from(
            vec![0; (PALETTE_PAGE_SIZE * PALETTE_PAGE_SIZE * 4) as usize].into_boxed_slice(),
        ),
        solid_rows: Default::default(),
    };
    let indexed = |revision: u64, changes: TextureChanges| {
        batch(BatchTexture::Indexed {
            indices: IndexTextureSnapshot {
                changes,
                id: 1,
                revision,
                width: 2048,
                height: 2048,
                indices: Arc::from(vec![0; 2048 * 2048].into_boxed_slice()),
            },
            palette: palette.clone(),
        })
    };
    let policy = TextureResidencyPolicy::default();
    run_frame(
        &mut residency,
        &mut scratch,
        1,
        &[indexed(1, TextureChanges::none())],
        &policy,
    );

    // A 64x64 image lands in a 66x66 cell (one-texel gutter).
    let grown = indexed(2, changes(&[(2, rect(130, 0, 66, 66))]));
    let (actions, stats) = run_frame(&mut residency, &mut scratch, 2, &[grown], &policy);
    let planned = uploads(&actions);
    assert_eq!(planned.len(), 1, "the palette page is unchanged");
    assert!(matches!(
        planned[0],
        TextureAction::UploadRegions {
            since: TextureRevision::Version(1),
            ..
        }
    ));
    assert_eq!(stats.planned_upload_bytes.get(), 66 * 66);
    assert_eq!((stats.revision_uploads, stats.region_uploads), (1, 1));

    let (actions, _) = run_frame(
        &mut residency,
        &mut scratch,
        3,
        &[indexed(2, TextureChanges::none())],
        &policy,
    );
    assert!(uploads(&actions).is_empty(), "the resident is current");
}

#[test]
fn textures_without_a_usable_log_upload_whole() {
    let policy = TextureResidencyPolicy::default();
    let small = rect(0, 0, 4, 4);
    let many: Vec<_> = (0..17).map(|i| (2, rect(0, i * 3, 4, 1))).collect();
    let cases = [
        ("no log", TextureChanges::none()),
        ("over half the texels", changes(&[(2, rect(0, 0, 64, 40))])),
        ("too many rectangles", changes(&many)),
        ("out of bounds", changes(&[(2, rect(62, 0, 4, 4))])),
        ("only older writes", changes(&[(1, small)])),
    ];
    for (name, log) in cases {
        let mut residency = TextureResidency::new();
        let mut scratch = TextureResidencyScratch::default();
        let first = page(1, 64, 1, TextureChanges::none());
        run_frame(&mut residency, &mut scratch, 1, &[first], &policy);
        let (actions, stats) = run_frame(
            &mut residency,
            &mut scratch,
            2,
            &[page(1, 64, 2, log)],
            &policy,
        );
        assert!(
            matches!(
                uploads(&actions)[..],
                [TextureAction::UploadExisting { .. }]
            ),
            "{name}: {actions:?}"
        );
        assert_eq!(stats.planned_upload_bytes.get(), 64 * 64 * 4, "{name}");
        assert_eq!(stats.region_uploads, 0, "{name}");
    }
}

#[test]
fn a_resident_older_than_the_log_floor_uploads_whole() {
    let policy = TextureResidencyPolicy::default();
    let mut residency = TextureResidency::new();
    let mut scratch = TextureResidencyScratch::default();
    run_frame(
        &mut residency,
        &mut scratch,
        1,
        &[page(1, 64, 1, TextureChanges::none())],
        &policy,
    );
    // Many writes while the page was not drawn trim the log past revision 1.
    let writes: Vec<_> = (2..40).map(|r| (r, rect(r as u32, 0, 1, 1))).collect();
    let log = changes(&writes);
    assert!(log.since(1).is_none());
    let (actions, _) = run_frame(
        &mut residency,
        &mut scratch,
        2,
        &[page(1, 64, 39, log)],
        &policy,
    );
    assert!(matches!(
        uploads(&actions)[..],
        [TextureAction::UploadExisting { .. }]
    ));
}

#[test]
fn a_drawn_region_upload_goes_over_the_budget_rather_than_wait() {
    let mut residency = TextureResidency::new();
    let mut scratch = TextureResidencyScratch::default();
    run_frame(
        &mut residency,
        &mut scratch,
        1,
        &[page(1, 64, 1, TextureChanges::none())],
        &TextureResidencyPolicy::default(),
    );
    // A first-use image earlier in draw order takes this frame's budget, and
    // the page gained a cell this frame draws.
    let budget = TextureResidencyPolicy::default()
        .with_upload_budget(TextureUploadBudget::bytes_per_frame(16 * 16 * 4));
    let batches = [
        image(2, 16),
        page(1, 64, 2, changes(&[(2, rect(0, 0, 8, 8))])),
    ];
    let (actions, stats) = run_frame(&mut residency, &mut scratch, 2, &batches, &budget);
    assert!(matches!(
        uploads(&actions)[..],
        [
            TextureAction::CreateAndUpload { .. },
            TextureAction::UploadRegions {
                since: TextureRevision::Version(1),
                ..
            }
        ]
    ));
    assert_eq!(stats.deferred_uploads, 0);
    assert_eq!(stats.over_budget_bytes.get(), 8 * 8 * 4);
}

#[test]
fn a_deferred_region_upload_keeps_the_old_revision_and_uploads_next_frame() {
    let mut residency = TextureResidency::new();
    let mut scratch = TextureResidencyScratch::default();
    run_frame(
        &mut residency,
        &mut scratch,
        1,
        &[page(1, 64, 1, TextureChanges::none())],
        &TextureResidencyPolicy::default(),
    );
    // A first-use image earlier in draw order takes this frame's budget.
    let budget = TextureResidencyPolicy::default()
        .with_upload_budget(TextureUploadBudget::bytes_per_frame(16 * 16 * 4));
    let batches = [
        image(2, 16),
        page(1, 64, 2, changes(&[(2, rect(0, 0, 8, 8))])),
    ];
    // The page is only prewarmed: it waits for what the budget leaves.
    let (actions, stats) =
        run_frame_with_prewarm_from(&mut residency, &mut scratch, 2, &batches, 1, &budget);
    assert!(matches!(
        uploads(&actions)[..],
        [TextureAction::CreateAndUpload { .. }]
    ));
    assert_eq!(stats.deferred_upload_bytes.get(), 8 * 8 * 4);

    let (actions, stats) =
        run_frame_with_prewarm_from(&mut residency, &mut scratch, 3, &batches, 1, &budget);
    assert!(matches!(
        uploads(&actions)[..],
        [TextureAction::UploadRegions {
            since: TextureRevision::Version(1),
            ..
        }]
    ));
    assert_eq!(stats.planned_upload_bytes.get(), 8 * 8 * 4);
}

#[test]
fn after_context_loss_a_logged_texture_uploads_whole() {
    let policy = TextureResidencyPolicy::default();
    let mut residency = TextureResidency::new();
    let mut scratch = TextureResidencyScratch::default();
    run_frame(
        &mut residency,
        &mut scratch,
        1,
        &[page(1, 64, 1, TextureChanges::none())],
        &policy,
    );
    residency.forget_all_after_context_loss(&mut scratch);
    let grown = page(1, 64, 2, changes(&[(2, rect(0, 0, 4, 4))]));
    let (actions, _) = run_frame(&mut residency, &mut scratch, 2, &[grown], &policy);
    assert!(matches!(
        uploads(&actions)[..],
        [TextureAction::CreateAndUpload {
            reason: TextureUploadReason::ResetRebuild,
            ..
        }]
    ));
}

#[test]
fn region_texels_borrow_whole_rows_and_pack_partial_ones() {
    // A 3x3 one-byte texture whose texel values are their index.
    let pixels: Vec<u8> = (0..9).collect();
    let mut scratch = Vec::new();
    let rows = region_texels(
        &pixels,
        3,
        TextureFormat::Index8,
        rect(0, 1, 3, 2),
        &mut scratch,
    );
    assert_eq!(rows, [3, 4, 5, 6, 7, 8]);
    assert_eq!(rows.as_ptr(), pixels[3..].as_ptr(), "borrowed, not copied");

    let inner = region_texels(
        &pixels,
        3,
        TextureFormat::Index8,
        rect(1, 0, 1, 3),
        &mut scratch,
    );
    assert_eq!(inner, [1, 4, 7]);

    // RGBA: a 2x2 rect out of a 3-texel-wide texture.
    let rgba: Vec<u8> = (0..36).collect();
    let packed = region_texels(
        &rgba,
        3,
        TextureFormat::Rgba8,
        rect(1, 1, 2, 2),
        &mut scratch,
    );
    assert_eq!(
        packed,
        [16, 17, 18, 19, 20, 21, 22, 23, 28, 29, 30, 31, 32, 33, 34, 35]
    );
}

#[test]
fn a_newer_resident_of_the_same_size_serves_older_draws() {
    let policy = TextureResidencyPolicy::default();
    let mut residency = TextureResidency::new();
    let mut scratch = TextureResidencyScratch::default();
    run_frame(
        &mut residency,
        &mut scratch,
        1,
        &[page(1, 64, 3, TextureChanges::none())],
        &policy,
    );
    // A draw kept from before the page gained images.
    let kept = page(1, 64, 2, TextureChanges::none());
    assert!(residency.holds_current(&kept.texture));
    let (actions, _) = run_frame(&mut residency, &mut scratch, 2, &[kept], &policy);
    assert!(uploads(&actions).is_empty());

    // A draw from a newer revision, or a page of another size, needs more.
    assert!(!residency.holds_current(&page(1, 64, 4, TextureChanges::none()).texture));
    assert!(!residency.holds_current(&page(1, 128, 3, TextureChanges::none()).texture));
}
