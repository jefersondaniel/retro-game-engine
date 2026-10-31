//! Built-in audio decode and routing helpers.
//!
//! This module keeps file-format specifics out of `loading.rs`. Resident sounds
//! are capped before or during decode. Long compressed music is routed as a
//! streamed `Sound` payload so backends can avoid full PCM residency.

use std::io::Cursor;

use crate::{DecodedPcm, Result, SoundData};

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
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Mp3DecodeDiagnostics {
    pub(crate) decoded_frames: usize,
    pub(crate) resident_samples_high_water: usize,
    pub(crate) resident_capacity_high_water: usize,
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
    let cursor = Cursor::new(audio_bytes);
    let mut decoder = puremp3::Mp3Decoder::new(cursor);
    let first = decoder.next_frame().map_err(|error| {
        anyhow::anyhow!("failed to decode first MP3 frame for {path:?}: {error}")
    })?;
    let first_end = decoder.get_ref().position() as usize;
    validate_decoded_frame_start(path, &first, first_end, 0)?;
    let sample_rate = first.header.sample_rate.hz();
    let channels = first.header.channels.num_channels() as u16;
    let bit_rate = first.header.bitrate.bps().max(1) as usize;
    let estimated_seconds = audio_bytes.len().saturating_mul(8) / bit_rate;
    if estimated_seconds as u64 > RESIDENT_MAX_SECONDS {
        return Ok(ResidentMp3DecodeReport {
            outcome: ResidentMp3DecodeOutcome::EarlyStreamHint,
            diagnostics: Mp3DecodeDiagnostics {
                decoded_frames: 1,
                resident_samples_high_water: 0,
                resident_capacity_high_water: 0,
            },
        });
    }

    let max_samples = resident_sample_limit(sample_rate, channels);
    let first_frame_samples = decoded_frame_samples(&first, channels);
    let mut samples = Vec::with_capacity(first_frame_samples.min(max_samples));
    let mut capacity_high_water = samples.capacity();
    let mut decoded_frames = 1;
    if !append_mp3_frame(
        &mut samples,
        &first,
        channels,
        max_samples,
        &mut capacity_high_water,
    ) {
        return Ok(budget_crossed_report(
            decoded_frames,
            samples.len(),
            capacity_high_water,
        ));
    }
    let mut expected_frame_start = first_end;

    loop {
        if expected_frame_start >= audio_bytes.len() {
            break;
        }
        if audio_bytes[expected_frame_start..]
            .iter()
            .all(|byte| *byte == 0)
        {
            break;
        }
        let frame = decoder.next_frame().map_err(|error| {
            anyhow::anyhow!(
                "failed to decode MP3 {path:?} before resident/stream routing completed: {error}"
            )
        })?;
        decoded_frames += 1;
        let frame_end = decoder.get_ref().position() as usize;
        validate_decoded_frame_start(path, &frame, frame_end, expected_frame_start)?;
        expected_frame_start = frame_end;
        if frame.header.sample_rate.hz() != sample_rate
            || frame.header.channels.num_channels() as u16 != channels
        {
            anyhow::bail!(
                "failed to decode MP3 {path:?} before resident/stream routing completed: audio format changed between frames"
            );
        }
        if !append_mp3_frame(
            &mut samples,
            &frame,
            channels,
            max_samples,
            &mut capacity_high_water,
        ) {
            return Ok(budget_crossed_report(
                decoded_frames,
                samples.len(),
                capacity_high_water,
            ));
        }
    }

    let resident_samples_high_water = samples.len();
    Ok(ResidentMp3DecodeReport {
        outcome: ResidentMp3DecodeOutcome::Decoded(DecodedPcm::new(
            sample_rate,
            channels,
            samples,
        )?),
        diagnostics: Mp3DecodeDiagnostics {
            decoded_frames,
            resident_samples_high_water,
            resident_capacity_high_water: capacity_high_water,
        },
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
fn budget_crossed_report(
    decoded_frames: usize,
    resident_samples_high_water: usize,
    resident_capacity_high_water: usize,
) -> ResidentMp3DecodeReport {
    ResidentMp3DecodeReport {
        outcome: ResidentMp3DecodeOutcome::BudgetCrossed,
        diagnostics: Mp3DecodeDiagnostics {
            decoded_frames,
            resident_samples_high_water,
            resident_capacity_high_water,
        },
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn validate_decoded_frame_start(
    path: &str,
    frame: &puremp3::Frame,
    frame_end: usize,
    expected_start: usize,
) -> Result<()> {
    let frame_len = mp3_frame_len(frame);
    let actual_start = frame_end.checked_sub(frame_len).ok_or_else(|| {
        anyhow::anyhow!(
            "failed to decode MP3 {path:?} before resident/stream routing completed: invalid decoded frame extent"
        )
    })?;
    if actual_start != expected_start {
        let skipped = actual_start.saturating_sub(expected_start);
        anyhow::bail!(
            "failed to decode MP3 {path:?} before resident/stream routing completed: skipped {skipped} unrecognized byte(s) before decoded frame"
        );
    }
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
fn mp3_frame_len(frame: &puremp3::Frame) -> usize {
    let coefficient = match frame.header.version {
        puremp3::MpegVersion::Mpeg1 => 144,
        puremp3::MpegVersion::Mpeg2 | puremp3::MpegVersion::Mpeg2_5 => 72,
    };
    coefficient * frame.header.bitrate.bps() as usize / frame.header.sample_rate.hz() as usize
        + usize::from(frame.header.padding)
}

#[cfg(not(target_arch = "wasm32"))]
fn decoded_frame_samples(frame: &puremp3::Frame, channels: u16) -> usize {
    frame.num_samples.saturating_mul(channels as usize)
}

#[cfg(not(target_arch = "wasm32"))]
fn append_mp3_frame(
    samples: &mut Vec<i16>,
    frame: &puremp3::Frame,
    channels: u16,
    max: usize,
    capacity_high_water: &mut usize,
) -> bool {
    let frame_samples = decoded_frame_samples(frame, channels);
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
