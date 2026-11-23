//! OGG Vorbis through `symphonia`'s Ogg demuxer and Vorbis decoder, for the
//! resident decode ([`super::decode_ogg`]) and the streamed passes
//! (`stream/codecs.rs`).
//!
//! **Frame N of a sound is the N-th frame continuous decoding emits**, from
//! the start of the file: the resident decode, a streamed pass from the
//! start and the loop window all count emitted frames ([`OggVorbisReader`]
//! places each decoded packet at the count so far). Timestamps serve one
//! purpose: placing the first packet a seek lands on. That is exact only
//! when, from the start of the file to the target, every packet's timestamp
//! minus the first emitted frame's equals the frames emitted before it; the
//! stream's [`OggFacts`] record how far that held, learnt while a pass
//! decodes from the start, and a seek is used only within that stretch.
//! Anything else (a chained file past its first link, a damaged page, a
//! granule position that disagrees with the packets, an unknown length)
//! decodes the pass from the start and counts: slower, and right.
//!
//! What the engine makes of the ways an Ogg file goes wrong (each pinned by
//! a test):
//!
//! - The end of the last page, text after it (however long), and a file cut
//!   short (no end-of-stream page, so the demuxer reports an unexpected end
//!   of file) all end the sound cleanly: a player plays what is there, and a
//!   looping sound loops. When the demuxer can't open the file for want of a
//!   last page near its end, the file is opened again without telling the
//!   demuxer its length, and never seeks.
//! - A chained file (links one after another, each its own stream) plays
//!   its links in turn, each straight after the frames before it, while they
//!   keep the first link's rate and channels; a link with another format
//!   ends the sound there, cleanly, since the sound can't change its rate.
//! - A damaged page is skipped by the demuxer (its checksum fails) and play
//!   goes on; a packet the decoder rejects is skipped, and more than
//!   [`MAX_CONSECUTIVE_DECODE_ERRORS`] in a row fail the sound.
//! - A file with more than one logical stream is refused when opened:
//!   `symphonia`'s seek loops forever on packets of another stream.
//!
//! Seeking ([`OggVorbisReader::seek_before`]) also works around limits of
//! `symphonia-format-ogg` 0.6.0. Its seek unwraps the end of the stream it
//! found when opening, so it panics on a file whose tail holds no page: the
//! engine seeks only when the demuxer found the length. When a seek lands
//! straight on the last page, that page's timestamps are early by the
//! encoder's end padding: the engine aims no later than the page before the
//! last. And a page found by a seek is placed as if it followed another,
//! which the first audio page does not: a loop start there is reached by
//! decoding from the start. The first link's page bounds come from one walk
//! over the pages, made once per stream.

use std::cell::{Cell, OnceCell};
use std::io::ErrorKind;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use symphonia::core::codecs::audio::{AudioDecoder, AudioDecoderOptions};
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::Track;
use symphonia::core::formats::{FormatOptions, FormatReader, SeekMode, SeekTo};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::units::Timestamp;
use symphonia::default::codecs::VorbisDecoder;
use symphonia::default::formats::OggReader;

use super::audio_bytes::AudioBytes;
use super::planar::{PlacedFrames, PlanarFrames};

/// Packets in a row the decoder may reject before the sound fails. As for
/// MP3: players skip a packet that does not decode; this many (about a
/// second of the shortest Vorbis blocks) means the stream is not audio.
pub(in crate::audio) const MAX_CONSECUTIVE_DECODE_ERRORS: usize = 38;

/// What the passes of one stream learn about its immutable bytes, kept by
/// the stream's worker across its passes: established once, reused on every
/// loop wrap.
#[derive(Default)]
pub(in crate::audio) struct OggFacts {
    /// Where the first audio page ends, as a granule position, from a walk
    /// over the header pages and that page only; `None` inside when they
    /// are damaged.
    first_audio_page_end: OnceCell<Option<u64>>,
    /// The first link's page bounds, from one walk over its pages; `None`
    /// inside when the walk found something odd (a damaged page, a granule
    /// position that goes back, a link that does not end). Left unset when
    /// the walk was cancelled.
    pages: OnceCell<Option<FirstLinkPages>>,
    /// The timestamp of the first frame continuous decoding emits.
    origin: Cell<Option<i64>>,
    /// Frames from the start whose packets' timestamps agree with the count
    /// of frames emitted before them.
    verified_frames: Cell<u64>,
    /// Whether every packet so far agreed; once one does not, the stretch
    /// stops growing.
    agreeing: Cell<bool>,
    /// Seeks made, for tests that check seeking still happens.
    #[cfg(test)]
    seeks: Cell<usize>,
}

impl OggFacts {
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

    fn first_audio_page_end(&self, bytes: &[u8]) -> Option<u64> {
        *self
            .first_audio_page_end
            .get_or_init(|| first_audio_page_end(bytes))
    }

    /// The first link's page bounds, walking the pages the first time; the
    /// outer `None` when `cancelled` stopped the walk.
    fn pages(&self, bytes: &[u8], cancelled: &AtomicBool) -> Option<Option<FirstLinkPages>> {
        if let Some(pages) = self.pages.get() {
            return Some(*pages);
        }
        let pages = FirstLinkPages::walk(bytes, cancelled)?;
        let _ = self.pages.set(pages);
        Some(pages)
    }

    #[cfg(test)]
    pub(in crate::audio) fn seeks(&self) -> usize {
        self.seeks.get()
    }
}

/// The granule position at which the first audio page ends: the first
/// page with one, past the header pages. Checks those pages only.
fn first_audio_page_end(bytes: &[u8]) -> Option<u64> {
    let serial = valid_page(bytes)?.serial;
    let mut at = 0;
    loop {
        let page = valid_page(bytes.get(at..)?)?;
        #[cfg(test)]
        page_walks::record_checked(bytes, page.length);
        if page.serial != serial {
            return None;
        }
        if page.granule > 0 {
            return Some(page.granule as u64);
        }
        at += page.length;
    }
}

/// Where the first link's last page starts, as a granule position.
#[derive(Clone, Copy)]
struct FirstLinkPages {
    last_page_start: u64,
}

impl FirstLinkPages {
    /// Walks the pages from the start, checking each one, to the first
    /// link's last-of-stream page. `None` when a page is damaged or of
    /// another stream, a granule position goes back, or the link does not
    /// end.
    /// The outer `None` when `cancelled` is set, checked before each page.
    fn walk(bytes: &[u8], cancelled: &AtomicBool) -> Option<Option<Self>> {
        /// The header flag of a stream's last page.
        const LAST_PAGE_FLAG: u8 = 0x04;
        #[cfg(test)]
        page_walks::record(bytes);
        let Some(serial) = valid_page(bytes).map(|page| page.serial) else {
            return Some(None);
        };
        let mut previous_granule = 0_u64;
        let mut at = 0;
        loop {
            if cancelled.load(Ordering::Acquire) {
                return None;
            }
            let Some(page) = bytes.get(at..).and_then(valid_page) else {
                return Some(None);
            };
            #[cfg(test)]
            page_walks::record_checked(bytes, page.length);
            if page.serial != serial {
                return Some(None);
            }
            // A granule position that goes back means pages that claim
            // frames earlier pages hold: a seek could land on either.
            if page.granule > 0 && (page.granule as u64) < previous_granule {
                return Some(None);
            }
            if page.flags & LAST_PAGE_FLAG != 0 {
                return Some(Some(Self {
                    last_page_start: previous_granule,
                }));
            }
            if page.granule > 0 {
                previous_granule = page.granule as u64;
            }
            at += page.length;
        }
    }
}

/// An opened Ogg Vorbis stream.
pub(in crate::audio) struct OggVorbisReader {
    /// The file, for the page walk and a reopen; `None` for a reader that
    /// never seeks.
    seek_bytes: Option<Arc<[u8]>>,
    format: OggReader<'static>,
    decoder: VorbisDecoder,
    track_id: u32,
    sample_rate: u32,
    channels: u16,
    /// Whether the demuxer knows the stream's length, which its seek needs.
    seekable: bool,
    /// Frames emitted so far: the frame of the sound the next one is.
    emitted: u64,
    /// After a seek: the next packet with frames is placed by its timestamp.
    place_by_timestamp: bool,
    /// Whether this reader has decoded from the start, with no seek.
    from_start: bool,
    consecutive_errors: usize,
}

impl OggVorbisReader {
    /// Opens a stream that may seek (streamed passes share the bytes).
    pub(in crate::audio) fn open(bytes: Arc<[u8]>) -> anyhow::Result<Self> {
        let source = AudioBytes::shared(Arc::clone(&bytes), 0);
        Self::open_source(source, Some(bytes))
    }

    fn open_source(source: AudioBytes, seek_bytes: Option<Arc<[u8]>>) -> anyhow::Result<Self> {
        let open = |source: AudioBytes| {
            OggReader::try_new(
                MediaSourceStream::new(Box::new(source), Default::default()),
                FormatOptions::default(),
            )
        };
        // With the length, the demuxer finds the last page and the stream's
        // length; without a last page near the end it can't open, and then
        // the file is read from the start without it.
        let (format, told_length) = match open(source.clone().reporting_length()) {
            Ok(format) => (format, true),
            Err(first_error) => (
                open(source)
                    .map_err(|_| anyhow::anyhow!("failed to read OGG headers: {first_error}"))?,
                false,
            ),
        };
        let [track] = format.tracks() else {
            anyhow::bail!(
                "OGG holds {} logical streams; the engine plays files with one",
                format.tracks().len()
            );
        };
        let (sample_rate, channels) = audio_format(track)?;
        let decoder = vorbis_decoder(track)?;
        let track_id = track.id;
        let seekable = told_length && track.num_frames.is_some();
        Ok(Self {
            seek_bytes,
            format,
            decoder,
            track_id,
            sample_rate,
            channels,
            seekable,
            emitted: 0,
            place_by_timestamp: false,
            from_start: true,
            consecutive_errors: 0,
        })
    }

    /// Goes on to the next link of a chained file, which the demuxer has
    /// opened; `false` when the sound ends before it (another format, or
    /// more than one stream). Its frames follow the frames emitted.
    fn start_next_link(&mut self) -> anyhow::Result<bool> {
        let [track] = self.format.tracks() else {
            eprintln!(
                "OGG: a chained link holds {} streams; the sound ends before it",
                self.format.tracks().len()
            );
            return Ok(false);
        };
        let (sample_rate, channels) = audio_format(track)?;
        if (sample_rate, channels) != (self.sample_rate, self.channels) {
            eprintln!(
                "OGG: a chained link is {sample_rate} Hz with {channels} channels, the sound {} Hz with {}; the sound ends before it",
                self.sample_rate, self.channels
            );
            return Ok(false);
        }
        self.decoder = vorbis_decoder(track)?;
        self.track_id = track.id;
        self.consecutive_errors = 0;
        Ok(true)
    }

    pub(in crate::audio) fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    pub(in crate::audio) fn channels(&self) -> u16 {
        self.channels
    }

    /// Positions the reader so that the packets it gives next reach `start`
    /// from before it (the caller drops the frames ahead of `start`), when
    /// `facts` make a seek exact; otherwise leaves it at the start. See the
    /// module comment.
    pub(in crate::audio) fn seek_before(
        &mut self,
        start: u64,
        facts: &OggFacts,
        cancelled: &AtomicBool,
    ) -> anyhow::Result<()> {
        let Some(bytes) = self.seek_bytes.clone() else {
            anyhow::bail!("this OGG reader decodes from the start only");
        };
        if start == 0 || !self.seekable || start >= facts.verified_frames.get() {
            return Ok(());
        }
        let Some(origin) = facts.origin.get() else {
            return Ok(());
        };
        // The target as a timestamp. The demuxer aims earlier by the longest
        // block, so the first packets it gives only prime the decoder.
        let Ok(target) = u64::try_from(origin.saturating_add(start as i64)) else {
            return Ok(());
        };
        // Decided before the long walk: a loop in the first audio page.
        let Some(first_audio_page_end) = facts.first_audio_page_end(&bytes) else {
            return Ok(());
        };
        if target < first_audio_page_end {
            return Ok(());
        }
        // A cancelled walk leaves the pass to see the cancellation.
        let Some(Some(pages)) = facts.pages(&bytes, cancelled) else {
            return Ok(());
        };
        let target = target.min(pages.last_page_start.saturating_sub(1));
        if target < first_audio_page_end {
            return Ok(());
        }
        let ts = Timestamp::try_from(target)
            .map_err(|_| anyhow::anyhow!("OGG seek target is out of range"))?;
        // `symphonia`'s Ogg seek ignores the mode.
        if let Err(error) = self.format.seek(
            SeekMode::Accurate,
            SeekTo::Timestamp {
                ts,
                track_id: self.track_id,
            },
        ) {
            // Decode from the start rather than fail a loop.
            eprintln!("streamed OGG: seek failed ({error}); decoding from the start");
            *self = Self::open(bytes)?;
            return Ok(());
        }
        #[cfg(test)]
        facts.seeks.set(facts.seeks.get() + 1);
        self.decoder.reset();
        self.place_by_timestamp = true;
        self.from_start = false;
        Ok(())
    }

    /// The next decoded packet, or `None` at the end of what can be played.
    /// A streamed pass passes its stream's `facts`, which a pass from the
    /// start teaches; the resident decode passes none.
    pub(in crate::audio) fn next_frames(
        &mut self,
        facts: Option<&OggFacts>,
    ) -> anyhow::Result<Option<PlacedFrames<'_>>> {
        loop {
            let packet = match self.format.next_packet() {
                Ok(Some(packet)) => packet,
                Ok(None) => return Ok(None),
                // A file cut short: no end-of-stream page.
                Err(SymphoniaError::IoError(error)) if error.kind() == ErrorKind::UnexpectedEof => {
                    return Ok(None)
                }
                // The next link of a chained file.
                Err(SymphoniaError::ResetRequired) => {
                    if self.start_next_link()? {
                        continue;
                    }
                    return Ok(None);
                }
                Err(error) => anyhow::bail!("failed to read OGG page: {error}"),
            };
            if packet.track_id != self.track_id {
                continue;
            }
            let timestamp = packet
                .pts
                .get()
                .saturating_add(packet.trim_start.get() as i64);
            match self.decoder.decode(&packet) {
                Ok(_) => {
                    self.consecutive_errors = 0;
                    let frames = PlanarFrames::from_buffer(&self.decoder.last_decoded())?;
                    let count = frames.frames() as u64;
                    if count > 0 {
                        if self.place_by_timestamp {
                            // The seek checked the origin is known and the
                            // stretch to the target agrees.
                            let origin = facts.and_then(|facts| facts.origin.get()).unwrap_or(0);
                            self.emitted = timestamp.saturating_sub(origin).max(0) as u64;
                            self.place_by_timestamp = false;
                        } else if let (true, Some(facts)) = (self.from_start, facts) {
                            facts.observe(timestamp, self.emitted, count);
                        }
                    }
                    let position = self.emitted;
                    self.emitted += count;
                    return Ok(Some(PlacedFrames { position, frames }));
                }
                Err(SymphoniaError::DecodeError(error)) => {
                    self.consecutive_errors += 1;
                    if self.consecutive_errors > MAX_CONSECUTIVE_DECODE_ERRORS {
                        anyhow::bail!(
                            "failed to decode {} OGG packets in a row: {error}",
                            self.consecutive_errors
                        );
                    }
                }
                Err(error) => anyhow::bail!("failed to decode OGG packet: {error}"),
            }
        }
    }
}

/// A Vorbis stream's rate and channels.
fn audio_format(track: &Track) -> anyhow::Result<(u32, u16)> {
    let params = track
        .codec_params
        .as_ref()
        .and_then(|params| params.audio())
        .ok_or_else(|| anyhow::anyhow!("OGG stream is not audio"))?;
    let sample_rate = params
        .sample_rate
        .ok_or_else(|| anyhow::anyhow!("OGG stream has no sample rate"))?;
    let channels = params
        .channels
        .as_ref()
        .ok_or_else(|| anyhow::anyhow!("OGG stream has no channel layout"))?
        .count() as u16;
    Ok((sample_rate, channels))
}

/// A decoder for the stream. Gapless decoding (the default) trims each
/// packet as the demuxer says, and gives nothing for the first packet after
/// a reset, whose only use is to prime the overlap.
fn vorbis_decoder(track: &Track) -> anyhow::Result<VorbisDecoder> {
    let params = track
        .codec_params
        .as_ref()
        .and_then(|params| params.audio())
        .ok_or_else(|| anyhow::anyhow!("OGG stream is not audio"))?;
    VorbisDecoder::try_new(params, &AudioDecoderOptions::default())
        .map_err(|error| anyhow::anyhow!("OGG stream is not Vorbis: {error}"))
}

/// Size of an Ogg page header before its segment table.
const PAGE_HEADER_LEN: usize = 27;

struct PageHeader {
    serial: u32,
    flags: u8,
    granule: i64,
    /// The whole page, header included.
    length: usize,
}

/// The header of the Ogg page at the start of `bytes`, when the whole page is
/// there and its checksum holds (so `OggS` inside packet data is not taken
/// for a page).
fn valid_page(bytes: &[u8]) -> Option<PageHeader> {
    let header = bytes.get(..PAGE_HEADER_LEN)?;
    if header[4] != 0 {
        return None;
    }
    let segments = usize::from(header[26]);
    let table = bytes.get(PAGE_HEADER_LEN..PAGE_HEADER_LEN + segments)?;
    let length =
        PAGE_HEADER_LEN + segments + table.iter().map(|size| usize::from(*size)).sum::<usize>();
    let page = bytes.get(..length)?;
    let stored = u32::from_le_bytes(header[22..26].try_into().ok()?);
    if page_checksum(page) != stored {
        return None;
    }
    Some(PageHeader {
        serial: u32::from_le_bytes(header[14..18].try_into().ok()?),
        flags: header[5],
        granule: i64::from_le_bytes(header[6..14].try_into().ok()?),
        length,
    })
}

/// The Ogg page checksum: CRC-32 with polynomial 0x04c11db7, unreflected,
/// over the page with its checksum field read as zero (RFC 3533).
pub(in crate::audio) fn page_checksum(page: &[u8]) -> u32 {
    const POLYNOMIAL: u32 = 0x04c1_1db7;
    const CHECKSUM_FIELD: std::ops::Range<usize> = 22..26;
    let mut crc = 0_u32;
    for (index, byte) in page.iter().enumerate() {
        let byte = if CHECKSUM_FIELD.contains(&index) {
            0
        } else {
            *byte
        };
        crc ^= u32::from(byte) << 24;
        for _ in 0..8 {
            crc = if crc & 0x8000_0000 != 0 {
                (crc << 1) ^ POLYNOMIAL
            } else {
                crc << 1
            };
        }
    }
    crc
}

/// How many times the pages of a sound's bytes were walked, and how many of
/// its bytes the walks checked, for tests that bound the work of a loop
/// wrap.
#[cfg(test)]
pub(in crate::audio) mod page_walks {
    use std::collections::HashMap;
    use std::sync::Mutex;

    #[derive(Clone, Copy, Default)]
    struct Walks {
        walks: usize,
        bytes: usize,
    }

    static WALKS: Mutex<Option<HashMap<usize, Walks>>> = Mutex::new(None);

    fn update(bytes: &[u8], change: impl FnOnce(&mut Walks)) {
        let mut walks = WALKS.lock().unwrap();
        change(
            walks
                .get_or_insert_with(HashMap::new)
                .entry(bytes.as_ptr() as usize)
                .or_default(),
        );
    }

    fn get(bytes: &[u8]) -> Walks {
        WALKS
            .lock()
            .unwrap()
            .as_ref()
            .and_then(|walks| walks.get(&(bytes.as_ptr() as usize)).copied())
            .unwrap_or_default()
    }

    pub(in crate::audio) fn record(bytes: &[u8]) {
        update(bytes, |walks| walks.walks += 1);
    }

    pub(in crate::audio) fn record_checked(bytes: &[u8], length: usize) {
        update(bytes, |walks| walks.bytes += length);
    }

    /// Forgets the walks counted at `bytes`' address, which bytes freed
    /// earlier (another test's) may have had; call it while `bytes` lives.
    pub(in crate::audio) fn reset(bytes: &[u8]) {
        if let Some(walks) = WALKS.lock().unwrap().as_mut() {
            walks.remove(&(bytes.as_ptr() as usize));
        }
    }

    /// Walks over the bytes starting at `bytes` since its [`reset`].
    pub(in crate::audio) fn of(bytes: &[u8]) -> usize {
        get(bytes).walks
    }

    /// Bytes those walks checked.
    pub(in crate::audio) fn bytes_checked(bytes: &[u8]) -> usize {
        get(bytes).bytes
    }
}
