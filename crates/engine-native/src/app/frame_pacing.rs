//! Native frame timing: frame numbers, `dt`, game-visible time, and a frame
//! limiter for displays without vsync.
//!
//! `NativeFrameDriver` turns the time each frame starts into the values a
//! frame hands the game: `dt` (zero on the first frame and after focus loss
//! or suspend, capped at `host::MAX_FRAME_DT`), and `FrameTime` (monotonic
//! elapsed time since startup and wall-clock time). Native pacing is
//! variable: frames follow the display.
//!
//! The event loop polls, so frames run back to back and the swap interval
//! (vsync) paces them. When the swap interval cannot be set, the loop would
//! spin as fast as the GPU allows; `NativeFrameLimiter` then holds frames to
//! the display's refresh rate by waiting until the next deadline.

use std::time::{Duration, Instant, SystemTime};

use engine_core::{host::MAX_FRAME_DT, FramePacing, FrameTime};

#[derive(Debug)]
pub(super) struct NativeFrameDriver {
    started: Instant,
    next_frame: u64,
    previous_frame_started: Instant,
    reset_next_dt: bool,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct NativeFrameStep {
    pub(super) frame: u64,
    pub(super) dt: Duration,
    pub(super) time: FrameTime,
}

impl NativeFrameDriver {
    pub(super) fn new() -> Self {
        let now = Instant::now();
        Self {
            started: now,
            next_frame: 0,
            previous_frame_started: now,
            reset_next_dt: false,
        }
    }

    /// The next frame reports a zero `dt`, so time spent unfocused or
    /// suspended is not simulated.
    pub(super) fn reset_next_dt(&mut self) {
        self.reset_next_dt = true;
    }

    pub(super) fn begin_frame(&mut self) -> NativeFrameStep {
        self.begin_frame_at(Instant::now(), SystemTime::now())
    }

    /// The time for a callback outside the frame loop (graphics reset).
    pub(super) fn time_now(&self) -> FrameTime {
        self.time_at(Instant::now(), SystemTime::now())
    }

    fn begin_frame_at(&mut self, now: Instant, wall: SystemTime) -> NativeFrameStep {
        let frame = self.next_frame;
        let reset_dt = std::mem::take(&mut self.reset_next_dt);
        let dt = if frame == 0 || reset_dt {
            Duration::ZERO
        } else {
            now.saturating_duration_since(self.previous_frame_started)
                .min(MAX_FRAME_DT)
        };
        self.previous_frame_started = now;
        self.next_frame = self.next_frame.saturating_add(1);
        NativeFrameStep {
            frame,
            dt,
            time: self.time_at(now, wall),
        }
    }

    fn time_at(&self, now: Instant, wall: SystemTime) -> FrameTime {
        FrameTime::new_for_host(
            now.saturating_duration_since(self.started),
            wall.duration_since(SystemTime::UNIX_EPOCH)
                .unwrap_or_default(),
            FramePacing::Variable,
        )
    }
}

/// Holds frames to a fixed interval when vsync is unavailable.
#[derive(Debug, Default)]
pub(super) struct NativeFrameLimiter {
    next_frame: Option<Instant>,
}

impl NativeFrameLimiter {
    /// With no interval, draw now. Otherwise return the deadline to wait
    /// until, or `None` when the next frame is due and its deadline was
    /// scheduled. A late frame does not try to catch up with a burst.
    pub(super) fn wait_until(
        &mut self,
        interval: Option<Duration>,
        now: Instant,
    ) -> Option<Instant> {
        let Some(interval) = interval else {
            self.next_frame = None;
            return None;
        };
        if let Some(next) = self.next_frame.filter(|next| now < *next) {
            return Some(next);
        }
        let following = self.next_frame.unwrap_or(now) + interval;
        self.next_frame = Some(if following <= now {
            now + interval
        } else {
            following
        });
        None
    }
}

/// The frame interval for a display refresh rate in millihertz, or 60 Hz
/// when the platform does not report one. iOS has no software frame limit
/// (`gl/context_ios.rs`), so only glutin hosts and tests use it.
#[cfg_attr(target_os = "ios", allow(dead_code))]
pub(super) fn refresh_interval(refresh_millihertz: Option<u32>) -> Duration {
    let millihertz = refresh_millihertz
        .filter(|rate| *rate >= 1_000)
        .unwrap_or(60_000);
    Duration::from_secs_f64(1_000.0 / f64::from(millihertz))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn driver_at(start: Instant, next_frame: u64) -> NativeFrameDriver {
        NativeFrameDriver {
            started: start,
            next_frame,
            previous_frame_started: start,
            reset_next_dt: false,
        }
    }

    fn wall() -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000)
    }

    #[test]
    fn frame_driver_reports_zero_then_elapsed_dt() {
        let start = Instant::now();
        let mut driver = driver_at(start, 0);

        let first = driver.begin_frame_at(start + Duration::from_millis(5), wall());
        assert_eq!(first.frame, 0);
        assert_eq!(first.dt, Duration::ZERO);
        assert_eq!(first.time.elapsed(), Duration::from_millis(5));
        assert_eq!(first.time.unix_time(), Duration::from_secs(1_700_000_000));
        assert_eq!(first.time.pacing(), FramePacing::Variable);

        let second = driver.begin_frame_at(start + Duration::from_millis(21), wall());
        assert_eq!(second.frame, 1);
        assert_eq!(second.dt, Duration::from_millis(16));
        assert_eq!(second.time.elapsed(), Duration::from_millis(21));
    }

    #[test]
    fn frame_driver_saturates_frame_counter() {
        let start = Instant::now();
        let mut driver = driver_at(start, u64::MAX);
        let step = driver.begin_frame_at(start + Duration::from_millis(1), wall());
        assert_eq!(step.frame, u64::MAX);
        assert_eq!(driver.next_frame, u64::MAX);
    }

    #[test]
    fn frame_driver_caps_long_stalls_but_elapsed_keeps_counting() {
        let start = Instant::now();
        let mut driver = driver_at(start, 0);
        assert_eq!(driver.begin_frame_at(start, wall()).dt, Duration::ZERO);
        let stalled = driver.begin_frame_at(start + Duration::from_secs(5), wall());
        assert_eq!(stalled.dt, MAX_FRAME_DT);
        assert_eq!(stalled.time.elapsed(), Duration::from_secs(5));
    }

    #[test]
    fn frame_driver_resets_lifecycle_gap_once() {
        let start = Instant::now();
        let mut driver = driver_at(start, 0);
        assert_eq!(driver.begin_frame_at(start, wall()).dt, Duration::ZERO);
        assert_eq!(
            driver
                .begin_frame_at(start + Duration::from_millis(16), wall())
                .dt,
            Duration::from_millis(16)
        );

        driver.reset_next_dt();
        assert_eq!(
            driver
                .begin_frame_at(start + Duration::from_secs(10), wall())
                .dt,
            Duration::ZERO
        );
        assert_eq!(
            driver
                .begin_frame_at(start + Duration::from_millis(10_016), wall())
                .dt,
            Duration::from_millis(16)
        );
    }

    #[test]
    fn limiter_draws_immediately_with_vsync() {
        let mut limiter = NativeFrameLimiter::default();
        let now = Instant::now();
        assert_eq!(limiter.wait_until(None, now), None);
        assert_eq!(limiter.wait_until(None, now), None);
    }

    #[test]
    fn limiter_spaces_frames_by_the_interval_without_bursting() {
        let mut limiter = NativeFrameLimiter::default();
        let interval = Duration::from_millis(16);
        let start = Instant::now();
        assert_eq!(limiter.wait_until(Some(interval), start), None);
        assert_eq!(
            limiter.wait_until(Some(interval), start + Duration::from_millis(4)),
            Some(start + interval)
        );
        assert_eq!(limiter.wait_until(Some(interval), start + interval), None);
        // Far behind: the next deadline is one interval from now, not a
        // run of overdue frames.
        let late = start + Duration::from_millis(500);
        assert_eq!(limiter.wait_until(Some(interval), late), None);
        assert_eq!(
            limiter.wait_until(Some(interval), late + Duration::from_millis(1)),
            Some(late + interval)
        );
    }

    #[test]
    fn refresh_interval_defaults_to_60_hz() {
        assert_eq!(refresh_interval(None), Duration::from_secs_f64(1.0 / 60.0));
        assert_eq!(
            refresh_interval(Some(0)),
            Duration::from_secs_f64(1.0 / 60.0)
        );
        assert_eq!(
            refresh_interval(Some(144_000)),
            Duration::from_secs_f64(1.0 / 144.0)
        );
    }
}
