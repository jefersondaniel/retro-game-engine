//! Frame time and pacing that games read through `ctx.time`.
//!
//! The engine reports time; it does not schedule simulation (principles:
//! no framework-owned fixed tick). A host says how it delivers frames
//! (`FramePacing`), how long the game has been running on a monotonic
//! clock, and the wall-clock time, so games can run their own fixed step,
//! measure themselves, and seed randomness without `Instant` or
//! `SystemTime`, which panic on `wasm32-unknown-unknown`. The shared `dt`
//! cap lives in `host`.

use std::time::Duration;

/// How the host delivers frames.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FramePacing {
    /// Frames follow the display or the browser, so `dt` varies. Desktop,
    /// mobile, and browser hosts.
    Variable,
    /// The host calls the game exactly `hz` times per emulated second, and
    /// `dt` is always `1 / hz`. Libretro: frontends fast-forward, pause, and
    /// step frames by calling more or less often, so a game that runs one
    /// tick per frame stays in step with them and with audio.
    Fixed {
        /// Frames per emulated second.
        hz: u32,
    },
}

/// Time as seen at the start of this frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameTime {
    elapsed: Duration,
    unix_time: Duration,
    pacing: FramePacing,
}

impl FrameTime {
    /// Host constructor: monotonic time since the game started, wall-clock
    /// time since the Unix epoch, and the host's pacing.
    pub const fn new_for_host(elapsed: Duration, unix_time: Duration, pacing: FramePacing) -> Self {
        Self {
            elapsed,
            unix_time,
            pacing,
        }
    }

    /// Time since the game started, on a monotonic host clock. Unlike the
    /// sum of `dt`, it is not capped and keeps counting while the game is
    /// hidden or paused by the host. Use it to measure, not to simulate.
    pub const fn elapsed(&self) -> Duration {
        self.elapsed
    }

    /// Wall-clock time since 1970-01-01 UTC, as the host's clock reports
    /// it. It can jump when the user changes the clock; use it for seeds and
    /// timestamps, not for durations.
    pub const fn unix_time(&self) -> Duration {
        self.unix_time
    }

    /// How the host delivers frames.
    pub const fn pacing(&self) -> FramePacing {
        self.pacing
    }
}

impl Default for FrameTime {
    fn default() -> Self {
        Self::new_for_host(Duration::ZERO, Duration::ZERO, FramePacing::Variable)
    }
}
