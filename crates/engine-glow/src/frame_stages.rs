//! Frame-stage timing, compiled in only with the `frame-stages` feature.
//!
//! A host that records frame stages (`engine-native`'s recorder) reads two
//! clocks around each stage of a frame: the monotonic clock, for elapsed
//! time, and the calling thread's CPU clock, for the time the thread ran.
//! Elapsed time well above thread CPU time means the thread waited (on the
//! driver, the GPU, the scheduler): it doesn't say for what. This module
//! holds the clocks, a stage's accumulated span, and the renderer's own
//! stages, which `GlowRenderer` fills in during `render`.
//!
//! Without the feature none of this exists: no clock is read, nothing is
//! stored, and the render path has no extra branch.
//!
//! On Unix hosts (Linux, Android, macOS, iOS) both clocks come from
//! `clock_gettime`: `CLOCK_MONOTONIC`, the clock Android's compositor stamps
//! presentation times with, so the two can be joined once the epoch is
//! known; and `CLOCK_THREAD_CPUTIME_ID`. Elsewhere elapsed time comes from
//! `Instant` and thread CPU time is reported as unavailable, never as zero.

use engine_gl::PresentPass;

/// One reading of both clocks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StageReading {
    /// Monotonic nanoseconds. On Unix, `CLOCK_MONOTONIC`'s own value; elsewhere
    /// nanoseconds since the first reading in the process.
    pub monotonic_ns: u64,
    /// The calling thread's CPU nanoseconds, `None` where the host can't
    /// read them.
    pub thread_cpu_ns: Option<u64>,
}

/// The two clocks a stage is measured with.
pub struct StageClock;

impl StageClock {
    /// Read both clocks now.
    #[inline]
    pub fn now() -> StageReading {
        StageReading {
            monotonic_ns: monotonic_ns(),
            thread_cpu_ns: thread_cpu_ns(),
        }
    }

    /// Whether `monotonic_ns` is `CLOCK_MONOTONIC`'s own value, so it can be
    /// joined with other timestamps of that clock.
    pub const MONOTONIC_IS_SYSTEM_CLOCK: bool = cfg!(unix);

    /// The resolution `clock_getres` gives the monotonic clock, where known.
    pub fn monotonic_resolution_ns() -> Option<u64> {
        resolution_ns(clock::MONOTONIC)
    }

    /// The resolution `clock_getres` gives the thread CPU clock, where known.
    pub fn thread_cpu_resolution_ns() -> Option<u64> {
        resolution_ns(clock::THREAD_CPU)
    }
}

/// Time spent in one stage of a frame, added up over every time the frame
/// entered it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct StageSpan {
    /// Monotonic nanoseconds.
    pub elapsed_ns: u64,
    /// Thread CPU nanoseconds; `None` when a reading was unavailable.
    pub thread_cpu_ns: Option<u64>,
    /// How many times the frame entered the stage: 0 means it didn't run,
    /// which is not the same as running for no time.
    pub entries: u32,
}

impl StageSpan {
    /// Add the time from `start` to `end`.
    #[inline]
    pub fn add(&mut self, start: StageReading, end: StageReading) {
        self.elapsed_ns += end.monotonic_ns.saturating_sub(start.monotonic_ns);
        let cpu = match (start.thread_cpu_ns, end.thread_cpu_ns) {
            (Some(start), Some(end)) => Some(end.saturating_sub(start)),
            _ => None,
        };
        self.thread_cpu_ns = match (self.entries, self.thread_cpu_ns, cpu) {
            (0, _, cpu) => cpu,
            (_, Some(total), Some(cpu)) => Some(total + cpu),
            _ => None,
        };
        self.entries += 1;
    }

    /// Add the time from `start` to now, and give now.
    #[inline]
    pub fn add_until_now(&mut self, start: StageReading) -> StageReading {
        let end = StageClock::now();
        self.add(start, end);
        end
    }
}

/// The renderer's stages, in the order a frame runs them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RendererStage {
    /// Frame setup before extraction: freed textures, the frame's layer
    /// runs, and binding the offscreen image when there is one.
    Begin,
    /// Extracting changed layers and building their batches.
    Extraction,
    /// Planning the frame's commands and texture residency.
    Planning,
    /// Sending changed layers' vertices and indices.
    GeometryUpload,
    /// Texture actions and draw commands, in order, and committing them.
    Submission,
    /// Drawing the offscreen image onto the drawable.
    Present,
}

impl RendererStage {
    pub const COUNT: usize = 6;
    pub const ALL: [Self; Self::COUNT] = [
        Self::Begin,
        Self::Extraction,
        Self::Planning,
        Self::GeometryUpload,
        Self::Submission,
        Self::Present,
    ];

    /// A short name for reports.
    pub fn name(self) -> &'static str {
        match self {
            Self::Begin => "render_begin",
            Self::Extraction => "extraction",
            Self::Planning => "planning",
            Self::GeometryUpload => "geometry_upload",
            Self::Submission => "submission",
            Self::Present => "present",
        }
    }
}

/// What the last `render` spent in each of its stages, and what its present
/// pass submitted. A stage that didn't run has no entries.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RendererStages {
    pub spans: [StageSpan; RendererStage::COUNT],
    /// The present pass; all zero when the frame went straight to the
    /// drawable or no pass ran.
    pub present: PresentPass,
    /// Whether the scene went to the offscreen image.
    pub offscreen: bool,
}

impl RendererStages {
    #[inline]
    pub fn span_mut(&mut self, stage: RendererStage) -> &mut StageSpan {
        &mut self.spans[stage as usize]
    }

    pub fn span(&self, stage: RendererStage) -> StageSpan {
        self.spans[stage as usize]
    }
}

fn resolution_ns(clock: clock::Id) -> Option<u64> {
    clock::resolution(clock)
}

#[inline]
fn monotonic_ns() -> u64 {
    clock::read(clock::MONOTONIC).unwrap_or_else(clock::fallback_monotonic_ns)
}

#[inline]
fn thread_cpu_ns() -> Option<u64> {
    clock::read(clock::THREAD_CPU)
}

#[cfg(unix)]
mod clock {
    pub(super) type Id = libc::clockid_t;
    pub(super) const MONOTONIC: Id = libc::CLOCK_MONOTONIC;
    pub(super) const THREAD_CPU: Id = libc::CLOCK_THREAD_CPUTIME_ID;

    const NANOS_PER_SECOND: u64 = 1_000_000_000;

    #[inline]
    pub(super) fn read(clock: Id) -> Option<u64> {
        let mut time = libc::timespec {
            tv_sec: 0,
            tv_nsec: 0,
        };
        // SAFETY: `time` is a valid, writable timespec.
        let result = unsafe { libc::clock_gettime(clock, &mut time) };
        (result == 0).then(|| nanoseconds(time))
    }

    pub(super) fn resolution(clock: Id) -> Option<u64> {
        let mut time = libc::timespec {
            tv_sec: 0,
            tv_nsec: 0,
        };
        // SAFETY: `time` is a valid, writable timespec.
        let result = unsafe { libc::clock_getres(clock, &mut time) };
        (result == 0).then(|| nanoseconds(time))
    }

    /// Never reached in practice: `CLOCK_MONOTONIC` can't fail on these
    /// hosts. A zero marks the failed reading rather than inventing a time.
    #[cold]
    pub(super) fn fallback_monotonic_ns() -> u64 {
        0
    }

    fn nanoseconds(time: libc::timespec) -> u64 {
        (time.tv_sec as u64) * NANOS_PER_SECOND + time.tv_nsec as u64
    }
}

#[cfg(not(unix))]
mod clock {
    use std::sync::OnceLock;
    use std::time::Instant;

    pub(super) type Id = ();
    pub(super) const MONOTONIC: Id = ();
    pub(super) const THREAD_CPU: Id = ();

    static EPOCH: OnceLock<Instant> = OnceLock::new();

    /// Only the monotonic clock has a portable reading here, through
    /// `fallback_monotonic_ns`.
    #[inline]
    pub(super) fn read(_: Id) -> Option<u64> {
        None
    }

    pub(super) fn resolution(_: Id) -> Option<u64> {
        None
    }

    pub(super) fn fallback_monotonic_ns() -> u64 {
        EPOCH.get_or_init(Instant::now).elapsed().as_nanos() as u64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reading(monotonic_ns: u64, thread_cpu_ns: Option<u64>) -> StageReading {
        StageReading {
            monotonic_ns,
            thread_cpu_ns,
        }
    }

    #[test]
    fn a_span_adds_every_entry_and_counts_them() {
        let mut span = StageSpan::default();
        span.add(reading(100, Some(10)), reading(160, Some(30)));
        span.add(reading(200, Some(40)), reading(210, Some(45)));
        assert_eq!(
            span,
            StageSpan {
                elapsed_ns: 70,
                thread_cpu_ns: Some(25),
                entries: 2,
            }
        );
    }

    #[test]
    fn an_unavailable_cpu_reading_makes_the_span_unavailable_not_zero() {
        let mut span = StageSpan::default();
        span.add(reading(0, None), reading(50, None));
        assert_eq!(span.thread_cpu_ns, None);
        let mut span = StageSpan::default();
        span.add(reading(0, Some(1)), reading(50, Some(9)));
        span.add(reading(60, None), reading(70, Some(20)));
        assert_eq!(
            span.thread_cpu_ns, None,
            "one missing entry spoils the total"
        );
        assert_eq!(span.elapsed_ns, 60);
    }

    #[test]
    fn a_stage_that_never_ran_has_no_entries() {
        let stages = RendererStages::default();
        for stage in RendererStage::ALL {
            assert_eq!(stages.span(stage).entries, 0, "{}", stage.name());
        }
    }

    #[test]
    fn the_clocks_move_forward() {
        let start = StageClock::now();
        let mut work = 0u64;
        for value in 0..10_000u64 {
            work = work.wrapping_add(value * value);
        }
        std::hint::black_box(work);
        let end = StageClock::now();
        assert!(end.monotonic_ns >= start.monotonic_ns);
        if cfg!(unix) {
            assert!(end.thread_cpu_ns.unwrap() >= start.thread_cpu_ns.unwrap());
        }
    }
}
