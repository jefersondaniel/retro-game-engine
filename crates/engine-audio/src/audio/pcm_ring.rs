//! Fixed-capacity rings of interleaved `i16` samples.
//!
//! Streamed voices queue decoded PCM in a [`PcmRing`]. Game-fed PCM streams
//! read what the game pushed from a [`PcmReader`], whose writing end is on the
//! game thread. Both allocate once, at construction, so the mix path and
//! pushes never allocate.

use ringbuf::traits::{Consumer, Observer};
use ringbuf::HeapCons;

pub(super) struct PcmRing {
    samples: Vec<i16>,
    read: usize,
    len: usize,
}

impl PcmRing {
    pub(super) fn new(capacity: usize) -> Self {
        Self {
            samples: vec![0; capacity],
            read: 0,
            len: 0,
        }
    }

    pub(super) fn len(&self) -> usize {
        self.len
    }

    pub(super) fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub(super) fn remaining(&self) -> usize {
        self.samples.len() - self.len
    }

    pub(super) fn push(&mut self, incoming: &[i16]) {
        debug_assert!(incoming.len() <= self.remaining());
        let capacity = self.samples.len();
        let write = (self.read + self.len) % capacity;
        let first = incoming.len().min(capacity - write);
        self.samples[write..write + first].copy_from_slice(&incoming[..first]);
        self.samples[..incoming.len() - first].copy_from_slice(&incoming[first..]);
        self.len += incoming.len();
    }

    /// The queued samples from the read position up to the end of the
    /// storage or of the queue, whichever comes first: the first of the two
    /// contiguous slices the queue occupies. The rest, if the queue wraps,
    /// starts at index 0 and becomes the front once this part is consumed.
    pub(super) fn front(&self) -> &[i16] {
        let end = self.samples.len().min(self.read + self.len);
        &self.samples[self.read..end]
    }

    pub(super) fn consume(&mut self, count: usize) {
        let count = count.min(self.len);
        self.read = (self.read + count) % self.samples.len();
        self.len -= count;
    }

    /// The read index and the queued length, for tests that compare rings.
    #[cfg(test)]
    pub(super) fn cursor(&self) -> (usize, usize) {
        (self.read, self.len)
    }

    pub(super) fn get(&self, logical_index: usize) -> i16 {
        debug_assert!(logical_index < self.len);
        self.samples[(self.read + logical_index) % self.samples.len()]
    }
}

/// The reading end of a ring that another thread may be writing to.
pub(super) struct PcmReader(HeapCons<i16>);

impl PcmReader {
    pub(super) fn new(samples: HeapCons<i16>) -> Self {
        Self(samples)
    }

    /// Samples queued now. More may arrive at any time; none leave but by
    /// [`Self::consume`].
    pub(super) fn len(&self) -> usize {
        self.0.occupied_len()
    }

    /// The first contiguous part of the queue, as [`PcmRing::front`].
    pub(super) fn front(&self) -> &[i16] {
        self.0.as_slices().0
    }

    pub(super) fn consume(&mut self, count: usize) {
        self.0.skip(count);
    }

    /// The read index and the queued length, for tests that compare rings.
    #[cfg(test)]
    pub(super) fn cursor(&self) -> (usize, usize) {
        (self.0.read_index(), self.len())
    }

    pub(super) fn get(&self, logical_index: usize) -> i16 {
        let (front, back) = self.0.as_slices();
        match front.get(logical_index) {
            Some(sample) => *sample,
            None => back[logical_index - front.len()],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The front slice is the queue's first contiguous part: what `get`
    /// reads from index 0 until the storage wraps or the queue ends.
    #[test]
    fn front_is_the_queue_up_to_the_wrap() {
        let mut ring = PcmRing::new(8);
        assert!(ring.front().is_empty());
        ring.push(&[1, 2, 3, 4, 5, 6]);
        assert_eq!(ring.front(), [1, 2, 3, 4, 5, 6]);
        ring.consume(5);
        ring.push(&[7, 8, 9, 10]);
        // Storage: [9, 10, _, _, _, 6, 7, 8]; the queue is 6, 7, 8, 9, 10.
        assert_eq!(ring.front(), [6, 7, 8]);
        ring.consume(3);
        assert_eq!(ring.front(), [9, 10]);
        for (index, sample) in ring.front().iter().enumerate() {
            assert_eq!(ring.get(index), *sample);
        }
    }
}
