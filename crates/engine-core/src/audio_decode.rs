//! Built-in audio decode and routing helpers.
//!
//! This module keeps file-format specifics out of `loading.rs`. Resident sounds
//! are capped before or during decode. Long compressed music is routed as a
//! streamed `Sound` payload so backends can avoid full PCM residency.
//!
//! WAV is decoded here. MP3 and OGG are decoded by the audio backend (on
//! native and libretro hosts, `symphonia` in `engine-audio`; in the browser,
//! the browser), so this crate carries no compressed-audio decoder. On native
//! targets, MP3 frames are found by [`mp3_frames`] at load: their count
//! chooses resident or streamed, and a resident MP3 goes to the backend as
//! its frames alone, back to back, so damage that players play through
//! doesn't reach the decoder (ADR 0090).

use std::io::Cursor;

use crate::{DecodedPcm, Result, SoundData};

/// The MIME type of MP3 payloads.
const MP3_MIME: &str = "audio/mpeg";

#[cfg(not(target_arch = "wasm32"))]
mod mp3_frames;

#[cfg(all(test, not(target_arch = "wasm32")))]
pub(crate) use mp3_frames::Mp3Damage;

pub(crate) const RESIDENT_MAX_SECONDS: u64 = 30;
pub(crate) const RESIDENT_MAX_I16_BYTES: usize = 8 * 1024 * 1024;

pub(crate) fn decode_wav(path: &str, bytes: &[u8]) -> Result<SoundData> {
    let cursor = Cursor::new(bytes);
    let mut reader = hound::WavReader::new(cursor)
        .map_err(|error| anyhow::anyhow!("failed to read WAV {path:?}: {error}"))?;
    let spec = reader.spec();
    if spec.channels == 0 || spec.sample_rate == 0 {
        anyhow::bail!("invalid WAV {path:?}: sample rate and channels must be non-zero");
    }

    let max_samples = resident_sample_limit(spec.sample_rate, spec.channels);
    if reader.duration() as usize > max_samples {
        anyhow::bail!(
            "WAV {path:?} exceeds resident sound budget of {RESIDENT_MAX_SECONDS}s or {} bytes; use short WAV for SFX or compressed MP3/OGG for streamed music",
            RESIDENT_MAX_I16_BYTES
        );
    }

    let mut samples = Vec::with_capacity(reader.duration() as usize);
    match spec.sample_format {
        hound::SampleFormat::Int if spec.bits_per_sample <= 16 => {
            for sample in reader.samples::<i16>() {
                let sample = sample? << (16 - spec.bits_per_sample);
                push_capped_sample(path, &mut samples, sample, max_samples)?;
            }
        }
        hound::SampleFormat::Int => {
            let shift = spec.bits_per_sample.saturating_sub(16) as u32;
            for sample in reader.samples::<i32>() {
                let sample = (sample? >> shift).clamp(i16::MIN as i32, i16::MAX as i32) as i16;
                push_capped_sample(path, &mut samples, sample, max_samples)?;
            }
        }
        hound::SampleFormat::Float => {
            for sample in reader.samples::<f32>() {
                let sample = (sample?.clamp(-1.0, 1.0) * i16::MAX as f32) as i16;
                push_capped_sample(path, &mut samples, sample, max_samples)?;
            }
        }
    }

    Ok(SoundData::pcm(DecodedPcm::new(
        spec.sample_rate,
        spec.channels,
        samples,
    )?))
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn decode_or_stream_mp3(path: &str, bytes: Vec<u8>) -> Result<SoundData> {
    route_mp3_with_diagnostics(path, bytes).map(|(sound, _diagnostics)| sound)
}

/// Chooses resident or streamed for an MP3 without decoding it.
///
/// A file whose first frame's bitrate says it is longer than the resident
/// budget streams at once. Otherwise its frames are found, and their count
/// gives its length exactly (every Layer III frame of a stream decodes to
/// the same number of samples): within the budget, the sound is resident and
/// its payload is its frames back to back, for the backend to decode;
/// longer, it streams.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn route_mp3_with_diagnostics(
    path: &str,
    bytes: Vec<u8>,
) -> Result<(SoundData, Mp3RouteDiagnostics)> {
    let audio_bytes = mp3_audio_bytes(path, &bytes)?;
    let first = mp3_frames::first_frame(audio_bytes).ok_or_else(|| {
        anyhow::anyhow!("failed to decode MP3 {path:?}: no MP3 audio frame found")
    })?;
    let estimated_seconds = audio_bytes.len().saturating_mul(8) / first.bitrate_bps as usize;
    if estimated_seconds as u64 > RESIDENT_MAX_SECONDS {
        return Ok((
            SoundData::streamed_bytes(bytes, MP3_MIME)?,
            Mp3RouteDiagnostics::default(),
        ));
    }

    let frames = mp3_frames::scan(audio_bytes)
        .map_err(|error| anyhow::anyhow!("failed to decode MP3 {path:?}: {error}"))?;
    if !frames.damage.is_empty() {
        log::warn!(
            "MP3 {path:?} is damaged; playing it as players do: {}",
            frames.damage
        );
    }
    let diagnostics = Mp3RouteDiagnostics {
        scanned_frames: frames.len(),
        damage: frames.damage,
    };
    let channels = frames.format.channels;
    let samples = frames
        .len()
        .saturating_mul(frames.format.samples_per_frame())
        .saturating_mul(usize::from(channels));
    if samples > resident_sample_limit(frames.format.sample_rate, channels) {
        return Ok((SoundData::streamed_bytes(bytes, MP3_MIME)?, diagnostics));
    }
    let sound = SoundData::encoded(frames.decoder_input(audio_bytes), MP3_MIME)?;
    Ok((sound, diagnostics))
}

/// What routing an MP3 found, for tests.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Mp3RouteDiagnostics {
    /// Audio frames found; 0 when the first frame's estimate streamed it.
    pub(crate) scanned_frames: usize,
    pub(crate) damage: mp3_frames::Mp3Damage,
}

#[cfg(not(target_arch = "wasm32"))]
fn mp3_audio_bytes<'a>(path: &str, bytes: &'a [u8]) -> Result<&'a [u8]> {
    let start = leading_id3v2_len(path, bytes)?;
    let end = trailing_metadata_start(path, bytes, start)?;
    bytes
        .get(start..end)
        .filter(|audio| !audio.is_empty())
        .ok_or_else(|| anyhow::anyhow!("failed to probe MP3 {path:?}: metadata has no audio"))
}

#[cfg(not(target_arch = "wasm32"))]
fn leading_id3v2_len(path: &str, bytes: &[u8]) -> Result<usize> {
    if !bytes.starts_with(b"ID3") {
        return Ok(0);
    }
    let header = bytes
        .get(..10)
        .ok_or_else(|| anyhow::anyhow!("failed to probe MP3 {path:?}: truncated ID3v2 header"))?;
    if !(2..=4).contains(&header[3]) || header[4] == 0xff {
        anyhow::bail!(
            "failed to probe MP3 {path:?}: unsupported ID3v2 version {}.{}",
            header[3],
            header[4]
        );
    }
    if header[6..10].iter().any(|byte| byte & 0x80 != 0) {
        anyhow::bail!("failed to probe MP3 {path:?}: invalid ID3v2 metadata size");
    }
    let metadata_len = header[6..10]
        .iter()
        .fold(0_usize, |size, byte| (size << 7) | *byte as usize);
    let footer_len = usize::from(header[3] == 4 && header[5] & 0x10 != 0) * 10;
    let total_len = 10_usize
        .checked_add(metadata_len)
        .and_then(|offset| offset.checked_add(footer_len))
        .ok_or_else(|| anyhow::anyhow!("failed to probe MP3 {path:?}: ID3v2 size overflow"))?;
    if total_len > bytes.len() {
        anyhow::bail!("failed to probe MP3 {path:?}: truncated ID3v2 metadata");
    }
    Ok(total_len)
}

#[cfg(not(target_arch = "wasm32"))]
fn trailing_metadata_start(path: &str, bytes: &[u8], audio_start: usize) -> Result<usize> {
    let original_end = bytes.len();
    if let Some(tag_start) = strip_fixed_end_tags(path, bytes, audio_start, original_end)? {
        return Ok(tag_start);
    }

    let mut zero_trimmed_end = original_end;
    while zero_trimmed_end > audio_start && bytes[zero_trimmed_end - 1] == 0 {
        zero_trimmed_end -= 1;
    }
    if zero_trimmed_end == original_end {
        return Ok(original_end);
    }

    const MAX_TAG_TRAILING_ZERO_BYTES: usize = 128;
    let last_candidate_end = original_end.min(
        zero_trimmed_end
            .checked_add(MAX_TAG_TRAILING_ZERO_BYTES)
            .unwrap_or(original_end),
    );
    for candidate_end in zero_trimmed_end..=last_candidate_end {
        if let Some(tag_start) = strip_fixed_end_tags(path, bytes, audio_start, candidate_end)? {
            return Ok(tag_start);
        }
    }

    Ok(original_end)
}

#[cfg(not(target_arch = "wasm32"))]
fn strip_fixed_end_tags(
    path: &str,
    bytes: &[u8],
    audio_start: usize,
    mut end: usize,
) -> Result<Option<usize>> {
    const ID3V1_LEN: usize = 128;
    const APE_FOOTER_LEN: usize = 32;
    const APE_MAGIC: &[u8; 8] = b"APETAGEX";

    let original_end = end;
    loop {
        if end.saturating_sub(audio_start) >= ID3V1_LEN
            && bytes.get(end - ID3V1_LEN..end - ID3V1_LEN + 3) == Some(b"TAG")
        {
            end -= ID3V1_LEN;
            continue;
        }
        if end.saturating_sub(audio_start) >= APE_FOOTER_LEN
            && bytes.get(end - APE_FOOTER_LEN..end - APE_FOOTER_LEN + APE_MAGIC.len())
                == Some(APE_MAGIC)
        {
            let footer = &bytes[end - APE_FOOTER_LEN..end];
            let version = u32::from_le_bytes(footer[8..12].try_into().expect("fixed APE field"));
            let tag_len =
                u32::from_le_bytes(footer[12..16].try_into().expect("fixed APE field")) as usize;
            if !matches!(version, 1_000 | 2_000)
                || tag_len < APE_FOOTER_LEN
                || tag_len > end.saturating_sub(audio_start)
            {
                anyhow::bail!("failed to probe MP3 {path:?}: invalid trailing APEv2 tag");
            }
            end -= tag_len;
            if end.saturating_sub(audio_start) >= APE_FOOTER_LEN
                && bytes.get(end - APE_FOOTER_LEN..end - APE_FOOTER_LEN + APE_MAGIC.len())
                    == Some(APE_MAGIC)
            {
                end -= APE_FOOTER_LEN;
            }
            continue;
        }
        break;
    }

    Ok((end != original_end).then_some(end))
}

/// Which decoder will play an OGG, which decides how it is routed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum OggDecoder {
    /// The browser's, on the web host.
    Browser,
    /// The software backend's, on every other host.
    Software,
}

impl OggDecoder {
    /// The decoder of the host this build is for.
    pub(crate) const HOST: Self = if cfg!(target_arch = "wasm32") {
        Self::Browser
    } else {
        Self::Software
    };
}

/// OGG Vorbis is decoded by the audio backend, resident or streamed by the
/// rule of the host's decoder ([`route_ogg_for`]).
pub(crate) fn route_ogg(bytes: Vec<u8>) -> Result<SoundData> {
    route_ogg_for(bytes, OggDecoder::HOST)
}

/// - Browser: streamed when the last page near the end of the file says the
///   sound is longer than the resident budget, resident otherwise (the
///   browser decodes what it is given). This is the rule the web host has
///   always had: a resident sound loops in the audio graph, sample-exact,
///   where a streamed one is a media element.
/// - Software: probed from the first page wherever it is. Resident when
///   the pages show that the whole sound, every chained link, fits the
///   resident budget; streamed when they show it doesn't, or don't show its
///   length (the backend's decoder plays every link and past damage).
///   Resident, as on `main`, when that page holds no Vorbis header: the
///   decode worker then judges the file, and streams it if it decodes past
///   the budget.
pub(crate) fn route_ogg_for(bytes: Vec<u8>, decoder: OggDecoder) -> Result<SoundData> {
    use crate::audio_probe::{ogg_last_granule, ogg_sound_frames, ogg_vorbis_header};
    let header = || ogg_vorbis_header(&bytes);
    let over_budget = |frames: u64, header: crate::audio_probe::OggVorbisHeader| {
        frames.saturating_mul(u64::from(header.channels))
            > resident_sample_limit(header.sample_rate, header.channels) as u64
    };
    let streams = match decoder {
        OggDecoder::Browser => header().is_some_and(|header| {
            ogg_last_granule(&bytes).is_some_and(|frames| over_budget(frames, header))
        }),
        // The software decoder synchronises to the first page wherever it
        // is (a tag or junk may come first), so the probes start there,
        // once, when the sound loads.
        OggDecoder::Software => {
            let first_page = bytes
                .windows(4)
                .position(|window| window == b"OggS")
                .unwrap_or(bytes.len());
            let audio = &bytes[first_page..];
            // No header there (an empty first page, another stream first,
            // or no Ogg at all): resident as on `main`, and the decode
            // worker, which opens the file with the demuxer, fails it or
            // streams it once it decodes past the budget.
            ogg_vorbis_header(audio).is_some_and(|header| {
                ogg_sound_frames(audio).is_none_or(|frames| over_budget(frames, header))
            })
        }
    };
    if streams {
        SoundData::streamed_bytes(bytes, "audio/ogg")
    } else {
        SoundData::encoded(bytes, "audio/ogg")
    }
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn decode_or_stream_mp3(_path: &str, bytes: Vec<u8>) -> Result<SoundData> {
    SoundData::streamed_bytes(bytes, MP3_MIME)
}

fn resident_sample_limit(sample_rate: u32, channels: u16) -> usize {
    let duration_samples = sample_rate as u64 * channels as u64 * RESIDENT_MAX_SECONDS;
    duration_samples.min((RESIDENT_MAX_I16_BYTES / 2) as u64) as usize
}

fn push_capped_sample(path: &str, samples: &mut Vec<i16>, sample: i16, max: usize) -> Result<()> {
    if samples.len() >= max {
        anyhow::bail!(
            "audio {path:?} exceeds resident sound budget of {RESIDENT_MAX_SECONDS}s or {} bytes",
            RESIDENT_MAX_I16_BYTES
        );
    }
    samples.push(sample);
    Ok(())
}
