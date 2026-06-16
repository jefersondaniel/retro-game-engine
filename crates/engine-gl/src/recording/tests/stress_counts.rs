//! Deterministic recorder count scenarios for larger semantic streams.
//!
//! These tests exercise representative sprite, texture, clip, blend, culled, and
//! mesh-heavy scenes. They assert recorder-only counts, not production allocation
//! or host-runtime performance guarantees.

use super::*;

#[test]
fn stress_scenarios_record_deterministic_counts() {
    let mut recorder = SemanticRecorder::new();
    let mut submission_scratch = SubmissionScratch::default();
    let mut texture_scratch = TextureResidencyScratch::default();

    let same_texture = (0..100)
        .map(|index| image_quad(7, index as f32 * 2.0))
        .collect::<Vec<_>>();
    let same_counts = record_counts_for_primitives(
        &same_texture,
        1,
        &mut recorder,
        &mut submission_scratch,
        &mut texture_scratch,
    );
    assert_eq!(same_counts.draw, 1);
    assert_eq!(same_counts.texture_uploads, 1);
    assert_eq!(same_counts.sampler_updates, 1);

    let interleaved = (0..24)
        .map(|index| {
            image_quad_with(
                100 + (index % 3) as u64,
                index as f32 * 2.0,
                if index % 2 == 0 {
                    TextureFilter::Nearest
                } else {
                    TextureFilter::Linear
                },
                blended_state(if index % 4 == 0 {
                    BlendMode::Add
                } else {
                    BlendMode::Alpha
                }),
            )
        })
        .collect::<Vec<_>>();
    let interleaved_counts = record_counts_for_primitives(
        &interleaved,
        2,
        &mut recorder,
        &mut submission_scratch,
        &mut texture_scratch,
    );
    assert_eq!(interleaved_counts.draw, 24);
    assert_eq!(interleaved_counts.texture_uploads, 3);
    assert!(interleaved_counts.sampler_updates >= 3);

    let clips_and_blends = (0..20)
        .map(|index| {
            let state = if index % 2 == 0 {
                visible_clip_state(index, index, 10, 10)
            } else {
                blended_state(BlendMode::Multiply)
            };
            image_quad_with(500, index as f32 * 2.0, TextureFilter::Nearest, state)
        })
        .collect::<Vec<_>>();
    let clip_counts = record_counts_for_primitives(
        &clips_and_blends,
        3,
        &mut recorder,
        &mut submission_scratch,
        &mut texture_scratch,
    );
    assert_eq!(clip_counts.draw, 20);
    assert_eq!(clip_counts.texture_uploads, 1);
    assert!(clip_counts.state > same_counts.state);

    let fully_clipped = (0..128)
        .map(|index| {
            image_quad_with(
                1_000 + index as u64,
                index as f32,
                TextureFilter::Nearest,
                outside_clip_state(),
            )
        })
        .collect::<Vec<_>>();
    let clipped_frame = batch_frame(&fully_clipped);
    let capacity = BufferCapacityState::new();
    let residency = TextureResidency::new();
    let submission = plan_submission(&clipped_frame, &capacity, &mut submission_scratch);
    let textures = plan_textures(
        &residency,
        4,
        &clipped_frame,
        &submission,
        &mut texture_scratch,
    );
    let clipped = recorder.record_frame_application(&submission, &textures, None);
    assert_eq!(clipped.frame.counts().draw, 0);
    assert_eq!(clipped.frame.counts().texture, 0);
    assert_eq!(
        submission.stats().culled_batches,
        clipped_frame.batches().len() as u32
    );
    drop(textures);
    drop(submission);

    let unique_textures = (0..64)
        .map(|index| image_quad(2_000 + index as u64, index as f32 * 2.0))
        .collect::<Vec<_>>();
    let unique_counts = record_counts_for_primitives(
        &unique_textures,
        5,
        &mut recorder,
        &mut submission_scratch,
        &mut texture_scratch,
    );
    assert_eq!(unique_counts.draw, 64);
    assert_eq!(unique_counts.texture_uploads, 64);
    assert_eq!(unique_counts.sampler_updates, 64);

    let meshes = (0..12)
        .map(|index| mesh(3_000 + index as u64, index as f32, 12, TextureWrap::Repeat))
        .collect::<Vec<_>>();
    let mesh_counts = record_counts_for_primitives(
        &meshes,
        6,
        &mut recorder,
        &mut submission_scratch,
        &mut texture_scratch,
    );
    assert_eq!(mesh_counts.draw, 12);
    assert_eq!(mesh_counts.texture_uploads, 12);
}
