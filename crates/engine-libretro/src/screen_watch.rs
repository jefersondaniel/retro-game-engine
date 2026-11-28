//! When to ask the screen's size, and when an answer counts (ADR 0100).
//!
//! Under the output size `Auto` with OpenGL, the core samples the screen at
//! the first frame it draws, at the first frame after each context reset,
//! and every `SAMPLE_INTERVAL` frames between. The first sample of a load is
//! taken as it is, so the first frame is already drawn at the right size. A
//! change after that counts only once two samples in a row agree, so a
//! surface caught mid-resize (a phone turning, a window being dragged) moves
//! nothing; and a sample that fails keeps the last size known, as a frontend
//! briefly without a surface has not changed screens.
//!
//! A frame that takes no sample costs a decrement. One that does costs the
//! probe's few calls and no allocation.
//!
//! The probe itself is `screen_probe.rs`; this file is pure and is tested
//! with scripted samples.

use engine_core::UVec2;

use crate::output_size::plausible_screen;

/// Frames between two samples: once a second at libretro's 60 frames a
/// second, so a turned phone or a resized window is followed within about
/// two seconds (two samples must agree).
const SAMPLE_INTERVAL: u32 = 60;

/// What is known of the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Screen {
    /// No sample was taken yet this load.
    NotSampled,
    /// The core cannot learn the screen's size here.
    Unknown,
    /// The screen is this many pixels.
    Known(UVec2),
}

pub(crate) struct ScreenWatch {
    screen: Screen,
    /// A size seen once that differs from `screen`, waiting for a second
    /// sample to agree.
    candidate: Option<UVec2>,
    frames_until_sample: u32,
}

impl ScreenWatch {
    pub(crate) fn new() -> Self {
        Self {
            screen: Screen::NotSampled,
            candidate: None,
            frames_until_sample: 0,
        }
    }

    pub(crate) fn screen(&self) -> Screen {
        self.screen
    }

    /// Sample at the next frame: the frontend made a new context, maybe on
    /// a new surface.
    pub(crate) fn sample_next_frame(&mut self) {
        self.frames_until_sample = 0;
    }

    /// Call once a drawn frame. `sample` is called when a sample is due,
    /// and gives the screen's size or `None` when it cannot be known.
    pub(crate) fn frame(&mut self, sample: impl FnOnce() -> Option<UVec2>) -> Screen {
        if let Some(frames) = self.frames_until_sample.checked_sub(1) {
            self.frames_until_sample = frames;
            return self.screen;
        }
        self.frames_until_sample = SAMPLE_INTERVAL - 1;
        self.observe(sample().and_then(plausible_screen));
        self.screen
    }

    fn observe(&mut self, sample: Option<UVec2>) {
        let Some(size) = sample else {
            // A failure ends any run of agreeing samples and keeps what is
            // known; on the first sample, nothing is.
            self.candidate = None;
            if self.screen == Screen::NotSampled {
                self.screen = Screen::Unknown;
            }
            return;
        };
        match self.screen {
            Screen::NotSampled => self.screen = Screen::Known(size),
            Screen::Known(known) if known == size => self.candidate = None,
            _ if self.candidate == Some(size) => {
                self.screen = Screen::Known(size);
                self.candidate = None;
            }
            _ => self.candidate = Some(size),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine_core::uvec2;

    const SMALL: UVec2 = uvec2(480, 272);
    const LARGE: UVec2 = uvec2(1920, 1080);

    /// Run frames until the next sample is taken, answering it with
    /// `sample`; the frames before it must not sample.
    fn next_sample(watch: &mut ScreenWatch, sample: Option<UVec2>) -> Screen {
        for _ in 1..SAMPLE_INTERVAL {
            watch.frame(|| panic!("sampled between samples"));
        }
        watch.frame(|| sample)
    }

    #[test]
    fn the_first_sample_counts_at_once() {
        let mut watch = ScreenWatch::new();
        assert_eq!(watch.screen(), Screen::NotSampled);
        assert_eq!(watch.frame(|| Some(SMALL)), Screen::Known(SMALL));
    }

    #[test]
    fn a_first_sample_that_fails_or_is_too_small_is_unknown() {
        let mut watch = ScreenWatch::new();
        assert_eq!(watch.frame(|| None), Screen::Unknown);
        let mut watch = ScreenWatch::new();
        assert_eq!(watch.frame(|| Some(uvec2(1, 1))), Screen::Unknown);
    }

    #[test]
    fn a_change_counts_when_two_samples_in_a_row_agree() {
        let mut watch = ScreenWatch::new();
        watch.frame(|| Some(SMALL));
        assert_eq!(next_sample(&mut watch, Some(LARGE)), Screen::Known(SMALL));
        assert_eq!(next_sample(&mut watch, Some(LARGE)), Screen::Known(LARGE));
    }

    #[test]
    fn a_size_seen_once_moves_nothing() {
        let mut watch = ScreenWatch::new();
        watch.frame(|| Some(SMALL));
        assert_eq!(next_sample(&mut watch, Some(LARGE)), Screen::Known(SMALL));
        assert_eq!(next_sample(&mut watch, Some(SMALL)), Screen::Known(SMALL));
        assert_eq!(next_sample(&mut watch, Some(LARGE)), Screen::Known(SMALL));
    }

    #[test]
    fn failures_keep_the_last_size_and_break_a_run() {
        let mut watch = ScreenWatch::new();
        watch.frame(|| Some(SMALL));
        assert_eq!(next_sample(&mut watch, None), Screen::Known(SMALL));
        assert_eq!(next_sample(&mut watch, Some(LARGE)), Screen::Known(SMALL));
        assert_eq!(next_sample(&mut watch, None), Screen::Known(SMALL));
        assert_eq!(next_sample(&mut watch, Some(LARGE)), Screen::Known(SMALL));
        assert_eq!(
            next_sample(&mut watch, Some(uvec2(1, 1))),
            Screen::Known(SMALL)
        );
    }

    #[test]
    fn a_screen_found_after_an_unknown_start_needs_two_samples() {
        let mut watch = ScreenWatch::new();
        watch.frame(|| None);
        assert_eq!(next_sample(&mut watch, Some(SMALL)), Screen::Unknown);
        assert_eq!(next_sample(&mut watch, Some(SMALL)), Screen::Known(SMALL));
    }

    #[test]
    fn a_context_reset_samples_at_the_next_frame() {
        let mut watch = ScreenWatch::new();
        watch.frame(|| Some(SMALL));
        watch.frame(|| panic!("sampled between samples"));
        watch.sample_next_frame();
        assert_eq!(watch.frame(|| Some(LARGE)), Screen::Known(SMALL));
        assert_eq!(next_sample(&mut watch, Some(LARGE)), Screen::Known(LARGE));
    }
}
