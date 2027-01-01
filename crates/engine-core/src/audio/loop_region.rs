//! Loop regions: the section of a sound that repeats after its intro.
//!
//! `LoopRegion` is a backend-neutral value in seconds or sample frames.
//! Backends resolve it against a sound's own sample rate and length
//! (`frame_range`), or read its bounds per rate while streaming; how each host
//! loops is documented in ADR 0034.

use std::ops::{Bound, Range, RangeBounds};

use crate::Result;

/// The section of a sound that repeats after an intro: everything before the
/// start plays once, then `start..end` loops until the voice stops.
///
/// Bounds are seconds or sample frames from the beginning of the sound. Frames
/// count at the sound's own sample rate, which is how music tools and loop
/// tags usually express loop points. Leave the end open to loop through the
/// end of the sound:
///
/// ```
/// # use engine_core::LoopRegion;
/// # fn main() -> anyhow::Result<()> {
/// let seconds = LoopRegion::seconds(4.2..38.6)?;
/// let frames = LoopRegion::frames(185_220..1_702_260)?;
/// let to_the_end = LoopRegion::frames(185_220..)?;
/// # Ok(())
/// # }
/// ```
///
/// Loop regions are chosen when `Audio::play` is called. Later
/// `Audio::set_params` calls can adjust live parameters, but cannot add,
/// replace, or clear a loop region for an existing queued or active voice.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LoopRegion {
    bounds: LoopBounds,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum LoopBounds {
    Seconds { start: f32, end: Option<f32> },
    Frames { start: u64, end: Option<u64> },
}

impl LoopRegion {
    /// Builds a loop region from seconds: `start..end`, or `start..` to loop
    /// through the end of the sound. An omitted start is 0.
    ///
    /// Bounds must be finite, `start` must be non-negative, and `start` must
    /// be less than `end`. The constructor does not know the duration.
    /// Keep the bounds inside the sound. A streaming backend may not
    /// reject a region outside it.
    pub fn seconds(range: impl RangeBounds<f32>) -> Result<Self> {
        let start = match range.start_bound() {
            Bound::Included(start) | Bound::Excluded(start) => *start,
            Bound::Unbounded => 0.0,
        };
        let end = match range.end_bound() {
            Bound::Included(end) | Bound::Excluded(end) => Some(*end),
            Bound::Unbounded => None,
        };
        if !start.is_finite() || end.is_some_and(|end| !end.is_finite()) {
            anyhow::bail!("loop region bounds must be finite seconds");
        }
        if start < 0.0 {
            anyhow::bail!("loop region start must be non-negative");
        }
        if end.is_some_and(|end| start >= end) {
            anyhow::bail!("loop region start must be before end");
        }
        Ok(Self {
            bounds: LoopBounds::Seconds { start, end },
        })
    }

    /// Builds a loop region from sample frames: `start..end` (end exclusive),
    /// `start..=last`, or `start..` through the end of the sound. An omitted
    /// start is frame 0. Frames use the sound's sample rate when known.
    /// For a URL-backed browser MP3, use `seconds` to avoid interpreting
    /// frames at the audio context's rate.
    pub fn frames(range: impl RangeBounds<u64>) -> Result<Self> {
        let start = match range.start_bound() {
            Bound::Included(start) => *start,
            Bound::Excluded(start) => start.saturating_add(1),
            Bound::Unbounded => 0,
        };
        let end = match range.end_bound() {
            Bound::Included(last) => Some(last.saturating_add(1)),
            Bound::Excluded(end) => Some(*end),
            Bound::Unbounded => None,
        };
        if end.is_some_and(|end| start >= end) {
            anyhow::bail!("loop region start must be before end");
        }
        Ok(Self {
            bounds: LoopBounds::Frames { start, end },
        })
    }

    /// The loop start as a sample frame at `sample_rate` (seconds round to
    /// the nearest frame).
    pub fn start_frame(self, sample_rate: u32) -> u64 {
        match self.bounds {
            LoopBounds::Seconds { start, .. } => seconds_to_frame(start, sample_rate),
            LoopBounds::Frames { start, .. } => start,
        }
    }

    /// The loop end as a sample frame at `sample_rate`, or `None` when the
    /// loop runs through the end of the sound.
    pub fn end_frame(self, sample_rate: u32) -> Option<u64> {
        match self.bounds {
            LoopBounds::Seconds { end, .. } => end.map(|end| seconds_to_frame(end, sample_rate)),
            LoopBounds::Frames { end, .. } => end,
        }
    }

    /// The loop start in seconds, for a sound at `sample_rate`.
    pub fn start_seconds(self, sample_rate: u32) -> f64 {
        match self.bounds {
            LoopBounds::Seconds { start, .. } => start as f64,
            LoopBounds::Frames { start, .. } => start as f64 / sample_rate.max(1) as f64,
        }
    }

    /// The loop end in seconds, for a sound at `sample_rate`, or `None` when
    /// the loop runs through the end of the sound.
    pub fn end_seconds(self, sample_rate: u32) -> Option<f64> {
        match self.bounds {
            LoopBounds::Seconds { end, .. } => end.map(f64::from),
            LoopBounds::Frames { end, .. } => end.map(|end| end as f64 / sample_rate.max(1) as f64),
        }
    }

    /// Resolves the region against a sound of `total_frames` at
    /// `sample_rate`: an open end becomes `total_frames`. Fails when the
    /// region is empty or reaches past the sound. Seconds compare with the
    /// sound's duration at `f32` precision, so an end written as the duration
    /// (such as `0.1` for a 0.1 s sound) is the end of the sound.
    pub fn frame_range(self, sample_rate: u32, total_frames: u64) -> Result<Range<u64>> {
        let (start, end) = match self.bounds {
            LoopBounds::Seconds { start, end } => {
                let duration = (total_frames as f64 / sample_rate.max(1) as f64) as f32;
                if start >= duration || end.is_some_and(|end| end > duration) {
                    anyhow::bail!("loop region exceeds the sound's duration of {duration}s");
                }
                let end = end.map_or(total_frames, |end| {
                    seconds_to_frame(end, sample_rate).min(total_frames)
                });
                (seconds_to_frame(start, sample_rate), end)
            }
            LoopBounds::Frames { start, end } => (start, end.unwrap_or(total_frames)),
        };
        if start >= end || end > total_frames {
            anyhow::bail!(
                "loop region frames {start}..{end} do not fit the sound's {total_frames} frames"
            );
        }
        Ok(start..end)
    }
}

fn seconds_to_frame(seconds: f32, sample_rate: u32) -> u64 {
    (seconds as f64 * sample_rate as f64).round() as u64
}
