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
                push_capped_sample(path, &mut samples, sample?, max_samples)?;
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
    let cursor = Cursor::new(bytes.as_slice());
    let mut decoder = puremp3::Mp3Decoder::new(cursor);
    let first = match decoder.next_frame() {
        Ok(frame) => frame,
        Err(_) => return SoundData::streamed_bytes(bytes, "audio/mpeg"),
    };
    let sample_rate = first.header.sample_rate.hz();
    let channels = first.header.channels.num_channels() as u16;
    let bit_rate = first.header.bitrate.bps().max(1) as usize;
    let estimated_seconds = bytes.len().saturating_mul(8) / bit_rate;
    if estimated_seconds as u64 > RESIDENT_MAX_SECONDS {
        return SoundData::streamed_bytes(bytes, "audio/mpeg");
    }

    let max_samples = resident_sample_limit(sample_rate, channels);
    let mut samples = Vec::new();
    append_mp3_frame(path, &mut samples, &first, channels, max_samples)?;
    while let Ok(frame) = decoder.next_frame() {
        append_mp3_frame(path, &mut samples, &frame, channels, max_samples)?;
    }
    Ok(SoundData::pcm(DecodedPcm::new(
        sample_rate,
        channels,
        samples,
    )?))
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
    path: &str,
    samples: &mut Vec<i16>,
    frame: &puremp3::Frame,
    channels: u16,
    max: usize,
) -> Result<()> {
    for index in 0..frame.num_samples {
        let left = float_to_i16(frame.samples[0][index]);
        push_capped_sample(path, samples, left, max)?;
        if channels == 2 {
            let right = float_to_i16(frame.samples[1][index]);
            push_capped_sample(path, samples, right, max)?;
        }
    }
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
fn float_to_i16(sample: f32) -> i16 {
    (sample.clamp(-1.0, 1.0) * i16::MAX as f32) as i16
}
