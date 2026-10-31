//! Recorder payload-retention and texture-summary coverage tests.
//!
//! This module proves recorded texture events store summaries only while the
//! borrowed residency scratch owns upload payloads, and covers all current
//! dynamic texture source categories.

use super::*;

#[test]
fn recorder_does_not_retain_texture_payloads_after_scratch_clear() {
    let pixels: Arc<[u8]> = Arc::from(vec![255; 16].into_boxed_slice());
    let primitives = (0..8)
        .map(|index| image_quad_with_pixels(7, index as f32 * 2.0, pixels.clone()))
        .collect::<Vec<_>>();
    let frame = batch_frame(&primitives);
    drop(primitives);
    assert_eq!(
        Arc::strong_count(&pixels),
        2,
        "source plus one batch snapshot"
    );

    let capacity = BufferCapacityState::new();
    let residency = TextureResidency::new();
    let mut recorder = SemanticRecorder::new();
    let mut submission_scratch = SubmissionScratch::default();
    let mut texture_scratch = TextureResidencyScratch::default();
    let submission = plan_submission(&frame, &capacity, &mut submission_scratch);
    let textures = plan_textures(&residency, 1, &frame, &submission, &mut texture_scratch);
    assert!(Arc::strong_count(&pixels) > 2);

    let application = recorder.record_frame_application(&submission, &textures, None);
    assert_eq!(application.frame.counts().texture_uploads, 1);
    drop(textures);
    texture_scratch.clear();

    let held_log = recorder.last_frame().expect("recorded frame");
    assert_eq!(held_log.counts().texture_uploads, 1);
    assert_eq!(Arc::strong_count(&pixels), 2);
}

#[test]
fn recorder_covers_palette_glyph_and_bitmap_texture_summaries() {
    let primitives = [
        revisioned_quad(10, 1, 0.0, TextureFilter::Nearest),
        glyph_quad(11, 1, 2.0),
        bitmap_quad(12, 0, 1, 4.0),
    ];
    let counts = record_counts_for_primitives(
        &primitives,
        1,
        &mut SemanticRecorder::new(),
        &mut SubmissionScratch::default(),
        &mut TextureResidencyScratch::default(),
    );

    assert_eq!(counts.draw, 3);
    assert_eq!(counts.texture_uploads, 3);
    assert_eq!(counts.uploaded_texture_bytes.get(), 3 * 16);
}
