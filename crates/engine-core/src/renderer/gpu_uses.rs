//! Which textures the GPU may still be reading (ADR 0071).
//!
//! GPUs run behind the calls that feed them. Tile-based ones, most phones and
//! TV sticks among them, draw a frame well after its calls are made, so a
//! texture a submitted frame samples is still in use while the next frame is
//! prepared. Writing into such a texture makes the driver keep its old
//! contents for that frame: it copies the whole texture, or waits for the
//! frame to finish. Arm calls the copy resource ghosting. A one-row write into
//! a 2048-texel atlas page so costs as much as copying the page.
//!
//! Hosts report each submission, with the textures its draws may have
//! sampled, and, when their GPU API has fences, which submissions are known
//! to be finished. A texture is busy while a submission that sampled it isn't
//! known to be finished. Pages that take new texels (atlas, palette and glyph
//! pages) prefer one that isn't busy, so the GPU never has to copy them.
//!
//! Without fences nothing is ever known to be finished, so a texture stays
//! busy from its first draw on. Nothing guesses how deep the GPU queue is.
//!
//! Serials and finished serials belong to one GPU context. A report from a
//! new context forgets everything: its textures are new objects that no
//! submission of the old one can be sampling.
//!
//! Each placement into a page (an image offered to an atlas, a palette row
//! written, a glyph placed) is counted. A host whose completion reports cost
//! something reads the count to fence the frames that placed texels, and
//! fences the others less often (ADR 0088).
//!
//! Hosts report every frame, and a frame mostly samples the textures the
//! last one did, in the same order. So the last submission's list is kept as
//! it came, and a new one is compared with it place by place: only a texture
//! that left its place goes into the map of earlier submissions. A steady
//! frame costs a comparison of two short lists, with no hashing.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};

/// One submission a host made: a serial that grows with every submission
/// of `context`, and the ids of the textures its draws may sample (listing
/// more than were drawn is safe).
#[derive(Debug, Clone, Copy)]
pub struct GpuSubmission<'a> {
    pub context: u64,
    pub serial: u64,
    pub textures: &'a [u64],
}

/// Every submission of `context` up to `finished_through` is known finished.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GpuCompletion {
    pub context: u64,
    pub finished_through: u64,
}

#[derive(Debug, Default)]
pub(crate) struct GpuUses {
    context: Option<u64>,
    /// The textures of the last submission, as reported.
    latest: Vec<u64>,
    /// That submission's serial.
    latest_serial: u64,
    /// For textures earlier submissions sampled, the last of those
    /// submissions; a texture also in `latest` may be here with an older
    /// one, which `latest` overrides.
    earlier: HashMap<u64, u64>,
    finished_through: Option<u64>,
    /// Writes that had to go into a busy texture: placement holds only a
    /// shared borrow, so the count is atomic.
    busy_writes: AtomicU64,
    /// Placements that asked which textures are busy, for the same reason
    /// atomic.
    placements: AtomicU64,
}

impl GpuUses {
    pub(crate) fn record_submission(&mut self, submission: &GpuSubmission<'_>) {
        self.enter(submission.context);
        let textures = submission.textures;
        if self.latest.as_slice() != textures {
            // What leaves its place may have left the frame: it keeps the
            // serial that last sampled it. Whatever stayed is covered below.
            for (place, &texture) in self.latest.iter().enumerate() {
                if textures.get(place) != Some(&texture) {
                    self.earlier.insert(texture, self.latest_serial);
                }
            }
            self.latest.clear();
            self.latest.extend_from_slice(textures);
        }
        self.latest_serial = submission.serial;
    }

    pub(crate) fn record_completion(&mut self, completion: GpuCompletion) {
        if self.context != Some(completion.context) {
            return;
        }
        let finished = self
            .finished_through
            .map_or(completion.finished_through, |known| {
                known.max(completion.finished_through)
            });
        self.finished_through = Some(finished);
        if !self.earlier.is_empty() {
            self.earlier.retain(|_, serial| *serial > finished);
        }
    }

    /// Whether a submission that may still run samples `texture`.
    pub(crate) fn is_busy(&self, texture: u64) -> bool {
        let running = |serial: u64| self.finished_through.is_none_or(|done| serial > done);
        (self.latest.contains(&texture) && running(self.latest_serial))
            || self
                .earlier
                .get(&texture)
                .is_some_and(|&serial| running(serial))
    }

    /// Forget a texture that was freed: its id is never used again.
    pub(crate) fn forget(&mut self, texture: u64) {
        self.earlier.remove(&texture);
        self.latest.retain(|&latest| latest != texture);
    }

    /// Count a write that had to go into a busy texture.
    pub(crate) fn count_busy_write(&self) {
        self.busy_writes.fetch_add(1, Ordering::Relaxed);
    }

    /// Writes that went into a busy texture so far.
    pub(crate) fn busy_writes(&self) -> u64 {
        self.busy_writes.load(Ordering::Relaxed)
    }

    /// Count a placement into a page, whichever page takes it: what it
    /// chose depended on which textures are busy.
    pub(crate) fn count_placement(&self) {
        self.placements.fetch_add(1, Ordering::Relaxed);
    }

    /// Placements into pages so far.
    pub(crate) fn placements(&self) -> u64 {
        self.placements.load(Ordering::Relaxed)
    }

    fn enter(&mut self, context: u64) {
        if self.context != Some(context) {
            self.context = Some(context);
            self.latest.clear();
            self.latest_serial = 0;
            self.earlier.clear();
            self.finished_through = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn submit(uses: &mut GpuUses, context: u64, serial: u64, textures: &[u64]) {
        uses.record_submission(&GpuSubmission {
            context,
            serial,
            textures,
        });
    }

    fn finish(uses: &mut GpuUses, context: u64, finished_through: u64) {
        uses.record_completion(GpuCompletion {
            context,
            finished_through,
        });
    }

    #[test]
    fn a_texture_is_busy_from_its_draw_until_that_submission_is_finished() {
        let mut uses = GpuUses::default();
        assert!(!uses.is_busy(7));
        submit(&mut uses, 1, 10, &[7]);
        assert!(uses.is_busy(7));
        finish(&mut uses, 1, 9);
        assert!(uses.is_busy(7));
        finish(&mut uses, 1, 10);
        assert!(!uses.is_busy(7));
    }

    #[test]
    fn without_completions_a_drawn_texture_stays_busy() {
        let mut uses = GpuUses::default();
        submit(&mut uses, 1, 1, &[7]);
        for serial in 2..100 {
            submit(&mut uses, 1, serial, &[8]);
        }
        assert!(uses.is_busy(7));
    }

    #[test]
    fn a_later_draw_keeps_a_texture_busy_past_an_earlier_finish() {
        let mut uses = GpuUses::default();
        submit(&mut uses, 1, 1, &[7]);
        submit(&mut uses, 1, 2, &[7]);
        finish(&mut uses, 1, 1);
        assert!(uses.is_busy(7));
    }

    #[test]
    fn completions_never_go_back_and_other_contexts_are_ignored() {
        let mut uses = GpuUses::default();
        submit(&mut uses, 1, 5, &[7]);
        finish(&mut uses, 1, 6);
        submit(&mut uses, 1, 7, &[8]);
        finish(&mut uses, 1, 3);
        assert!(!uses.is_busy(7));
        assert!(uses.is_busy(8));
        finish(&mut uses, 2, 100);
        assert!(uses.is_busy(8));
    }

    #[test]
    fn a_texture_a_later_submission_left_out_stays_busy_until_its_own_finishes() {
        let mut uses = GpuUses::default();
        submit(&mut uses, 1, 1, &[7, 8, 9]);
        submit(&mut uses, 1, 2, &[7, 9]);
        submit(&mut uses, 1, 3, &[9, 7]);
        assert!(uses.is_busy(8));
        finish(&mut uses, 1, 1);
        assert!(!uses.is_busy(8));
        assert!(uses.is_busy(7) && uses.is_busy(9));
        finish(&mut uses, 1, 3);
        assert!(!uses.is_busy(7) && !uses.is_busy(9));
        submit(&mut uses, 1, 4, &[8]);
        assert!(uses.is_busy(8) && !uses.is_busy(7));
    }

    #[test]
    fn a_forgotten_texture_is_not_busy() {
        let mut uses = GpuUses::default();
        submit(&mut uses, 1, 1, &[7, 8]);
        submit(&mut uses, 1, 2, &[8]);
        uses.forget(7);
        uses.forget(8);
        assert!(!uses.is_busy(7) && !uses.is_busy(8));
    }

    /// The same answers as a map from each texture to the last submission
    /// that sampled it, over random submissions, completions and frees.
    #[test]
    fn answers_as_a_map_of_last_submissions_would() {
        let mut state = 0x9E37_79B9_7F4A_7C15u64;
        let mut random = move |bound: u64| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state % bound
        };
        let mut uses = GpuUses::default();
        let mut model: HashMap<u64, u64> = HashMap::new();
        let mut finished: Option<u64> = None;
        let mut textures: Vec<u64> = Vec::new();
        for serial in 1..2_000u64 {
            if random(4) == 0 {
                textures = (0..random(8)).map(|_| random(12)).collect();
            }
            submit(&mut uses, 1, serial, &textures);
            for &texture in &textures {
                model.insert(texture, serial);
            }
            if random(3) == 0 {
                let through = serial.saturating_sub(random(4));
                finish(&mut uses, 1, through);
                finished = Some(finished.map_or(through, |known| known.max(through)));
            }
            if random(20) == 0 {
                let texture = random(12);
                uses.forget(texture);
                model.remove(&texture);
            }
            for texture in 0..12 {
                let busy = model
                    .get(&texture)
                    .is_some_and(|&last| finished.is_none_or(|done| last > done));
                assert_eq!(uses.is_busy(texture), busy, "texture {texture} at {serial}");
            }
        }
    }

    #[test]
    fn a_new_context_forgets_the_old_ones_draws() {
        let mut uses = GpuUses::default();
        submit(&mut uses, 1, 5, &[7]);
        submit(&mut uses, 2, 1, &[8]);
        assert!(!uses.is_busy(7));
        assert!(uses.is_busy(8));
    }
}
