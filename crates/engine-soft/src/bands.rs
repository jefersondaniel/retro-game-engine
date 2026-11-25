//! Which quads, and which triangles of meshes, touch which band of the frame.
//!
//! The frame is drawn a band of rows at a time (see `lib.rs` for why). Sorting
//! the frame's quads into bands first means a band only looks at the quads that
//! reach it. Within a band the quads keep the order the core gave them, and
//! bands share no pixels, so drawing band by band gives the same frame as
//! drawing quad by quad (ADR 0009).

use crate::fingerprint::Fold;

/// One thing the frame draws, in draw order: what the bands sort and sign.
/// Small on purpose: the frame's whole list is read twice a frame.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Item {
    /// Which quad of the frame's prepared quads, or, with `PART` set, which
    /// part of its meshes (`meshes.rs`).
    pub what: u32,
    /// The frame rows it may touch, as a half-open range inside the frame.
    pub rows: (i32, i32),
    /// A hash of everything that decides its pixels (`fingerprint.rs`).
    pub fingerprint: u64,
}

/// Set in `Item::what` for a part of a mesh.
pub(crate) const PART: u32 = 1 << 31;

/// For each band, the quads that touch it, in draw order. The storage is
/// reused from frame to frame.
#[derive(Default)]
pub(crate) struct Bands {
    /// Band `b` owns `items[start[b]..start[b + 1]]`.
    start: Vec<u32>,
    next: Vec<u32>,
    /// Each an `Item::what`.
    items: Vec<u32>,
    /// A fold a band, while the signatures are worked out.
    folds: Vec<Fold>,
}

impl Bands {
    /// Sort `order` into `count` bands of `band_rows` rows. Every item's
    /// rows must be inside the frame.
    pub(crate) fn sort(&mut self, order: &[Item], band_rows: u32, count: usize) {
        let touched = |item: &Item| {
            let (first, end) = item.rows;
            let last = (end - 1) as u32 / band_rows;
            (first as u32 / band_rows) as usize..=(last as usize).min(count - 1)
        };
        // A counting sort: sizes, then where each band starts, then the items.
        self.start.clear();
        self.start.resize(count + 1, 0);
        for item in order {
            for band in touched(item) {
                self.start[band + 1] += 1;
            }
        }
        for band in 0..count {
            self.start[band + 1] += self.start[band];
        }
        self.next.clear();
        self.next.extend_from_slice(&self.start[..count]);
        self.items.clear();
        self.items.resize(self.start[count] as usize, 0);
        for item in order {
            for band in touched(item) {
                self.items[self.next[band] as usize] = item.what;
                self.next[band] += 1;
            }
        }
    }

    /// One signature a band into `out`: `seed`, which stands for what every
    /// band shares (the frame's size, the colour bands start from), folded
    /// with the fingerprints of the band's items in draw order. Two frames
    /// that give a band the same signature draw the same pixels into it.
    /// `order` and `band_rows` are what `sort` was given.
    pub(crate) fn signatures(
        &mut self,
        order: &[Item],
        band_rows: u32,
        seed: u64,
        out: &mut Vec<u64>,
    ) {
        let count = self.start.len() - 1;
        self.folds.clear();
        self.folds.resize(count, Fold::new(seed));
        // In draw order, so each band folds its items in that order.
        for item in order {
            let (first, end) = item.rows;
            let last = ((end - 1) as u32 / band_rows) as usize;
            for band in (first as u32 / band_rows) as usize..=last.min(count - 1) {
                self.folds[band].word(item.fingerprint);
            }
        }
        out.clear();
        out.extend(self.folds.iter().map(|fold| fold.value()));
    }

    /// What touches band `band`, in draw order: each an `Item::what`.
    pub(crate) fn of(&self, band: usize) -> &[u32] {
        &self.items[self.start[band] as usize..self.start[band + 1] as usize]
    }
}
