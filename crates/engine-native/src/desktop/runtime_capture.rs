//! Diagnostic capture timing and bounded termination for the native loop.
//!
//! Fixed-frame captures preserve their existing schedule; smoke predicates can
//! wait for asynchronous scene loading without changing production frame pacing.

use super::{RenderStats, RuntimeOptions};

impl RuntimeOptions {
    pub(super) fn should_capture(self, frame: u64, stats: RenderStats) -> bool {
        let Some(earliest) = self.capture_frame else {
            return false;
        };
        match self.capture_ready {
            Some(ready) => frame >= earliest && ready(stats),
            None => frame == earliest,
        }
    }

    pub(super) fn should_stop_after_frame(self, frame: u64, captured: bool) -> bool {
        (self.capture_ready.is_some() && captured)
            || self
                .max_frames
                .is_some_and(|limit| frame.saturating_add(1) >= limit)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ready(stats: RenderStats) -> bool {
        stats.draw_calls >= 2 && stats.texture_uploads == 0
    }

    #[test]
    fn capture_waits_for_earliest_frame_and_settled_scene_then_stops() {
        let options = RuntimeOptions {
            capture_frame: Some(8),
            capture_ready: Some(ready),
            max_frames: Some(20),
            ..RuntimeOptions::default()
        };
        let settled = RenderStats {
            draw_calls: 2,
            ..RenderStats::default()
        };
        let uploading = RenderStats {
            texture_uploads: 1,
            ..settled
        };
        assert!(!options.should_capture(7, settled));
        assert!(!options.should_capture(8, RenderStats::default()));
        assert!(!options.should_capture(9, uploading));
        assert!(!options.should_stop_after_frame(9, false));
        assert!(options.should_capture(10, settled));
        assert!(options.should_stop_after_frame(10, true));
    }

    #[test]
    fn never_ready_capture_exhausts_frame_budget() {
        let options = RuntimeOptions {
            capture_frame: Some(8),
            capture_ready: Some(ready),
            max_frames: Some(20),
            ..RuntimeOptions::default()
        };
        for frame in 0..20 {
            assert!(!options.should_capture(frame, RenderStats::default()));
            assert_eq!(options.should_stop_after_frame(frame, false), frame == 19);
        }
    }

    #[test]
    fn fixed_capture_keeps_exact_frame_and_original_exit_budget() {
        let options = RuntimeOptions {
            capture_frame: Some(8),
            max_frames: Some(11),
            ..RuntimeOptions::default()
        };
        assert!(options.should_capture(8, RenderStats::default()));
        assert!(!options.should_capture(9, RenderStats::default()));
        assert!(!options.should_stop_after_frame(8, true));
        assert!(options.should_stop_after_frame(10, false));
        assert!(!RuntimeOptions::default().should_capture(8, RenderStats::default()));
    }
}
