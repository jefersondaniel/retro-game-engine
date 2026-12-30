//! Queues between the game and the network that cannot grow without end.

use std::collections::VecDeque;

/// Byte strings, limited in number and in bytes together.
#[derive(Debug)]
pub(crate) struct Queue {
    items: VecDeque<Vec<u8>>,
    bytes: usize,
    most_items: usize,
    most_bytes: usize,
}

impl Queue {
    pub(crate) fn new(most_items: usize, most_bytes: usize) -> Self {
        Self {
            items: VecDeque::new(),
            bytes: 0,
            most_items,
            most_bytes,
        }
    }

    fn fits(&self, size: usize) -> bool {
        self.items.len() < self.most_items && self.bytes + size <= self.most_bytes
    }

    /// Adds `item`, or gives it back when the queue is full.
    pub(crate) fn push(&mut self, item: Vec<u8>) -> Result<(), Vec<u8>> {
        if !self.fits(item.len()) {
            return Err(item);
        }
        self.bytes += item.len();
        self.items.push_back(item);
        Ok(())
    }

    /// Adds `item` even to a full queue.
    pub(crate) fn push_beyond(&mut self, item: Vec<u8>) {
        self.bytes += item.len();
        self.items.push_back(item);
    }

    /// Adds `item` and drops the oldest ones it needs the place of. Returns how
    /// many were dropped, `item` itself included when it could never fit.
    pub(crate) fn push_newest(&mut self, item: Vec<u8>) -> usize {
        let mut dropped = 0;
        while !self.fits(item.len()) {
            dropped += 1;
            if self.pop().is_none() {
                return dropped;
            }
        }
        self.bytes += item.len();
        self.items.push_back(item);
        dropped
    }

    pub(crate) fn pop(&mut self) -> Option<Vec<u8>> {
        let item = self.items.pop_front()?;
        self.bytes -= item.len();
        Some(item)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_full_queue_refuses_by_number_and_by_bytes() {
        let mut queue = Queue::new(2, 10);
        assert_eq!(queue.push(vec![1; 8]), Ok(()));
        assert_eq!(queue.push(vec![2; 3]), Err(vec![2; 3]));
        assert_eq!(queue.push(vec![]), Ok(()));
        assert_eq!(queue.push(vec![]), Err(vec![]), "empty ones count too");
        assert_eq!(queue.pop(), Some(vec![1; 8]));
        assert_eq!(queue.push(vec![2; 10]), Ok(()));
    }

    #[test]
    fn the_newest_pushes_out_the_oldest() {
        let mut queue = Queue::new(3, 10);
        for n in 0..3 {
            assert_eq!(queue.push_newest(vec![n; 3]), 0);
        }
        assert_eq!(queue.push_newest(vec![3; 6]), 2);
        assert_eq!(queue.pop(), Some(vec![2; 3]));
        assert_eq!(queue.pop(), Some(vec![3; 6]));
        assert_eq!(queue.push_newest(vec![4; 11]), 1, "it never fits");
        assert_eq!(queue.pop(), None);
    }
}
