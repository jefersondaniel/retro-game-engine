//! MP3 through `symphonia`'s MPEG audio demuxer and decoder, for the resident
//! decode ([`super::decode_mp3`]) and the streamed passes
//! (`stream/codecs.rs`).
//!
//! [`Mp3Reader`] gives decoded packets placed in the sound by their
//! timestamps, which `symphonia` counts from the first frame after the
//! encoder's delay (the LAME or Info header's delay and padding are trimmed
//! by the decoder). A resident MP3 reaches it as the frames the loader found,
//! back to back (`engine-core`'s `audio_decode/mp3_frames.rs`); a streamed
//! one as the file itself. What the engine makes of damage, each pinned by a
//! test:
//!
//! - Text after the last frame and a final frame cut short end the sound
//!   cleanly with every whole frame.
//! - A packet the decoder rejects (damaged main data, a missing bit
//!   reservoir) is skipped, and more than [`MAX_CONSECUTIVE_DECODE_ERRORS`]
//!   in a row fail the sound: that many (about a second) means the bytes are
//!   not MP3 audio any more.

use std::io::{Cursor, ErrorKind, Read, Seek, SeekFrom};
use std::sync::Arc;

use symphonia::core::codecs::audio::{AudioDecoder, AudioDecoderOptions};
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::{FormatOptions, FormatReader, SeekMode, SeekTo, TrackType};
use symphonia::core::io::{MediaSource, MediaSourceStream};
use symphonia::core::units::Timestamp;
use symphonia::default::codecs::MpaDecoder;
use symphonia::default::formats::MpaReader;

use super::planar::{PlacedFrames, PlanarFrames};

/// An ID3v2 tag's header: "ID3", version, flags, synchsafe size.
const ID3V2_HEADER_LENGTH: usize = 10;
/// The flag of an ID3v2 tag followed by a 10-byte footer.
const ID3V2_FOOTER_FLAG: u8 = 0x10;

/// Undecodable packets in a row a decode skips before failing.
pub(in crate::audio) const MAX_CONSECUTIVE_DECODE_ERRORS: usize = 38;

/// An opened MP3 stream.
pub(in crate::audio) struct Mp3Reader {
    format: MpaReader<'static>,
    decoder: MpaDecoder,
    track_id: u32,
    sample_rate: u32,
    channels: u16,
    /// How the sound is named in errors: "MP3" or "streamed MP3".
    label: &'static str,
    consecutive_errors: usize,
    skipped_packets: usize,
}

impl Mp3Reader {
    /// Opens a streamed file, which seeking passes share: from the end of its
    /// leading ID3v2 tags, without copying it.
    pub(in crate::audio) fn open_shared(
        bytes: Arc<[u8]>,
        label: &'static str,
    ) -> anyhow::Result<Self> {
        let start = leading_id3v2_length(&bytes);
        Self::open(Box::new(SharedTail::new(bytes, start)), label)
    }

    /// Opens a resident MP3's payload, decoded once from the start, without
    /// copying it: the frames the loader found, with no tags.
    pub(in crate::audio) fn open_owned(
        bytes: Vec<u8>,
        label: &'static str,
    ) -> anyhow::Result<Self> {
        Self::open(Box::new(Cursor::new(bytes)), label)
    }

    /// Opens MPEG audio frames with `symphonia`'s reader and decoder
    /// directly, not through its probe: the probe wants a second frame to
    /// confirm the first (a resident sound may be one frame long), and the
    /// tags it would read are skipped before.
    fn open(source: Box<dyn MediaSource>, label: &'static str) -> anyhow::Result<Self> {
        let stream = MediaSourceStream::new(source, Default::default());
        let format = MpaReader::try_new(stream, FormatOptions::default())
            .map_err(|error| anyhow::anyhow!("failed to open {label} audio: {error}"))?;
        let track = format
            .default_track(TrackType::Audio)
            .ok_or_else(|| anyhow::anyhow!("{label} has no default audio track"))?;
        let params = track
            .codec_params
            .as_ref()
            .and_then(|params| params.audio())
            .ok_or_else(|| anyhow::anyhow!("{label} track has no audio codec parameters"))?;
        let track_id = track.id;
        let sample_rate = params
            .sample_rate
            .ok_or_else(|| anyhow::anyhow!("{label} track has no sample rate"))?;
        let channels = params
            .channels
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("{label} track has no channel layout"))?
            .count() as u16;
        let decoder = MpaDecoder::try_new(params, &AudioDecoderOptions::default())
            .map_err(|error| anyhow::anyhow!("failed to create {label} decoder: {error}"))?;
        Ok(Self {
            format,
            decoder,
            track_id,
            sample_rate,
            channels,
            label,
            consecutive_errors: 0,
            skipped_packets: 0,
        })
    }

    pub(in crate::audio) fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    pub(in crate::audio) fn channels(&self) -> u16 {
        self.channels
    }

    /// Packets skipped because they did not decode.
    pub(in crate::audio) fn skipped_packets(&self) -> usize {
        self.skipped_packets
    }

    /// Positions the reader on the packet holding `start`, or a few before
    /// it; the caller drops the frames ahead of `start`.
    pub(in crate::audio) fn seek_before(&mut self, start: u64) -> anyhow::Result<()> {
        if start == 0 {
            return Ok(());
        }
        let label = self.label;
        let ts = Timestamp::try_from(start)
            .map_err(|_| anyhow::anyhow!("{label} loop start is out of range"))?;
        self.format
            .seek(
                SeekMode::Accurate,
                SeekTo::Timestamp {
                    ts,
                    track_id: self.track_id,
                },
            )
            .map_err(|error| {
                anyhow::anyhow!("failed to seek {label} to its loop start: {error}")
            })?;
        self.decoder.reset();
        Ok(())
    }

    /// The next decoded packet, or `None` at the end of what can be played.
    pub(in crate::audio) fn next_frames(&mut self) -> anyhow::Result<Option<PlacedFrames<'_>>> {
        let label = self.label;
        loop {
            let packet = match self.format.next_packet() {
                Ok(Some(packet)) => packet,
                Ok(None) => return Ok(None),
                // A final frame cut short.
                Err(SymphoniaError::IoError(error)) if error.kind() == ErrorKind::UnexpectedEof => {
                    return Ok(None)
                }
                Err(error) => anyhow::bail!("failed to read {label} packet: {error}"),
            };
            if packet.track_id != self.track_id {
                continue;
            }
            // Packet timestamps count frames from the start of the sound.
            let position = packet.pts.get().max(0) as u64;
            match self.decoder.decode(&packet) {
                Ok(_) => {
                    self.consecutive_errors = 0;
                    let frames = PlanarFrames::from_buffer(&self.decoder.last_decoded())?;
                    return Ok(Some(PlacedFrames { position, frames }));
                }
                Err(SymphoniaError::DecodeError(error)) => {
                    self.skipped_packets += 1;
                    self.consecutive_errors += 1;
                    if self.consecutive_errors > MAX_CONSECUTIVE_DECODE_ERRORS {
                        anyhow::bail!(
                            "failed to decode {} {label} packets in a row: {error}",
                            self.consecutive_errors
                        );
                    }
                }
                Err(SymphoniaError::ResetRequired) => {
                    anyhow::bail!("{label} decoder reset is not supported in software audio");
                }
                Err(error) => anyhow::bail!("failed to decode {label} packet: {error}"),
            }
        }
    }
}

/// How many bytes the ID3v2 tags at the start of `bytes` take. The engine
/// skips them rather than reading them: `symphonia`'s tag reader allocates
/// each frame's stated size before reading it (up to 4 GiB in an ID3v2.3
/// frame header), which a damaged tag could turn into an abort, and the
/// engine has no use for the tags. The loader finds them the same way for
/// resident sounds.
fn leading_id3v2_length(bytes: &[u8]) -> usize {
    let mut length = 0;
    while let Some(header) = bytes.get(length..length + ID3V2_HEADER_LENGTH) {
        let size = &header[6..10];
        if &header[..3] != b"ID3" || size.iter().any(|byte| byte & 0x80 != 0) {
            break;
        }
        let size = size
            .iter()
            .fold(0_usize, |size, byte| (size << 7) | usize::from(*byte));
        let footer = if header[5] & ID3V2_FOOTER_FLAG != 0 {
            ID3V2_HEADER_LENGTH
        } else {
            0
        };
        length = (length + ID3V2_HEADER_LENGTH + size + footer).min(bytes.len());
    }
    length
}

/// A shared file's bytes from `start` on, as a seekable source: streamed
/// passes read the file the sound holds, without copying it.
struct SharedTail {
    bytes: Arc<[u8]>,
    start: usize,
    /// Where the next read starts, from `start`.
    position: u64,
}

impl SharedTail {
    fn new(bytes: Arc<[u8]>, start: usize) -> Self {
        Self {
            bytes,
            start,
            position: 0,
        }
    }

    fn tail(&self) -> &[u8] {
        &self.bytes[self.start..]
    }
}

impl Read for SharedTail {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        let tail = self.tail();
        let at = (self.position as usize).min(tail.len());
        let count = buffer.len().min(tail.len() - at);
        buffer[..count].copy_from_slice(&tail[at..at + count]);
        self.position += count as u64;
        Ok(count)
    }
}

impl Seek for SharedTail {
    fn seek(&mut self, to: SeekFrom) -> std::io::Result<u64> {
        let length = self.tail().len() as i64;
        let position = match to {
            SeekFrom::Start(offset) => offset as i64,
            SeekFrom::End(offset) => length + offset,
            SeekFrom::Current(offset) => self.position as i64 + offset,
        };
        if position < 0 {
            return Err(std::io::Error::new(
                ErrorKind::InvalidInput,
                "seek before the start of the audio",
            ));
        }
        self.position = position as u64;
        Ok(self.position)
    }
}

impl MediaSource for SharedTail {
    fn is_seekable(&self) -> bool {
        true
    }

    fn byte_len(&self) -> Option<u64> {
        Some(self.tail().len() as u64)
    }
}
