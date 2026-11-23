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
//! - Only a Xing, Info or VBRI header says where the sound ends; a file
//!   without one plays to its last whole frame (the reader is not told the
//!   length, see `audio_bytes.rs`).
//! - Text after the last frame and a final frame cut short end the sound
//!   cleanly with every whole frame.
//! - A packet the decoder rejects (damaged main data, a missing bit
//!   reservoir) is skipped, and more than [`MAX_CONSECUTIVE_DECODE_ERRORS`]
//!   in a row fail the sound: that many (about a second) means the bytes are
//!   not MP3 audio any more.

use std::io::ErrorKind;
use std::sync::Arc;

use symphonia::core::codecs::audio::{AudioDecoder, AudioDecoderOptions};
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::{FormatOptions, FormatReader, SeekMode, SeekTo, TrackType};
use symphonia::core::io::{MediaSource, MediaSourceStream};
use symphonia::core::units::Timestamp;
use symphonia::default::codecs::MpaDecoder;
use symphonia::default::formats::MpaReader;

use super::audio_bytes::AudioBytes;
use super::frame_positions::{FrameCounter, TimestampAgreement};
use super::planar::{PlacedFrames, PlanarFrames};

/// Frames of a granule's history: the frame before the one a loop starts in
/// carries the overlap of its transform into it, and the one before that the
/// overlap into its own output, which the synthesis filter's 512-sample
/// history reads (one granule is 576 samples).
const HISTORY_FRAMES: u64 = 2;
/// The most bytes `main_data_begin` can reach back: 9 bits in MPEG-1, 8 in
/// MPEG-2 and 2.5 (ISO/IEC 11172-3 2.4.1.7, 13818-3 2.4.1.7).
const MPEG1_MAX_RESERVOIR_BYTES: u64 = 511;
const MPEG2_MAX_RESERVOIR_BYTES: u64 = 255;
/// The lowest bitrates of each version, in kbit/s, which make the smallest
/// frames and so the longest reach in frames.
const MPEG1_LOWEST_BITRATE: u64 = 32;
const MPEG2_LOWEST_BITRATE: u64 = 8;
/// Frame header with its optional checksum.
const FRAME_HEADER_BYTES: u64 = 4 + 2;
/// Past this preroll a seek saves little; such a stream (low bitrates at a
/// high rate) decodes loops from the start.
const MAX_SEEK_PREROLL_FRAMES: u64 = 32;

/// Samples per channel of one Layer III frame at `sample_rate`.
fn samples_per_frame(sample_rate: u32) -> u64 {
    if sample_rate >= 32_000 {
        1_152
    } else {
        576
    }
}

/// How many frames before the one a loop starts in a seek lands, so that
/// the loop's first frame decodes as in continuous play: the
/// [`HISTORY_FRAMES`] whose output it overlaps, plus every frame whose main
/// data the first of those may borrow through the bit reservoir, counted
/// for the smallest frames the format allows (a VBR stream can use them
/// anywhere). 10 for 44.1 kHz stereo, 7 for 8 kHz mono. `None` past
/// [`MAX_SEEK_PREROLL_FRAMES`]: decode from the start.
fn seek_preroll_frames(sample_rate: u32, channels: u16) -> Option<u64> {
    let mpeg1 = sample_rate >= 32_000;
    let mono = channels == 1;
    let (reservoir, bitrate, bytes_per_kbit, side_info) = if mpeg1 {
        (
            MPEG1_MAX_RESERVOIR_BYTES,
            MPEG1_LOWEST_BITRATE,
            144_000,
            if mono { 17 } else { 32 },
        )
    } else {
        (
            MPEG2_MAX_RESERVOIR_BYTES,
            MPEG2_LOWEST_BITRATE,
            72_000,
            if mono { 9 } else { 17 },
        )
    };
    // Frame bytes: 144 (MPEG-1) or 72 × bitrate / rate, without padding.
    let frame = bytes_per_kbit * bitrate / u64::from(sample_rate);
    let main_data = frame.checked_sub(FRAME_HEADER_BYTES + side_info)?.max(1);
    let preroll = HISTORY_FRAMES + reservoir.div_ceil(main_data);
    (preroll <= MAX_SEEK_PREROLL_FRAMES).then_some(preroll)
}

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
    positions: FrameCounter,
}

impl Mp3Reader {
    /// Opens a streamed file, which seeking passes share: from the end of its
    /// leading ID3v2 tags, without copying it.
    pub(in crate::audio) fn open_shared(
        bytes: Arc<[u8]>,
        label: &'static str,
    ) -> anyhow::Result<Self> {
        let start = leading_id3v2_length(&bytes);
        Self::open(Box::new(AudioBytes::shared(bytes, start)), label)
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
            positions: FrameCounter::new(),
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

    /// Positions the reader early enough before `start` that the frames
    /// from `start` on decode as continuous decoding gives them; the caller
    /// drops the frames ahead of `start`. See [`seek_preroll_frames`].
    /// Seeks only where `timestamps` show every packet from the start to
    /// `start` placed as continuous decoding counts it (see
    /// [`super::frame_positions`]); otherwise the pass decodes from the start.
    pub(in crate::audio) fn seek_before(
        &mut self,
        start: u64,
        timestamps: &TimestampAgreement,
    ) -> anyhow::Result<()> {
        let Some(preroll) = seek_preroll_frames(self.sample_rate, self.channels) else {
            return Ok(());
        };
        let preroll = preroll * samples_per_frame(self.sample_rate);
        if start <= preroll {
            // Too near the start for a seek to save anything.
            return Ok(());
        }
        let Some(start_timestamp) = timestamps.timestamp_of(start) else {
            return Ok(());
        };
        let Ok(target) = u64::try_from(start_timestamp - preroll as i64) else {
            return Ok(());
        };
        let label = self.label;
        let ts = Timestamp::try_from(target)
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
        timestamps.record_seek();
        self.positions.seeked();
        Ok(())
    }

    /// The next decoded packet, or `None` at the end of what can be played.
    /// A streamed pass passes its stream's `timestamps`, which a pass from
    /// the start teaches; the resident decode passes none.
    pub(in crate::audio) fn next_frames(
        &mut self,
        timestamps: Option<&TimestampAgreement>,
    ) -> anyhow::Result<Option<PlacedFrames<'_>>> {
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
            let timestamp = packet
                .pts
                .get()
                .saturating_add(packet.trim_start.get() as i64);
            match self.decoder.decode(&packet) {
                Ok(_) => {
                    self.consecutive_errors = 0;
                    let frames = PlanarFrames::from_buffer(&self.decoder.last_decoded())?;
                    let position =
                        self.positions
                            .place(timestamp, frames.frames() as u64, timestamps);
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

#[cfg(test)]
mod tests {
    use super::seek_preroll_frames;

    #[test]
    fn a_seek_lands_far_enough_back_for_the_reservoir_and_the_history() {
        assert_eq!(seek_preroll_frames(44_100, 2), Some(10));
        assert_eq!(seek_preroll_frames(8_000, 1), Some(7));
        // 8 kbit/s stereo at 24 kHz: frames of 24 bytes; loops decode from
        // the start.
        assert_eq!(seek_preroll_frames(24_000, 2), None);
    }
}
