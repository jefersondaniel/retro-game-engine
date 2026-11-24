//! Finds the frames of an MP3 file at load, for the resident or streamed
//! choice and for the resident payload.
//!
//! A frame's header gives its length but not the sound's: only counting the
//! frames does (every Layer III frame of a stream decodes to the same number
//! of samples), which is how the loader tells whether an MP3 fits the
//! resident budget without decoding it. The frames are found the way
//! minimp3, mpg123 and FFmpeg find them, and a resident MP3's payload is
//! those frames alone, back to back ([`Mp3Frames::decoder_input`]), so that
//! the backend's decoder sees a clean stream and every host plays the same
//! damaged file the same way. Entry points: [`first_frame`] for the early
//! estimate and [`scan`] for the frames.
//!
//! Rules:
//!
//! - A header starts the stream, or ends a loss of sync, only when the
//!   headers after it, at the computed frame lengths, are valid and have the
//!   same version, sample rate and channel count, or when its frames run
//!   exactly to the end of the audio. While in sync, each valid header with
//!   the stream's format is the next frame.
//! - Bytes that are not frames are skipped: before the first frame, between
//!   frames, and after the last one (text appended by a download, a final
//!   frame cut short). ID3v2 tags inside the stream are skipped too. Players
//!   play through all of these, so they are reported as [`Mp3Damage`], not
//!   errors. Zero padding after the last frame is not damage.
//! - A Xing, Info or VBRI header frame at the start holds no audio and is not
//!   counted; it stays at the start of the payload, its side info zeroed as
//!   encoders write it, where it tells the decoder the encoder's delay and
//!   padding.
//! - A frame whose bit reservoir starts before the data the decoder holds, at
//!   the start of the audio or after lost sync, is muted: `decoder_input`
//!   rewrites its side info to empty granules, so it decodes to silence and
//!   still fills the reservoir for the frames after it.
//! - No frame at all, a format change between frames, Layer I or II, and
//!   free-format bitrates are load errors.
//!
//! Only the native loader uses this. Streams are decoded from the file as it
//! is, by `symphonia` in `engine-audio`, which tolerates the same damage, and
//! the web decodes in the browser.

use std::fmt;
use std::ops::Range;

/// Frames in a row that must match to start the stream at the very start of
/// the audio.
const START_MATCHING_FRAMES: usize = 2;

/// Frames in a row that must match to regain sync after skipped bytes. More
/// than at the start, because junk is where false sync words are.
const RESYNC_MATCHING_FRAMES: usize = 3;

/// Layer III bitrates in kbit/s by header index, MPEG-1 and MPEG-2/2.5.
const MPEG1_BITRATES: [u32; 15] = [
    0, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320,
];
const MPEG2_BITRATES: [u32; 15] = [0, 8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160];

/// MPEG-1 sample rates by header index; MPEG-2 halves them, MPEG-2.5
/// quarters them.
const MPEG1_SAMPLE_RATES: [u32; 3] = [44_100, 48_000, 32_000];

/// A valid Layer III frame header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct FrameHeader {
    mpeg1: bool,
    pub(super) sample_rate: u32,
    pub(super) channels: u16,
    pub(super) bitrate_bps: u32,
    has_crc: bool,
    /// Whole frame, header included.
    length: usize,
}

impl FrameHeader {
    /// Parses the header at the start of `bytes`, or `None` when it is not a
    /// Layer III header this decoder can play.
    fn parse(bytes: &[u8]) -> Option<Self> {
        let &[sync, flags, rates, mode, ..] = bytes else {
            return None;
        };
        if sync != 0xff || flags & 0xe0 != 0xe0 {
            return None;
        }
        // Version 0b01 is reserved; layer 0b01 is Layer III.
        let version = (flags >> 3) & 0b11;
        if version == 0b01 || (flags >> 1) & 0b11 != 0b01 {
            return None;
        }
        let mpeg1 = version == 0b11;
        // Bitrate index 0 is free format and 15 is invalid.
        let bitrate_index = usize::from(rates >> 4);
        if bitrate_index == 0 || bitrate_index == 15 {
            return None;
        }
        let bitrate_kbps = if mpeg1 {
            MPEG1_BITRATES[bitrate_index]
        } else {
            MPEG2_BITRATES[bitrate_index]
        };
        let base_rate = *MPEG1_SAMPLE_RATES.get(usize::from((rates >> 2) & 0b11))?;
        let sample_rate = match version {
            0b11 => base_rate,
            0b10 => base_rate / 2,
            _ => base_rate / 4,
        };
        // Emphasis 0b10 is reserved.
        if mode & 0b11 == 0b10 {
            return None;
        }
        let coefficient = if mpeg1 { 144 } else { 72 };
        let padding = usize::from((rates >> 1) & 1);
        let header = Self {
            mpeg1,
            sample_rate,
            channels: if mode >> 6 == 0b11 { 1 } else { 2 },
            bitrate_bps: bitrate_kbps * 1_000,
            has_crc: flags & 1 == 0,
            length: (coefficient * bitrate_kbps * 1_000 / sample_rate) as usize + padding,
        };
        (header.length >= header.main_data_offset()).then_some(header)
    }

    /// Whether `next` can follow this frame in the same stream.
    fn continues(&self, next: &Self) -> bool {
        self.mpeg1 == next.mpeg1
            && self.sample_rate == next.sample_rate
            && self.channels == next.channels
    }

    /// Samples per channel every Layer III frame of this format decodes to.
    pub(super) fn samples_per_frame(&self) -> usize {
        if self.mpeg1 {
            1_152
        } else {
            576
        }
    }

    fn side_info_offset(&self) -> usize {
        if self.has_crc {
            6
        } else {
            4
        }
    }

    fn side_info_len(&self) -> usize {
        match (self.mpeg1, self.channels) {
            (true, 1) => 17,
            (true, _) => 32,
            (false, 1) => 9,
            (false, _) => 17,
        }
    }

    fn main_data_offset(&self) -> usize {
        self.side_info_offset() + self.side_info_len()
    }

    /// Bytes of main data this frame carries, which join the bit reservoir.
    fn main_data_len(&self) -> usize {
        self.length - self.main_data_offset()
    }

    /// How many bytes before this frame its main data starts.
    fn main_data_begin(&self, frame: &[u8]) -> usize {
        let offset = self.side_info_offset();
        if self.mpeg1 {
            usize::from(frame[offset]) << 1 | usize::from(frame[offset + 1] >> 7)
        } else {
            usize::from(frame[offset])
        }
    }

    /// Whether the frame is a Xing, Info or VBRI header frame.
    fn is_vbr_header(&self, frame: &[u8]) -> bool {
        let offset = self.main_data_offset();
        matches!(frame.get(offset..offset + 4), Some(b"Xing" | b"Info"))
            || frame.get(36..40) == Some(b"VBRI")
    }

    /// Zeroes the side info of a Xing, Info or VBRI frame. It holds no audio,
    /// and a decoder takes the frame for a header only when its side info is
    /// zero, as encoders write it (`symphonia` checks this; a header frame
    /// it took for audio would add a frame of noise to the sound).
    fn clear_side_info(&self, frame: &mut [u8]) {
        frame[self.side_info_offset()..self.main_data_offset()].fill(0);
    }

    /// Makes the frame count a Xing, Info or VBRI frame states agree with
    /// the `frames` the scan found: a decoder ends the sound at the stated
    /// count, so a count written short would cut audio the file holds, and
    /// one written long would keep the encoder's end padding. When the count
    /// was wrong, the LAME tag's end padding (counted from it) is dropped and
    /// its start delay kept, and the tag's checksum, which covers the count,
    /// is cleared (0 means unchecked).
    fn correct_frame_count(&self, frame: &mut [u8], frames: usize) {
        /// Xing flags: which optional fields follow, each in this order.
        const FRAME_COUNT_FLAG: u32 = 0x1;
        const BYTE_COUNT_FLAG: u32 = 0x2;
        const TABLE_OF_CONTENTS_FLAG: u32 = 0x4;
        const QUALITY_FLAG: u32 = 0x8;
        const TABLE_OF_CONTENTS_LEN: usize = 100;
        /// In the LAME tag: the 12-bit delay and 12-bit padding, and its
        /// checksum (the LAME tag specification, "Info Tag rev 1").
        const LAME_DELAY_AND_PADDING: Range<usize> = 21..24;
        const LAME_CHECKSUM: Range<usize> = 34..36;
        /// In a VBRI frame, 36 bytes in: the id, version, delay, quality and
        /// byte count come before the frame count.
        const VBRI_FRAME_COUNT: Range<usize> = 50..54;
        let Ok(frames) = u32::try_from(frames) else {
            return;
        };
        let read_u32 = |frame: &[u8], at: usize| {
            frame
                .get(at..at + 4)
                .map(|bytes| u32::from_be_bytes(bytes.try_into().unwrap()))
        };
        if frame.get(36..40) == Some(b"VBRI") {
            if read_u32(frame, VBRI_FRAME_COUNT.start).is_some_and(|count| count != frames) {
                frame[VBRI_FRAME_COUNT].copy_from_slice(&frames.to_be_bytes());
            }
            return;
        }
        let tag = self.main_data_offset();
        let Some(flags) = read_u32(frame, tag + 4) else {
            return;
        };
        if flags & FRAME_COUNT_FLAG == 0 {
            return;
        }
        let count_at = tag + 8;
        if read_u32(frame, count_at).is_none_or(|count| count == frames) {
            return;
        }
        frame[count_at..count_at + 4].copy_from_slice(&frames.to_be_bytes());
        let mut lame = count_at + 4;
        for (flag, length) in [
            (BYTE_COUNT_FLAG, 4),
            (TABLE_OF_CONTENTS_FLAG, TABLE_OF_CONTENTS_LEN),
            (QUALITY_FLAG, 4),
        ] {
            if flags & flag != 0 {
                lame += length;
            }
        }
        if let Some(tag) = frame.get_mut(lame..lame + LAME_CHECKSUM.end) {
            tag[LAME_DELAY_AND_PADDING.start + 1] &= 0xf0;
            tag[LAME_DELAY_AND_PADDING.start + 2] = 0;
            tag[LAME_CHECKSUM].fill(0);
        }
    }

    /// Rewrites the side info so every granule is empty and the main data
    /// starts in this frame: no scalefactor bits, no Huffman bits.
    fn mute(&self, frame: &mut [u8]) {
        let side_info = &mut frame[self.side_info_offset()..self.main_data_offset()];
        let channels = usize::from(self.channels);
        let mono = channels == 1;
        // main_data_begin, private bits and scfsi come first; then each
        // granule and channel: part2_3_length (12 bits), big_values (9),
        // global_gain (8), scalefac_compress (4 in MPEG-1, 9 otherwise).
        let (begin_bits, private_bits, scfsi_bits, granules, granule_bits, compress_bits) =
            if self.mpeg1 {
                (9, if mono { 5 } else { 3 }, 4 * channels, 2, 59, 4)
            } else {
                (8, if mono { 1 } else { 2 }, 0, 1, 63, 9)
            };
        clear_bits(side_info, 0, begin_bits);
        let mut granule_start = begin_bits + private_bits + scfsi_bits;
        for _ in 0..granules * channels {
            clear_bits(side_info, granule_start, 12 + 9);
            clear_bits(side_info, granule_start + 12 + 9 + 8, compress_bits);
            granule_start += granule_bits;
        }
    }
}

fn clear_bits(bytes: &mut [u8], start: usize, count: usize) {
    for bit in start..start + count {
        bytes[bit / 8] &= !(0x80 >> (bit % 8));
    }
}

/// Damage the scan skipped over. Players play through all of it.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Mp3Damage {
    /// Bytes that are not frames, before the first frame or between frames.
    pub(crate) skipped_bytes: usize,
    /// Bytes after the last frame, other than zero padding.
    pub(crate) trailing_bytes: usize,
    /// Frames whose bit reservoir is missing, decoded as silence.
    pub(crate) muted_frames: usize,
}

impl Mp3Damage {
    pub(crate) fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

impl fmt::Display for Mp3Damage {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let parts = [
            (self.skipped_bytes, "byte(s) that are not frames skipped"),
            (self.trailing_bytes, "byte(s) after the last frame ignored"),
            (
                self.muted_frames,
                "frame(s) without their bit reservoir muted",
            ),
        ];
        let mut separator = "";
        for (count, description) in parts.into_iter().filter(|(count, _)| *count > 0) {
            write!(formatter, "{separator}{count} {description}")?;
            separator = ", ";
        }
        Ok(())
    }
}

/// The frames to decode, in order.
pub(super) struct Mp3Frames {
    /// The first frame's header; every frame has its format.
    pub(super) format: FrameHeader,
    /// The Xing, Info or VBRI frame the stream starts with, if any.
    vbr_header: Option<Mp3Frame>,
    frames: Vec<Mp3Frame>,
    pub(super) damage: Mp3Damage,
}

struct Mp3Frame {
    bytes: Range<usize>,
    header: FrameHeader,
    muted: bool,
}

impl Mp3Frames {
    pub(super) fn len(&self) -> usize {
        self.frames.len()
    }

    /// The VBR header frame, its frame count made to agree with the scan,
    /// and the frames back to back, muted ones rewritten.
    pub(super) fn decoder_input(&self, audio: &[u8]) -> Vec<u8> {
        let vbr_header = self.vbr_header.as_ref();
        let vbr_header_bytes = vbr_header.map_or(0..0, |frame| frame.bytes.clone());
        let length = vbr_header_bytes.len()
            + self
                .frames
                .iter()
                .map(|frame| frame.bytes.len())
                .sum::<usize>();
        let mut input = Vec::with_capacity(length);
        input.extend_from_slice(&audio[vbr_header_bytes]);
        if let Some(frame) = vbr_header {
            frame.header.clear_side_info(&mut input);
            frame
                .header
                .correct_frame_count(&mut input, self.frames.len());
        }
        for frame in &self.frames {
            let start = input.len();
            input.extend_from_slice(&audio[frame.bytes.clone()]);
            if frame.muted {
                frame.header.mute(&mut input[start..]);
            }
        }
        input
    }
}

/// The header of the frame the stream starts with.
pub(super) fn first_frame(audio: &[u8]) -> Option<FrameHeader> {
    find_lock(audio, 0).map(|(_, header)| header)
}

/// Finds every frame of the audio (the bytes between leading and trailing
/// tags), following the rules in the module comment.
pub(super) fn scan(audio: &[u8]) -> Result<Mp3Frames, &'static str> {
    let mut frames = Vec::new();
    let mut vbr_header = None;
    let mut damage = Mp3Damage::default();
    let mut format: Option<FrameHeader> = None;
    // Main data bytes of this run of frames a decoder can hold for the next
    // frame's reservoir: the last frame's main_data_begin plus its main data.
    let mut reservoir = 0;
    let mut position = 0;
    let mut in_sync = false;
    let mut at_stream_start = true;

    while position < audio.len() {
        let rest = &audio[position..];
        if let Some(tag_len) = id3v2_tag_len(rest) {
            position += tag_len;
            in_sync = false;
            continue;
        }
        if in_sync {
            let next = FrameHeader::parse(rest)
                .filter(|header| format.is_some_and(|format| format.continues(header)));
            if let Some(header) = next {
                let end = position + header.length;
                if end > audio.len() {
                    break;
                }
                let frame = &audio[position..end];
                if at_stream_start && header.is_vbr_header(frame) {
                    vbr_header = Some(Mp3Frame {
                        bytes: position..end,
                        header,
                        muted: false,
                    });
                } else {
                    let begin = header.main_data_begin(frame);
                    let muted = begin > reservoir;
                    reservoir = header.main_data_len() + if muted { 0 } else { begin };
                    damage.muted_frames += usize::from(muted);
                    frames.push(Mp3Frame {
                        bytes: position..end,
                        header,
                        muted,
                    });
                }
                at_stream_start = false;
                position = end;
                continue;
            }
        }
        let Some((start, header)) = find_lock(audio, position) else {
            break;
        };
        if format.is_some_and(|format| !format.continues(&header)) {
            return Err("audio format changed between frames");
        }
        format.get_or_insert(header);
        damage.skipped_bytes += start - position;
        // The reservoir before lost sync doesn't belong to these frames.
        reservoir = 0;
        position = start;
        in_sync = true;
    }

    let trailing = &audio[position.min(audio.len())..];
    if trailing.iter().any(|byte| *byte != 0) {
        damage.trailing_bytes = trailing.len();
    }
    match format {
        Some(format) if !frames.is_empty() => Ok(Mp3Frames {
            format,
            vbr_header,
            frames,
            damage,
        }),
        _ => Err("no MP3 audio frame found"),
    }
}

/// The first position at or after `from` where frames lock, and its header.
fn find_lock(audio: &[u8], from: usize) -> Option<(usize, FrameHeader)> {
    (from..audio.len()).find_map(|start| {
        let matching_frames = if start == 0 {
            START_MATCHING_FRAMES
        } else {
            RESYNC_MATCHING_FRAMES
        };
        locks(audio, start, matching_frames).map(|header| (start, header))
    })
}

/// The header at `start` when `matching_frames` headers in a row match, or
/// its frames end exactly at the end of the audio.
fn locks(audio: &[u8], start: usize, matching_frames: usize) -> Option<FrameHeader> {
    let first = FrameHeader::parse(&audio[start..])?;
    let mut header = first;
    let mut position = start;
    for _ in 1..matching_frames {
        let next = position + header.length;
        if next == audio.len() {
            return Some(first);
        }
        let following = audio
            .get(next..)
            .and_then(FrameHeader::parse)
            .filter(|following| header.continues(following))?;
        position = next;
        header = following;
    }
    Some(first)
}

/// The length of a valid ID3v2 tag at the start of `bytes`, footer included.
fn id3v2_tag_len(bytes: &[u8]) -> Option<usize> {
    let header = bytes
        .get(..10)
        .filter(|header| header.starts_with(b"ID3"))?;
    if !(2..=4).contains(&header[3]) || header[4] == 0xff {
        return None;
    }
    if header[6..10].iter().any(|byte| byte & 0x80 != 0) {
        return None;
    }
    let size = header[6..10]
        .iter()
        .fold(0_usize, |size, byte| (size << 7) | usize::from(*byte));
    let footer = if header[3] == 4 && header[5] & 0x10 != 0 {
        10
    } else {
        0
    };
    let length = 10 + size + footer;
    (length <= bytes.len()).then_some(length)
}
