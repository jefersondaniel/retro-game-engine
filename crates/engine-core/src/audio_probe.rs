//! Header probes for compressed audio: sample rate, channels, and length,
//! without decoding.
//!
//! Loading uses them to route long OGG to streaming (an Ogg page's granule
//! position is its sample count, so the last page gives the length). Hosts
//! that decode in the browser use the sample rate to place loop regions given
//! in sample frames, since browser decoding resamples to the output rate.
//! The probes read a few header bytes and never fail loudly: `None` means the
//! caller falls back to its ordinary path, where a real decoder reports errors.

/// What an Ogg Vorbis header says about the stream.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct OggVorbisInfo {
    pub(crate) sample_rate: u32,
    pub(crate) channels: u16,
    /// Frames in the stream, from the last page's granule position.
    pub(crate) frames: Option<u64>,
}

const OGG_PAGE_HEADER_LEN: usize = 27;
/// How far from the end to look for the last page: Ogg pages are at most
/// 65,307 bytes.
const OGG_LAST_PAGE_SEARCH: usize = 65_307 + OGG_PAGE_HEADER_LEN;

pub(crate) fn ogg_vorbis_info(bytes: &[u8]) -> Option<OggVorbisInfo> {
    if bytes.get(..4)? != b"OggS" {
        return None;
    }
    let serial = bytes.get(14..18)?;
    let segments = *bytes.get(26)? as usize;
    let packet = bytes.get(OGG_PAGE_HEADER_LEN + segments..)?;
    // Identification header: type 1, "vorbis", version, channels, rate.
    if packet.get(..7)? != b"\x01vorbis" {
        return None;
    }
    let channels = *packet.get(11)? as u16;
    let sample_rate = u32::from_le_bytes(packet.get(12..16)?.try_into().ok()?);
    if channels == 0 || sample_rate == 0 {
        return None;
    }
    Some(OggVorbisInfo {
        sample_rate,
        channels,
        frames: ogg_last_granule(bytes, serial),
    })
}

/// The granule position of the stream's last page that ends a packet.
fn ogg_last_granule(bytes: &[u8], serial: &[u8]) -> Option<u64> {
    let search_from = bytes.len().saturating_sub(OGG_LAST_PAGE_SEARCH);
    let mut end = bytes.len();
    while end > search_from {
        let at = bytes[search_from..end]
            .windows(4)
            .rposition(|window| window == b"OggS")?
            + search_from;
        end = at;
        let Some(header) = bytes.get(at..at + OGG_PAGE_HEADER_LEN) else {
            continue;
        };
        if header[4] != 0 || &header[14..18] != serial {
            continue;
        }
        let granule = i64::from_le_bytes(header[6..14].try_into().ok()?);
        // -1 marks a page on which no packet ends.
        if granule >= 0 {
            return Some(granule as u64);
        }
    }
    None
}

/// The sample rate of the first MPEG audio frame, after any ID3v2 tag.
pub(crate) fn mp3_sample_rate(bytes: &[u8]) -> Option<u32> {
    let mut at = 0;
    if bytes.get(..3) == Some(b"ID3") {
        let size = bytes
            .get(6..10)?
            .iter()
            .fold(0_usize, |size, byte| (size << 7) | (*byte & 0x7f) as usize);
        let footer = if bytes.get(5)? & 0x10 != 0 { 10 } else { 0 };
        at = 10 + size + footer;
    }
    // Look for a plausible frame header in the first few KiB.
    let window = bytes.get(at..)?;
    window.windows(4).take(16 * 1024).find_map(|header| {
        if header[0] != 0xff || header[1] & 0xe0 != 0xe0 {
            return None;
        }
        let version = (header[1] >> 3) & 0x3;
        let layer = (header[1] >> 1) & 0x3;
        let bitrate = header[2] >> 4;
        let rate_index = (header[2] >> 2) & 0x3;
        if version == 1 || layer == 0 || bitrate == 0xf || rate_index == 3 {
            return None;
        }
        let base = [44_100, 48_000, 32_000][rate_index as usize];
        Some(match version {
            3 => base,     // MPEG-1
            2 => base / 2, // MPEG-2
            _ => base / 4, // MPEG-2.5
        })
    })
}

/// The source sample rate of encoded or streamed audio bytes, when a probe
/// for its MIME type finds one. Hosts that decode in the browser use it to
/// place loop regions given in sample frames.
#[doc(hidden)]
pub fn encoded_audio_sample_rate(bytes: &[u8], mime: &str) -> Option<u32> {
    match mime {
        "audio/ogg" => ogg_vorbis_info(bytes).map(|info| info.sample_rate),
        "audio/mpeg" => mp3_sample_rate(bytes),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const JUMP_OGG: &[u8] =
        include_bytes!("../../../examples/assets/kenney-new-platformer-pack/sounds/sfx_jump.ogg");
    const ADVENTURE_MP3: &[u8] =
        include_bytes!("../../../examples/assets/komiku-poupi-adventures/adventure.mp3");
    const JUMP_OGG_FRAMES: u64 = 7_054;

    #[test]
    fn ogg_probe_reads_rate_channels_and_length_from_headers() {
        let info = ogg_vorbis_info(JUMP_OGG).expect("committed OGG fixture probes");
        assert_eq!(info.sample_rate, 44_100);
        assert_eq!(info.channels, 1);
        // The frame count the OGG decoder gives for the fixture (engine-audio's
        // decoder tests decode the same file).
        assert_eq!(info.frames, Some(JUMP_OGG_FRAMES));
    }

    #[test]
    fn probes_reject_other_bytes() {
        assert_eq!(ogg_vorbis_info(b"RIFF....WAVE"), None);
        assert_eq!(ogg_vorbis_info(&JUMP_OGG[..40]), None);
        assert_eq!(mp3_sample_rate(b"not audio at all"), None);
        assert_eq!(encoded_audio_sample_rate(JUMP_OGG, "audio/wav"), None);
    }

    #[test]
    fn mp3_probe_skips_the_id3_tag_and_reads_the_frame_rate() {
        assert_eq!(mp3_sample_rate(ADVENTURE_MP3), Some(44_100));
        // The tag body holds a fake MPEG-1 header that must be skipped.
        let mut tagged = b"ID3\x04\x00\x00\x00\x00\x00\x04\xff\xfb\x90\x00".to_vec();
        tagged.extend_from_slice(&[0xff, 0xf3, 0x84, 0x00]); // MPEG-2 layer 3, 24 kHz
        assert_eq!(mp3_sample_rate(&tagged), Some(24_000));
    }
}
