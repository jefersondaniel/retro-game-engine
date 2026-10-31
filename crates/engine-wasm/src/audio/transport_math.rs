//! Pure playback-position math for wasm audio transport controls.
//!
//! WebAudio node recreation and media elements live in `playback`; this module
//! keeps offset normalization free of browser handles so loop and pitch behavior
//! can be covered by ordinary unit tests.

use engine_core::{LoopRegion, PlayParams};

/// Left and right gains for a voice: the same balance law as the software
/// mixer (`stereo_gains` in engine-audio), so a pan sounds alike on every
/// host. Panning right attenuates the left channel linearly and leaves the
/// right at full volume, and the reverse. `StereoPannerNode` would be
/// equal-power and differ.
pub(super) fn stereo_gains(volume: f32, pan: f32) -> (f32, f32) {
    let volume = volume.max(0.0);
    let pan = pan.clamp(-1.0, 1.0);
    let left = if pan > 0.0 { 1.0 - pan } else { 1.0 };
    let right = if pan < 0.0 { 1.0 + pan } else { 1.0 };
    (volume * left, volume * right)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum ResumeOffset {
    Start(f64),
    Finished,
}

pub(super) fn accumulate_elapsed_offset(
    accumulated_offset: f64,
    started_at: f64,
    current_time: f64,
    pitch: f32,
) -> f64 {
    let elapsed = (current_time - started_at).max(0.0);
    accumulated_offset + elapsed * pitch.max(0.01) as f64
}

/// Captures the cursor under the parameters that governed the elapsed segment.
/// A finished one-shot retains its elapsed offset so it cannot be resurrected.
pub(super) fn normalize_playback_offset(offset: f64, duration: f64, params: &PlayParams) -> f64 {
    match normalize_resume_offset(offset, duration, params.loop_region, params.looping) {
        ResumeOffset::Start(position) => position,
        ResumeOffset::Finished => offset,
    }
}

pub(super) fn normalize_resume_offset(
    offset: f64,
    duration: f64,
    loop_region: Option<LoopRegion>,
    looping: bool,
) -> ResumeOffset {
    if duration <= 0.0 || !duration.is_finite() {
        return ResumeOffset::Finished;
    }

    let offset = offset.max(0.0);
    if let Some(region) = loop_region {
        let start = region.start_seconds() as f64;
        let end = region.end_seconds() as f64;
        let loop_duration = end - start;
        if loop_duration <= 0.0 {
            return ResumeOffset::Finished;
        }
        if offset < end {
            return ResumeOffset::Start(offset.min(duration));
        }
        return ResumeOffset::Start(start + (offset - start).rem_euclid(loop_duration));
    }

    if looping {
        return ResumeOffset::Start(offset.rem_euclid(duration));
    }

    if offset >= duration {
        ResumeOffset::Finished
    } else {
        ResumeOffset::Start(offset)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stereo_gains_follow_the_software_mixer_balance_law() {
        assert_eq!(stereo_gains(1.0, 0.0), (1.0, 1.0));
        assert_eq!(stereo_gains(0.5, 1.0), (0.0, 0.5));
        assert_eq!(stereo_gains(0.5, -1.0), (0.5, 0.0));
        assert_eq!(stereo_gains(1.0, 0.25), (0.75, 1.0));
        assert_eq!(stereo_gains(1.0, -0.25), (1.0, 0.75));
        assert_eq!(stereo_gains(1.0, 3.0), (0.0, 1.0));
        assert_eq!(stereo_gains(-1.0, 0.0), (0.0, 0.0));
    }

    fn assert_start_close(offset: ResumeOffset, expected: f64) {
        let ResumeOffset::Start(actual) = offset else {
            panic!("expected start offset, got {offset:?}");
        };
        assert!(
            (actual - expected).abs() < 0.000_001,
            "{actual} != {expected}"
        );
    }

    #[test]
    fn one_shot_offsets_finish_at_duration() {
        assert_eq!(
            normalize_resume_offset(0.75, 1.0, None, false),
            ResumeOffset::Start(0.75)
        );
        assert_eq!(
            normalize_resume_offset(1.0, 1.0, None, false),
            ResumeOffset::Finished
        );
    }

    #[test]
    fn whole_clip_loop_offsets_wrap_by_duration() {
        assert_start_close(normalize_resume_offset(2.25, 1.0, None, true), 0.25);
    }

    #[test]
    fn loop_region_preserves_intro_and_wraps_after_loop_end() {
        let region = LoopRegion::seconds(0.25..0.75).unwrap();
        assert_start_close(normalize_resume_offset(0.1, 1.0, Some(region), true), 0.1);
        assert_start_close(normalize_resume_offset(0.5, 1.0, Some(region), true), 0.5);
        assert_start_close(normalize_resume_offset(0.75, 1.0, Some(region), true), 0.25);
        assert_start_close(normalize_resume_offset(1.1, 1.0, Some(region), true), 0.6);
    }

    #[test]
    fn elapsed_accumulation_uses_pitch_in_effect_for_segment() {
        assert_eq!(accumulate_elapsed_offset(0.25, 10.0, 11.5, 2.0), 3.25);
        assert_eq!(accumulate_elapsed_offset(0.25, 10.0, 9.0, 2.0), 0.25);
    }
}

#[cfg(test)]
mod transition_tests {
    use super::*;

    #[test]
    fn paused_loop_to_one_shot_resumes_the_remainder() {
        let old = PlayParams::default().looped();
        let elapsed = accumulate_elapsed_offset(0.0, 0.0, 2.25, old.pitch);
        let paused = normalize_playback_offset(elapsed, 1.0, &old);
        // Changing parameters while paused adds no wall-clock elapsed time.
        let changed = normalize_playback_offset(paused, 1.0, &old);
        assert_eq!(
            normalize_resume_offset(changed, 1.0, None, false),
            ResumeOffset::Start(0.25)
        );
    }

    #[test]
    fn live_loop_to_one_shot_then_pause_preserves_current_pass() {
        let old = PlayParams::default().pitch(2.0).looped();
        let elapsed = accumulate_elapsed_offset(0.0, 0.0, 1.125, old.pitch);
        let changed = normalize_playback_offset(elapsed, 1.0, &old);
        let new = PlayParams::default().pitch(0.5);
        let after_change = accumulate_elapsed_offset(changed, 1.125, 1.625, new.pitch);
        let paused = normalize_playback_offset(after_change, 1.0, &new);
        assert_eq!(
            normalize_resume_offset(paused, 1.0, None, false),
            ResumeOffset::Start(0.5)
        );
        let end = accumulate_elapsed_offset(paused, 1.625, 2.625, new.pitch);
        assert_eq!(
            normalize_resume_offset(end, 1.0, None, false),
            ResumeOffset::Finished
        );
    }

    #[test]
    fn capturing_finished_one_shot_does_not_wrap_it_back_to_start() {
        assert_eq!(
            normalize_playback_offset(1.25, 1.0, &PlayParams::default()),
            1.25
        );
    }
}
