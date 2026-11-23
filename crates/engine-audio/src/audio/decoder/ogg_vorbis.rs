//! OGG Vorbis through `symphonia`'s Ogg demuxer and Vorbis decoder, for the
//! resident decode ([`super::decode_ogg`]) and the streamed passes
//! (`stream/codecs.rs`).
//!
//! [`OggVorbisReader`] gives decoded packets placed in the sound: each at its
//! own packet's timestamp plus the frames the decoder trimmed from its start,
//! never at a running sum, so a pass after a seek places its output exactly
//! as continuous decoding does. What the engine makes of the ways an Ogg
//! file goes wrong (each pinned by a test):
//!
//! - The end of the last page, text after it, a file cut short (no
//!   end-of-stream page, so the demuxer reports an unexpected end of file)
//!   and the start of a second chained stream all end the sound cleanly: a
//!   player plays what is there, and a looping sound loops.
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

use std::io::{Cursor, ErrorKind};
use std::sync::Arc;

use symphonia::core::codecs::audio::{AudioDecoder, AudioDecoderOptions};
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::{FormatOptions, FormatReader, SeekMode, SeekTo};
use symphonia::core::io::{MediaSource, MediaSourceStream};
use symphonia::core::units::Timestamp;
use symphonia::default::codecs::VorbisDecoder;
use symphonia::default::formats::OggReader;

use super::planar::PlanarFrames;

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
    consecutive_errors: usize,
}

/// A decoded packet and the frame of the sound its first frame is.
pub(in crate::audio) struct PlacedFrames<'a> {
    pub(in crate::audio) position: u64,
    pub(in crate::audio) frames: PlanarFrames<'a>,
}

impl OggVorbisReader {
    /// Opens a stream that may seek (streamed passes share the bytes).
    pub(in crate::audio) fn open(bytes: Arc<[u8]>) -> anyhow::Result<Self> {
        let source = Box::new(Cursor::new(Arc::clone(&bytes)));
        Self::open_source(source, Some(bytes))
    }

    /// Opens a stream decoded once from the start (a resident sound), without
    /// copying its bytes.
    pub(in crate::audio) fn open_owned(bytes: Vec<u8>) -> anyhow::Result<Self> {
        Self::open_source(Box::new(Cursor::new(bytes)), None)
    }

    fn open_source(
        source: Box<dyn MediaSource>,
        seek_bytes: Option<Arc<[u8]>>,
    ) -> anyhow::Result<Self> {
        let source = MediaSourceStream::new(source, Default::default());
        let format = OggReader::try_new(source, FormatOptions::default())
            .map_err(|error| anyhow::anyhow!("failed to read OGG headers: {error}"))?;
        let [track] = format.tracks() else {
            anyhow::bail!(
                "OGG holds {} logical streams; the engine plays files with one",
                format.tracks().len()
            );
        };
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
        // Gapless decoding (the default) trims each packet as the demuxer
        // says, and gives nothing for the first packet after a reset, whose
        // only use is to prime the overlap.
        let decoder = VorbisDecoder::try_new(params, &AudioDecoderOptions::default())
            .map_err(|error| anyhow::anyhow!("OGG stream is not Vorbis: {error}"))?;
        let track_id = track.id;
        let frames = track.num_frames;
        Ok(Self {
            seek_bytes,
            format,
            decoder,
            track_id,
            sample_rate,
            channels,
            frames,
            consecutive_errors: 0,
        })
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
        if start == 0 || self.frames.is_none() {
            return Ok(());
        }
        let serial = self.track_id;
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
                // The next link of a chained file: the sound is the first.
                Err(SymphoniaError::ResetRequired) => return Ok(None),
                Err(error) => anyhow::bail!("failed to read OGG page: {error}"),
            };
            if packet.track_id != self.track_id {
                continue;
            }
            let position = (packet
                .pts
                .get()
                .saturating_add(packet.trim_start.get() as i64))
            .max(0);
            match self.decoder.decode(&packet) {
                Ok(_) => {
                    self.consecutive_errors = 0;
                    let frames = PlanarFrames::from_buffer(&self.decoder.last_decoded())?;
                    return Ok(Some(PlacedFrames {
                        position: position as u64,
                        frames,
                    }));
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
