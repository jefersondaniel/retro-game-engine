//! Pure playback-position math for wasm audio transport controls.
//!
//! WebAudio node recreation and media elements live in `playback`; this module
//! keeps offset normalization free of browser handles so loop and pitch behavior
//! can be covered by ordinary unit tests.

use engine_core::LoopRegion;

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

/// A loop region resolved to seconds for one sound.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct LoopSeconds {
    pub(super) start: f64,
    pub(super) end: f64,
}

/// Resolves `region` for a sound of `duration` seconds whose loop frames
/// count at `source_rate`, the rate the sound was encoded at (browser decoding
/// resamples to the output rate, so the buffer's own rate can differ).
pub(super) fn resolve_loop_seconds(
    region: LoopRegion,
    source_rate: u32,
    duration: f64,
) -> anyhow::Result<LoopSeconds> {
    let rate = source_rate.max(1);
    let total_frames = (duration * rate as f64).round() as u64;
    let frames = region
        .frame_range(rate, total_frames)
        .map_err(|error| anyhow::anyhow!("resident sound loop region: {error}"))?;
    Ok(LoopSeconds {
        start: frames.start as f64 / rate as f64,
        end: (frames.end as f64 / rate as f64).min(duration),
    })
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
pub(super) fn normalize_playback_offset(
    offset: f64,
    duration: f64,
    loop_seconds: Option<LoopSeconds>,
    looping: bool,
) -> f64 {
    match normalize_resume_offset(offset, duration, loop_seconds, looping) {
        ResumeOffset::Start(position) => position,
        ResumeOffset::Finished => offset,
    }
}

pub(super) fn normalize_resume_offset(
    offset: f64,
    duration: f64,
    loop_seconds: Option<LoopSeconds>,
    looping: bool,
) -> ResumeOffset {
    if duration <= 0.0 || !duration.is_finite() {
        return ResumeOffset::Finished;
    }

    let offset = offset.max(0.0);
    if let Some(LoopSeconds { start, end }) = loop_seconds {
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
        let region = LoopSeconds {
            start: 0.25,
            end: 0.75,
        };
        assert_start_close(normalize_resume_offset(0.1, 1.0, Some(region), true), 0.1);
        assert_start_close(normalize_resume_offset(0.5, 1.0, Some(region), true), 0.5);
        assert_start_close(normalize_resume_offset(0.75, 1.0, Some(region), true), 0.25);
        assert_start_close(normalize_resume_offset(1.1, 1.0, Some(region), true), 0.6);
    }

    #[test]
    fn loop_regions_resolve_frames_at_the_source_rate() {
        // A 22,050 Hz sound decoded by the browser into a 48 kHz buffer still
        // places frame loop points at 22,050 Hz.
        let frames = LoopRegion::frames(11_025..).unwrap();
        assert_eq!(
            resolve_loop_seconds(frames, 22_050, 2.0).unwrap(),
            LoopSeconds {
                start: 0.5,
                end: 2.0
            }
        );
        let seconds = LoopRegion::seconds(0.05..0.24).unwrap();
        let resolved = resolve_loop_seconds(seconds, 48_000, 0.277).unwrap();
        assert!((resolved.start - 0.05).abs() < 1.0 / 48_000.0);
        assert!((resolved.end - 0.24).abs() < 1.0 / 48_000.0);
        // An end written as the duration is the end, at f32 precision.
        for duration in [0.1_f64, 0.2] {
            let whole = LoopRegion::seconds(0.0..duration as f32).unwrap();
            let resolved = resolve_loop_seconds(whole, 44_100, duration).unwrap();
            assert_eq!(resolved.start, 0.0);
            assert!((resolved.end - duration).abs() < 1.0 / 44_100.0);
        }
        for past_the_end in [0.3..0.4, 0.05..0.4] {
            let region = LoopRegion::seconds(past_the_end).unwrap();
            assert!(resolve_loop_seconds(region, 48_000, 0.277).is_err());
        }
    }

    #[test]
    fn elapsed_accumulation_uses_pitch_in_effect_for_segment() {
        assert_eq!(accumulate_elapsed_offset(0.25, 10.0, 11.5, 2.0), 3.25);
        assert_eq!(accumulate_elapsed_offset(0.25, 10.0, 9.0, 2.0), 0.25);
    }
}

#[cfg(test)]
mod transition_tests {
    use engine_core::PlayParams;

    use super::*;

    #[test]
    fn paused_loop_to_one_shot_resumes_the_remainder() {
        let old = PlayParams::default().looped();
        let elapsed = accumulate_elapsed_offset(0.0, 0.0, 2.25, old.pitch);
        let paused = normalize_playback_offset(elapsed, 1.0, None, old.looping);
        // Changing parameters while paused adds no wall-clock elapsed time.
        let changed = normalize_playback_offset(paused, 1.0, None, old.looping);
        assert_eq!(
            normalize_resume_offset(changed, 1.0, None, false),
            ResumeOffset::Start(0.25)
        );
    }

    #[test]
    fn live_loop_to_one_shot_then_pause_preserves_current_pass() {
        let old = PlayParams::default().pitch(2.0).looped();
        let elapsed = accumulate_elapsed_offset(0.0, 0.0, 1.125, old.pitch);
        let changed = normalize_playback_offset(elapsed, 1.0, None, old.looping);
        let new = PlayParams::default().pitch(0.5);
        let after_change = accumulate_elapsed_offset(changed, 1.125, 1.625, new.pitch);
        let paused = normalize_playback_offset(after_change, 1.0, None, new.looping);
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
            normalize_playback_offset(1.25, 1.0, None, PlayParams::default().looping),
            1.25
        );
    }
}
