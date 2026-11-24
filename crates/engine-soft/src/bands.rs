//! Which quads touch which band of the frame.
//!
//! The frame is drawn a band of rows at a time (see `lib.rs` for why). Sorting
//! the frame's quads into bands first means a band only looks at the quads that
//! reach it. Within a band the quads keep the order the core gave them, and
//! bands share no pixels, so drawing band by band gives the same frame as
//! drawing quad by quad (ADR 0009).

use crate::draw::Prepared;
use crate::fingerprint::Fold;

/// For each band, the quads that touch it, in draw order. The storage is
/// reused from frame to frame.
#[derive(Default)]
pub(crate) struct Bands {
    /// Band `b` owns `items[start[b]..start[b + 1]]`.
    start: Vec<u32>,
    next: Vec<u32>,
    /// Indices into the frame's prepared quads.
    items: Vec<u32>,
}

impl Bands {
    /// Sort `prepared` into `count` bands of `band_rows` rows. Every quad's
    /// rows must be inside the frame.
    pub(crate) fn sort(&mut self, prepared: &[Prepared], band_rows: u32, count: usize) {
        let touched = |quad: &Prepared| {
            let (first, end) = quad.rows();
            let last = (end - 1) as u32 / band_rows;
            (first as u32 / band_rows) as usize..=(last as usize).min(count - 1)
        };
        // A counting sort: sizes, then where each band starts, then the items.
        self.start.clear();
        self.start.resize(count + 1, 0);
        for quad in prepared {
            for band in touched(quad) {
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
        for (index, quad) in prepared.iter().enumerate() {
            for band in touched(quad) {
                self.items[self.next[band] as usize] = index as u32;
                self.next[band] += 1;
            }
        }
    }

    /// One signature a band into `out`: `seed`, which stands for what every
    /// band shares (the frame's size, the colour bands start from), folded
    /// with the fingerprints of the band's quads in draw order. Two frames
    /// that give a band the same signature draw the same pixels into it.
    pub(crate) fn signatures(&self, prepared: &[Prepared], seed: u64, out: &mut Vec<u64>) {
        out.clear();
        out.extend((0..self.start.len() - 1).map(|band| {
            let mut fold = Fold::new(seed);
            for &index in self.of(band) {
                fold.word(prepared[index as usize].fingerprint);
            }
            fold.value()
        }));
    }

    /// The quads touching band `band`, in draw order.
    pub(crate) fn of(&self, band: usize) -> &[u32] {
        &self.items[self.start[band] as usize..self.start[band + 1] as usize]
    }
}
