//! OGG Vorbis through `symphonia`'s Ogg demuxer and Vorbis decoder, for the
//! resident decode ([`super::decode_ogg`]) and the streamed passes
//! (`stream/codecs.rs`).
//!
//! [`OggVorbisReader`] gives decoded packets placed in the sound: each at its
//! own packet's timestamp plus the frames the decoder trimmed from its start,
//! never at a running sum, so a pass after a seek places its output exactly
//! as continuous decoding does. Timestamps count from the stream's first
//! audible frame, not from granule position 0: a stream cut from a longer
//! one starts at a later timestamp, and its frame 0 is its first sound. What
//! the engine makes of the ways an Ogg file goes wrong (each pinned by a
//! test):
//!
//! - The end of the last page, text after it (however long), and a file cut
//!   short (no end-of-stream page, so the demuxer reports an unexpected end
//!   of file) all end the sound cleanly: a player plays what is there, and a
//!   looping sound loops. When the demuxer can't open the file for want of a
//!   last page near its end, the file is opened again without telling the
//!   demuxer its length, and decoded from the start.
//! - A chained file (links one after another, each its own stream) plays
//!   its links in turn, each placed after the frames before it, while they
//!   keep the first link's rate and channels; a link with another format
//!   ends the sound there, cleanly, since the sound can't change its rate. A
//!   loop in a chained file is reached by decoding from the start.
//! - A damaged page is skipped by the demuxer (its checksum fails) and play
//!   goes on; a packet the decoder rejects is skipped, and more than
//!   [`MAX_CONSECUTIVE_DECODE_ERRORS`] in a row fail the sound.
//! - A file with more than one logical stream is refused when opened:
//!   `symphonia`'s seek loops forever on packets of another stream.
//!
//! Seeking ([`OggVorbisReader::seek_before`]) works around two limits of
//! `symphonia-format-ogg` 0.6.0. Its seek unwraps the end of the stream it
//! found when opening, so it panics on a file whose tail holds no page: the
//! engine seeks only when the stream's length is known. And when a seek lands
//! straight on the last page, that page's timestamps are early by the
//! encoder's end padding and its end is not trimmed: the engine aims a seek
//! no later than the page before the last. A page found by a seek is placed
//! as if it followed another, which the first audio page does not (the
//! demuxer works out the encoder's delay only when it reads it from the
//! start): a loop start there, or in a file whose only audio page is also its
//! last, is reached by decoding from the start.

use std::io::ErrorKind;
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

/// An opened Ogg Vorbis stream.
pub(in crate::audio) struct OggVorbisReader {
    /// The file, for finding its last pages before a seek; `None` for a
    /// reader that never seeks.
    seek_bytes: Option<Arc<[u8]>>,
    format: OggReader<'static>,
    decoder: VorbisDecoder,
    track_id: u32,
    sample_rate: u32,
    channels: u16,
    /// Frames in the stream, when the demuxer found its last page.
    frames: Option<u64>,
    /// The timestamp of the current link's first audible frame.
    origin: i64,
    /// The frame of the sound the current link starts at.
    link_start: u64,
    /// The frame of the sound after the last one decoded.
    decoded_end: u64,
    consecutive_errors: usize,
}

impl OggVorbisReader {
    /// Opens a stream that may seek (streamed passes share the bytes).
    pub(in crate::audio) fn open(bytes: Arc<[u8]>) -> anyhow::Result<Self> {
        let source = AudioBytes::shared(Arc::clone(&bytes), 0);
        Self::open_source(source, Some(bytes))
    }

    /// Opens a stream decoded once from the start (a resident sound), without
    /// copying its bytes.
    pub(in crate::audio) fn open_owned(bytes: Vec<u8>) -> anyhow::Result<Self> {
        Self::open_source(AudioBytes::owned(bytes), None)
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
        let format = match open(source.clone().reporting_length()) {
            Ok(format) => format,
            Err(first_error) => open(source)
                .map_err(|_| anyhow::anyhow!("failed to read OGG headers: {first_error}"))?,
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
        let frames = track.num_frames;
        let origin = first_audible_timestamp(track);
        Ok(Self {
            seek_bytes,
            format,
            decoder,
            track_id,
            sample_rate,
            channels,
            frames,
            origin,
            link_start: 0,
            decoded_end: 0,
            consecutive_errors: 0,
        })
    }

    /// Goes on to the next link of a chained file, which the demuxer has
    /// opened; `false` when the sound ends before it (another format, or
    /// more than one stream).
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
        self.origin = first_audible_timestamp(track);
        self.link_start = self.decoded_end;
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
    /// from before it (the caller drops the frames ahead of `start`). See
    /// the module comment for why the seek aims where it does.
    pub(in crate::audio) fn seek_before(&mut self, start: u64) -> anyhow::Result<()> {
        let Some(bytes) = self.seek_bytes.clone() else {
            anyhow::bail!("this OGG reader decodes from the start only");
        };
        // A chained file's later links have their own timestamps; it is
        // decoded from the start.
        if start == 0 || self.frames.is_none() || is_chained(&bytes) {
            return Ok(());
        }
        let serial = self.track_id;
        // Timestamps of the stream, not frames of the sound.
        let start = start.saturating_add(self.origin.max(0) as u64);
        let (Some(first_page_end), Some(last_page_start)) = (
            first_audio_page_end(&bytes, serial),
            last_page_start(&bytes, serial),
        ) else {
            return Ok(());
        };
        // A timestamp inside the page before the last; the demuxer aims
        // earlier still by the longest block, so the first packets it gives
        // only prime the decoder.
        let target = start.min(last_page_start.saturating_sub(1));
        // Only reading from the start places the first audio page right (the
        // demuxer works out the encoder's delay there), so a loop start in it
        // is reached by decoding from the start.
        if target < first_page_end {
            return Ok(());
        }
        let ts = Timestamp::try_from(target)
            .map_err(|_| anyhow::anyhow!("OGG seek target is out of range"))?;
        // `symphonia`'s Ogg seek ignores the mode; packets are placed by
        // their own timestamps whatever it lands on.
        if let Err(error) = self.format.seek(
            SeekMode::Accurate,
            SeekTo::Timestamp {
                ts,
                track_id: serial,
            },
        ) {
            // Decode from the start rather than fail a loop.
            eprintln!("streamed OGG: seek failed ({error}); decoding from the start");
            *self = Self::open(bytes)?;
            return Ok(());
        }
        self.decoder.reset();
        Ok(())
    }

    /// The next decoded packet, or `None` at the end of what can be played.
    pub(in crate::audio) fn next_frames(&mut self) -> anyhow::Result<Option<PlacedFrames<'_>>> {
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
            let position = self.link_start + timestamp.saturating_sub(self.origin).max(0) as u64;
            match self.decoder.decode(&packet) {
                Ok(_) => {
                    self.consecutive_errors = 0;
                    let frames = PlanarFrames::from_buffer(&self.decoder.last_decoded())?;
                    self.decoded_end = self.decoded_end.max(position + frames.frames() as u64);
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

/// The timestamp of the stream's first audible frame: where the demuxer
/// says its first audio page starts, past the frames the encoder's delay
/// discards. 0 for a stream encoded from its start.
fn first_audible_timestamp(track: &Track) -> i64 {
    track
        .start_ts
        .get()
        .saturating_add(i64::from(track.delay.unwrap_or(0)))
        .max(0)
}

/// Whether a page after the first ones starts a stream: a chained file.
/// Walks the page headers by their lengths, without checking checksums.
fn is_chained(bytes: &[u8]) -> bool {
    /// The header flag of a stream's first page.
    const FIRST_PAGE_FLAG: u8 = 0x02;
    #[cfg(test)]
    page_walks::record(bytes);
    let mut at = 0;
    let mut audio_seen = false;
    while let Some(header) = bytes.get(at..at + PAGE_HEADER_LEN) {
        if &header[..4] != b"OggS" {
            return false;
        }
        let first_page = header[5] & FIRST_PAGE_FLAG != 0;
        if first_page && audio_seen {
            return true;
        }
        audio_seen |= !first_page;
        let segments = usize::from(header[26]);
        let Some(table) = bytes.get(at + PAGE_HEADER_LEN..at + PAGE_HEADER_LEN + segments) else {
            return false;
        };
        at +=
            PAGE_HEADER_LEN + segments + table.iter().map(|size| usize::from(*size)).sum::<usize>();
    }
    false
}

/// Size of an Ogg page header before its segment table.
const PAGE_HEADER_LEN: usize = 27;
/// The largest Ogg page: header, 255 segment sizes and 255 segments of 255.
const PAGE_MAX_LEN: usize = PAGE_HEADER_LEN + 255 + 255 * 255;

/// The timestamp the stream's first audio page ends at: the granule position
/// of the first page after the headers on which a packet ends. `None` when
/// the pages from the start of the file don't lead to one.
fn first_audio_page_end(bytes: &[u8], serial: u32) -> Option<u64> {
    let mut at = 0;
    while at < bytes.len() {
        let page = valid_page(&bytes[at..])?;
        if page.serial == serial && page.granule > 0 {
            return Some(page.granule as u64);
        }
        at += page.length;
    }
    None
}

/// The timestamp the stream's last page starts at: the granule position of
/// the page before it on which a packet ends, or 0 when the header pages
/// come right before the last page. `None` when the pages can't be found
/// within the two largest pages from the end.
fn last_page_start(bytes: &[u8], serial: u32) -> Option<u64> {
    let search_from = bytes.len().saturating_sub(2 * PAGE_MAX_LEN);
    let mut end = bytes.len();
    let mut found_last = false;
    while end > search_from {
        let at = bytes[search_from..end]
            .windows(4)
            .rposition(|window| window == b"OggS")?
            + search_from;
        end = at;
        let Some(page) = valid_page(&bytes[at..]) else {
            continue;
        };
        if page.serial != serial || page.granule < 0 {
            continue;
        }
        if found_last {
            return Some(page.granule as u64);
        }
        found_last = true;
    }
    None
}

struct PageHeader {
    serial: u32,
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

/// How many times the pages of a sound's bytes were walked, for tests that
/// bound the work of a loop wrap.
#[cfg(test)]
pub(in crate::audio) mod page_walks {
    use std::collections::HashMap;
    use std::sync::Mutex;

    static WALKS: Mutex<Option<HashMap<usize, usize>>> = Mutex::new(None);

    pub(in crate::audio) fn record(bytes: &[u8]) {
        let mut walks = WALKS.lock().unwrap();
        *walks
            .get_or_insert_with(HashMap::new)
            .entry(bytes.as_ptr() as usize)
            .or_default() += 1;
    }

    /// Walks over the bytes starting at `bytes`.
    pub(in crate::audio) fn of(bytes: &[u8]) -> usize {
        WALKS
            .lock()
            .unwrap()
            .as_ref()
            .and_then(|walks| walks.get(&(bytes.as_ptr() as usize)).copied())
            .unwrap_or(0)
    }
}
