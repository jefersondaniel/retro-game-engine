//! Fixed-capacity ring of interleaved `i16` samples.
//!
//! Streamed voices queue decoded PCM here and game-fed PCM streams buffer
//! pushed samples here. It allocates once, at construction, so the mix path
//! and pushes never allocate.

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
