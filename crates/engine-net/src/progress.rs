//! How many messages wait and whether they leave: a link where they only pile up has
//! to end.

use std::collections::VecDeque;
use std::ops::Add;
use std::time::Duration;

/// `Time` is an instant or a time since some start.
pub(crate) struct Progress<Time> {
    /// Bytes given to the message lane so far, and how many of them are done with.
    given: u64,
    done: u64,
    /// For each packet that is not done with, `given` right after it.
    ends: VecDeque<u64>,
    /// While some are not: since when that number has not grown.
    waiting_since: Option<Time>,
}

impl<Time: Copy + Add<Duration, Output = Time>> Progress<Time> {
    pub(crate) fn new() -> Self {
        Self {
            given: 0,
            done: 0,
            ends: VecDeque::new(),
            waiting_since: None,
        }
    }

    pub(crate) fn gave(&mut self, bytes: usize, now: Time) {
        self.given += bytes as u64;
        self.ends.push_back(self.given);
        self.waiting_since.get_or_insert(now);
    }

    /// `waiting` bytes of what was given are not done with.
    pub(crate) fn note(&mut self, waiting: usize, now: Time) {
        let done = self.given.saturating_sub(waiting as u64);
        if waiting == 0 {
            self.waiting_since = None;
        } else if done > self.done {
            self.waiting_since = Some(now);
        }
        self.done = done;
        while self.ends.front().is_some_and(|end| *end <= done) {
            self.ends.pop_front();
        }
    }

    /// Packets that were not done with at the last [`Self::note`], and those given since.
    pub(crate) fn waiting(&self) -> usize {
        self.ends.len()
    }

    /// What waits has the whole time from now.
    pub(crate) fn restart(&mut self, now: Time) {
        self.waiting_since = self.waiting_since.map(|_| now);
    }

    /// When nothing will have moved for `silence`.
    pub(crate) fn deadline(&self, silence: Duration) -> Option<Time> {
        self.waiting_since.map(|since| since + silence)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_standing_still_brings_the_deadline_closer() {
        let at = Duration::from_secs;
        let mut progress = Progress::new();
        assert_eq!(progress.deadline(at(10)), None);
        progress.gave(100, at(5));
        progress.gave(100, at(7));
        progress.note(200, at(8));
        assert_eq!(
            progress.deadline(at(10)),
            Some(at(15)),
            "more to send is no progress"
        );
        progress.gave(100, at(9));
        progress.note(250, at(9));
        assert_eq!(progress.deadline(at(10)), Some(at(19)), "50 are gone");
        progress.restart(at(12));
        assert_eq!(progress.deadline(at(10)), Some(at(22)));
        progress.note(0, at(13));
        assert_eq!(progress.deadline(at(10)), None);
    }

    #[test]
    fn a_packet_waits_until_all_of_it_is_done_with() {
        let mut progress = Progress::new();
        for bytes in [1, 1, 100] {
            progress.gave(bytes, Duration::ZERO);
        }
        assert_eq!(progress.waiting(), 3);
        for (bytes, packets) in [(101, 2), (100, 1), (1, 1), (0, 0)] {
            progress.note(bytes, Duration::ZERO);
            assert_eq!(progress.waiting(), packets, "{bytes} bytes wait");
        }
    }
}
