//! How much sound to keep queued ahead of a device.

use std::time::Duration;

/// Keeps the queue short, because a new sound is heard only after what is
/// queued already, and makes it longer for a device that nearly empties it:
/// one that takes a lot at once, or a computer that wakes the sound thread
/// late.
pub struct Cushion {
    sample_rate: u32,
    target: Duration,
    /// Looks to come that say nothing about the device yet.
    settling: u32,
}

impl Cushion {
    /// Between two looks at the queue.
    pub const REST: Duration = Duration::from_millis(5);
    /// The longest queue.
    pub const MOST: Duration = Duration::from_millis(50);
    const FIRST: Duration = Duration::from_millis(30);
    /// Finding less than this queued makes it a step longer. Android takes
    /// whole blocks of 10 ms, two of which leave a little less.
    const LOW: Duration = Duration::from_millis(11);
    const STEP: Duration = Duration::from_millis(10);
    /// A tenth of a second: a device that starts fills its own buffers first.
    const SETTLING: u32 = 20;

    pub fn new(sample_rate: u32) -> Self {
        Self {
            sample_rate,
            target: Self::FIRST,
            settling: Self::SETTLING,
        }
    }

    /// Frames of sound in `time`, at this rate.
    pub fn frames(&self, time: Duration) -> usize {
        (time.as_secs_f64() * f64::from(self.sample_rate)).ceil() as usize
    }

    /// Frames to add to a queue that holds `queued`.
    pub fn missing(&mut self, queued: usize) -> usize {
        if self.settling > 0 {
            self.settling -= 1;
        } else if queued == 0 {
            // The sound was interrupted: once is enough.
            self.target = Self::MOST;
        } else if queued < self.frames(Self::LOW) {
            self.target = Self::MOST.min(self.target + Self::STEP);
        }
        self.frames(self.target).saturating_sub(queued)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Milliseconds queued after each of `taken` was taken and replaced.
    fn queued_after(taken: &[usize]) -> Vec<usize> {
        let mut cushion = Cushion::new(1_000);
        for _ in 0..Cushion::SETTLING {
            assert_eq!(cushion.missing(0), 30);
        }
        let mut queued = 30_usize;
        let after = taken.iter().map(|taken| {
            queued = queued.saturating_sub(*taken);
            queued += cushion.missing(queued);
            queued
        });
        after.collect()
    }

    #[test]
    fn a_device_that_takes_little_at_once_keeps_a_short_queue() {
        assert_eq!(queued_after(&[10, 0, 19, 5]), [30, 30, 30, 30]);
    }

    #[test]
    fn a_device_that_takes_much_at_once_gets_a_longer_one() {
        assert_eq!(queued_after(&[20, 20, 20]), [40, 40, 40]);
        // 21 ms, a common size, then more than there is, which was heard.
        assert_eq!(queued_after(&[21, 21, 21]), [40, 40, 40]);
        assert_eq!(queued_after(&[60, 60, 60, 0]), [50, 50, 50, 50]);
    }
}
