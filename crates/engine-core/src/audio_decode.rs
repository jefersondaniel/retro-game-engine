//! Built-in audio decode and routing helpers.
//!
//! This module keeps file-format specifics out of `loading.rs`. Resident sounds
//! are capped before or during decode. Long compressed music is routed as a
//! streamed `Sound` payload so backends can avoid full PCM residency. On
//! native targets, MP3 frames are found by [`mp3_frames`] before `puremp3`
//! decodes them, so damage that players play through doesn't fail a load.

use std::io::Cursor;

use crate::{DecodedPcm, Result, SoundData};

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
    decode_or_stream_mp3_with_diagnostics(path, bytes).map(|(sound, _diagnostics)| sound)
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn decode_or_stream_mp3_with_diagnostics(
    path: &str,
    bytes: Vec<u8>,
) -> Result<(SoundData, Mp3DecodeDiagnostics)> {
    let report = decode_resident_mp3(path, &bytes)?;
    let sound = match report.outcome {
        ResidentMp3DecodeOutcome::Decoded(pcm) => SoundData::pcm(pcm),
        ResidentMp3DecodeOutcome::EarlyStreamHint | ResidentMp3DecodeOutcome::BudgetCrossed => {
            SoundData::streamed_bytes(bytes, "audio/mpeg")?
        }
    };
    Ok((sound, report.diagnostics))
}

#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Mp3DecodeDiagnostics {
    pub(crate) decoded_frames: usize,
    pub(crate) resident_samples_high_water: usize,
    pub(crate) resident_capacity_high_water: usize,
    pub(crate) damage: mp3_frames::Mp3Damage,
}

#[cfg(not(target_arch = "wasm32"))]
struct ResidentMp3DecodeReport {
    outcome: ResidentMp3DecodeOutcome,
    diagnostics: Mp3DecodeDiagnostics,
}

#[cfg(not(target_arch = "wasm32"))]
enum ResidentMp3DecodeOutcome {
    Decoded(DecodedPcm),
    EarlyStreamHint,
    BudgetCrossed,
}

#[cfg(not(target_arch = "wasm32"))]
fn decode_resident_mp3(path: &str, bytes: &[u8]) -> Result<ResidentMp3DecodeReport> {
    let audio_bytes = mp3_audio_bytes(path, bytes)?;
    let first = mp3_frames::first_frame(audio_bytes).ok_or_else(|| {
        anyhow::anyhow!("failed to decode MP3 {path:?}: no MP3 audio frame found")
    })?;
    let estimated_seconds = audio_bytes.len().saturating_mul(8) / first.bitrate_bps as usize;
    if estimated_seconds as u64 > RESIDENT_MAX_SECONDS {
        return Ok(ResidentMp3DecodeReport {
            outcome: ResidentMp3DecodeOutcome::EarlyStreamHint,
            diagnostics: Mp3DecodeDiagnostics::default(),
        });
    }

    let frames = mp3_frames::scan(audio_bytes)
        .map_err(|error| anyhow::anyhow!("failed to decode MP3 {path:?}: {error}"))?;
    if !frames.damage.is_empty() {
        log::warn!(
            "MP3 {path:?} is damaged; playing it as players do: {}",
            frames.damage
        );
    }
    let sample_rate = frames.format.sample_rate;
    let channels = frames.format.channels;
    let max_samples = resident_sample_limit(sample_rate, channels);
    let mut diagnostics = Mp3DecodeDiagnostics {
        damage: frames.damage,
        ..Mp3DecodeDiagnostics::default()
    };
    let mut samples = Vec::new();

    // `puremp3` gets only the frames the scan accepted, back to back, so each
    // call must consume exactly the next one.
    let (input, frame_ends) = frames.decoder_input(audio_bytes);
    let mut decoder = puremp3::Mp3Decoder::new(Cursor::new(input.as_slice()));
    for frame_end in frame_ends {
        let frame = decoder.next_frame().map_err(|error| {
            anyhow::anyhow!(
                "failed to decode MP3 {path:?} before resident/stream routing completed: {error}"
            )
        })?;
        if decoder.get_ref().position() as usize != frame_end {
            anyhow::bail!(
                "failed to decode MP3 {path:?} before resident/stream routing completed: decoder lost frame alignment"
            );
        }
        diagnostics.decoded_frames += 1;
        if !append_mp3_frame(
            &mut samples,
            &frame,
            channels,
            max_samples,
            &mut diagnostics.resident_capacity_high_water,
        ) {
            diagnostics.resident_samples_high_water = samples.len();
            return Ok(ResidentMp3DecodeReport {
                outcome: ResidentMp3DecodeOutcome::BudgetCrossed,
                diagnostics,
            });
        }
    }
    debug_assert_eq!(diagnostics.decoded_frames, frames.len());

    diagnostics.resident_samples_high_water = samples.len();
    Ok(ResidentMp3DecodeReport {
        outcome: ResidentMp3DecodeOutcome::Decoded(DecodedPcm::new(
            sample_rate,
            channels,
            samples,
        )?),
        diagnostics,
    })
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

/// OGG Vorbis is decoded by the audio backend: resident when its header says
/// it fits the resident budget, streamed when longer. A stream whose length
/// the header does not give stays resident, and its decoder enforces the
/// budget.
pub(crate) fn route_ogg(bytes: Vec<u8>) -> Result<SoundData> {
    let streams = crate::audio_probe::ogg_vorbis_info(&bytes).is_some_and(|info| {
        info.frames.is_some_and(|frames| {
            frames.saturating_mul(info.channels as u64)
                > resident_sample_limit(info.sample_rate, info.channels) as u64
        })
    });
    if streams {
        SoundData::streamed_bytes(bytes, "audio/ogg")
    } else {
        SoundData::encoded(bytes, "audio/ogg")
    }
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn decode_or_stream_mp3(_path: &str, bytes: Vec<u8>) -> Result<SoundData> {
    SoundData::streamed_bytes(bytes, "audio/mpeg")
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

#[cfg(not(target_arch = "wasm32"))]
fn append_mp3_frame(
    samples: &mut Vec<i16>,
    frame: &puremp3::Frame,
    channels: u16,
    max: usize,
    capacity_high_water: &mut usize,
) -> bool {
    let frame_samples = frame.num_samples.saturating_mul(channels as usize);
    if frame_samples > max.saturating_sub(samples.len()) {
        return false;
    }
    let required_capacity = samples.len() + frame_samples;
    if required_capacity > samples.capacity() {
        let grown_capacity = samples
            .capacity()
            .saturating_mul(2)
            .max(required_capacity)
            .min(max);
        samples.reserve_exact(grown_capacity - samples.len());
    }
    *capacity_high_water = (*capacity_high_water).max(samples.capacity());
    for index in 0..frame.num_samples {
        let left = float_to_i16(frame.samples[0][index]);
        samples.push(left);
        if channels == 2 {
            let right = float_to_i16(frame.samples[1][index]);
            samples.push(right);
        }
    }
    true
}

#[cfg(not(target_arch = "wasm32"))]
fn float_to_i16(sample: f32) -> i16 {
    (sample.clamp(-1.0, 1.0) * i16::MAX as f32) as i16
}
