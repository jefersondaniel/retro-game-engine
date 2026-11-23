//! Where decoded frames sit in a sound, the same rule for every codec:
//! **frame N of a sound is the N-th frame continuous decoding emits**, from
//! the start of the file. The resident decode, a streamed pass from the
//! start and the loop window all count emitted frames, so a packet the
//! decoder rejects, a damaged page or a timestamp that disagrees with the
//! packets moves nothing between them.
//!
//! A timestamp serves one purpose: placing the first packet a seek lands
//! on. That is exact only when, from the start of the file to the target,
//! every packet's timestamp less the first emitted frame's equals the frames
//! emitted before it. A stream's [`TimestampAgreement`], learnt while a pass
//! decodes from the start and kept by the stream's worker across its
//! passes, records how far that held; a reader seeks only within it, and
//! otherwise decodes the pass from the start.

use std::cell::Cell;

use super::ogg_vorbis::OggFacts;

/// What the passes of one stream learn about its immutable bytes, kept by
/// the stream's worker across its passes: established once, reused on
/// every loop wrap.
#[derive(Default)]
pub(in crate::audio) struct StreamFacts {
    pub(in crate::audio) timestamps: TimestampAgreement,
    pub(in crate::audio) ogg: OggFacts,
}

impl StreamFacts {
    /// Seeks made, for tests that check seeking still happens.
    #[cfg(test)]
    pub(in crate::audio) fn seeks(&self) -> usize {
        self.timestamps.seeks.get()
    }
}

/// How far from the start of a stream its packets' timestamps agree with
/// the frames emitted before them.
#[derive(Default)]
pub(in crate::audio) struct TimestampAgreement {
    /// The timestamp of the first frame continuous decoding emits.
    origin: Cell<Option<i64>>,
    /// Frames from the start whose packets' timestamps agree with the count
    /// of frames emitted before them.
    verified_frames: Cell<u64>,
    /// Whether every packet so far agreed; once one does not, the stretch
    /// stops growing.
    agreeing: Cell<bool>,
    #[cfg(test)]
    seeks: Cell<usize>,
}

impl TimestampAgreement {
    /// Records a packet of `frames` frames at `timestamp`, emitted at frame
    /// `position` by a pass decoding from the start.
    fn observe(&self, timestamp: i64, position: u64, frames: u64) {
        if self.origin.get().is_none() {
            self.origin.set(Some(timestamp));
            self.agreeing.set(true);
        }
        let origin = self.origin.get().unwrap_or(timestamp);
        if self.verified_frames.get() != position {
            // Already past what was verified, or a later pass: nothing new.
            if position > self.verified_frames.get() {
                self.agreeing.set(false);
            }
            return;
        }
        if self.agreeing.get() && timestamp - origin == position as i64 {
            self.verified_frames.set(position + frames);
        } else {
            self.agreeing.set(false);
        }
    }

    /// The timestamp of frame `frame`, when every packet from the start
    /// through it agreed; `None` when a seek there would not be exact.
    pub(in crate::audio) fn timestamp_of(&self, frame: u64) -> Option<i64> {
        if frame >= self.verified_frames.get() {
            return None;
        }
        self.origin
            .get()
            .map(|origin| origin.saturating_add(frame as i64))
    }

    pub(in crate::audio) fn record_seek(&self) {
        #[cfg(test)]
        self.seeks.set(self.seeks.get() + 1);
    }
}

/// One reader's count of the frames it has emitted.
pub(in crate::audio) struct FrameCounter {
    /// Frames emitted so far: the frame of the sound the next one is.
    emitted: u64,
    /// After a seek: the next packet with frames is placed by its timestamp.
    place_by_timestamp: bool,
    /// Whether this reader has decoded from the start, with no seek.
    from_start: bool,
}

impl FrameCounter {
    pub(in crate::audio) fn new() -> Self {
        Self {
            emitted: 0,
            place_by_timestamp: false,
            from_start: true,
        }
    }

    /// The reader seeked: its next packet with frames is placed by its
    /// timestamp, which the seek checked `agreement` makes exact.
    pub(in crate::audio) fn seeked(&mut self) {
        self.place_by_timestamp = true;
        self.from_start = false;
    }

    /// The frame of the sound a decoded packet of `frames` frames starts
    /// at, its first frame's timestamp being `timestamp`. A pass from the
    /// start teaches `agreement`; the resident decode passes none.
    pub(in crate::audio) fn place(
        &mut self,
        timestamp: i64,
        frames: u64,
        agreement: Option<&TimestampAgreement>,
    ) -> u64 {
        if frames > 0 {
            if self.place_by_timestamp {
                let origin = agreement
                    .and_then(|agreement| agreement.origin.get())
                    .unwrap_or(0);
                self.emitted = timestamp.saturating_sub(origin).max(0) as u64;
                self.place_by_timestamp = false;
            } else if let (true, Some(agreement)) = (self.from_start, agreement) {
                agreement.observe(timestamp, self.emitted, frames);
            }
        }
        let position = self.emitted;
        self.emitted += frames;
        position
    }
}
