//! How much sound to keep queued ahead of a device.

use std::time::Duration;

/// Keeps the queue short, because a new sound is heard only after what is
/// queued already. It starts long and shrinks to twice what the device takes at
/// once: when the thread comes too late for one take, the next is still
/// covered, and the queue gets longer before anyone hears a gap. It never gets
/// shorter after that.
pub struct Cushion {
    sample_rate: u32,
    /// Frames to keep queued.
    target: usize,
    /// Frames queued after the last look.
    held: usize,
    /// The most frames gone between two looks while it settles.
    most_taken: usize,
    /// Looks since the device first took something, up to `SETTLED`.
    looks: u32,
}

impl Cushion {
    /// Between two looks at the queue.
    pub const REST: Duration = Duration::from_millis(5);
    /// The longest queue, and the first.
    pub const MOST: Duration = Duration::from_millis(50);
    const LEAST: Duration = Duration::from_millis(30);
    /// Less than this left makes it a step longer. Android takes whole blocks
    /// of 10 ms, and 30 ms less two of them is a little less.
    const LOW: Duration = Duration::from_millis(11);
    const STEP: Duration = Duration::from_millis(10);
    /// A device that starts fills its own buffers first, which says nothing
    /// about what it takes later.
    const STARTED: u32 = 10;
    /// Long enough after that to see the largest common device take twice.
    const SETTLED: u32 = 30;

    pub fn new(sample_rate: u32) -> Self {
        let mut cushion = Self {
            sample_rate,
            target: 0,
            held: 0,
            most_taken: 0,
            looks: 0,
        };
        cushion.target = cushion.frames(Self::MOST);
        cushion
    }

    /// Frames of sound in `time`, at this rate.
    pub fn frames(&self, time: Duration) -> usize {
        (time.as_secs_f64() * f64::from(self.sample_rate)).ceil() as usize
    }

    /// Frames to add to a queue that holds `queued`.
    pub fn missing(&mut self, queued: usize) -> usize {
        let taken = self.held.saturating_sub(queued);
        let [least, low, most] = [Self::LEAST, Self::LOW, Self::MOST].map(|time| self.frames(time));
        if self.looks < Self::SETTLED {
            if self.looks > 0 || taken > 0 {
                self.looks += 1;
            }
            if self.looks > Self::STARTED {
                self.most_taken = self.most_taken.max(taken);
            }
            if self.looks == Self::SETTLED {
                self.target = (2 * self.most_taken).clamp(least, most);
            }
        } else if queued == 0 {
            // The sound was interrupted: once is enough.
            self.target = most;
        } else if queued < low {
            self.target = most.min(self.target + self.frames(Self::STEP));
        }
        let missing = self.target.saturating_sub(queued);
        self.held = queued + missing;
        missing
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A queue in milliseconds, and the device that empties it.
    struct Device {
        cushion: Cushion,
        queued: usize,
    }

    impl Device {
        fn new() -> Self {
            let mut cushion = Cushion::new(1_000);
            let queued = cushion.missing(0);
            assert_eq!(queued, 50);
            Self { cushion, queued }
        }

        /// Takes `taken` before every one of `looks`, and returns the queue
        /// after the last.
        fn take(&mut self, taken: usize, looks: u32) -> usize {
            for _ in 0..looks {
                self.queued = self.queued.saturating_sub(taken);
                self.queued += self.cushion.missing(self.queued);
            }
            self.queued
        }

        /// One that took `taken` at once from its start on.
        fn settled(taken: usize) -> Self {
            let mut device = Self::new();
            assert_eq!(device.take(0, 100), 50, "it has not started");
            // Its own buffers.
            assert_eq!(device.take(40, 1), 50);
            for _ in 0..4 {
                assert_eq!(device.take(taken, 1), 50, "a sound may play already");
                assert!(device.take(0, 6) >= 30);
            }
            device.take(taken, 9);
            device
        }
    }

    #[test]
    fn the_queue_is_as_short_as_the_device_allows() {
        for (taken, queued) in [(5, 30), (10, 30), (15, 30), (21, 42), (43, 50)] {
            assert_eq!(Device::settled(taken).queued, queued, "{taken} ms at once");
        }
    }

    #[test]
    fn a_refill_that_comes_a_take_late_is_not_heard_and_makes_it_longer() {
        for taken in [10, 13, 15, 20, 21, 24] {
            let mut device = Device::settled(taken);
            let before = device.queued;
            assert!(before >= 2 * taken, "{taken} ms at once");
            assert!(device.take(2 * taken, 1) > before, "{taken} ms at once");
        }
    }

    #[test]
    fn a_queue_that_nearly_runs_out_gets_longer() {
        let mut device = Device::settled(10);
        assert_eq!(device.take(20, 1), 40);
        assert_eq!(device.take(20, 9), 40);
        assert_eq!(device.take(30, 1), 50);
        assert_eq!(device.take(0, 100), 50, "and stays so");
    }

    #[test]
    fn a_sound_is_interrupted_once() {
        assert_eq!(Device::settled(10).take(45, 1), 50);
    }
}
