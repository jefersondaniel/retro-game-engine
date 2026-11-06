//! cpal device stream for native audio: desktop backends and Core Audio on
//! iOS. Android uses OpenSL ES instead (`device_opensles.rs`, ADR 0031),
//! because cpal's Android backend links AAudio, which needs API 26.
//!
//! The stream picks a device config matching the requested mix format and
//! converts the ring's i16 samples to the device sample type in the callback.
//! Among the matching configs it takes the best sample format by cpal's own
//! ranking (float first, 8-bit near last), as rodio does: ALSA lists 8-bit
//! formats first, and taking the first match played everything at 8 bits.

use std::sync::Arc;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{
    FromSample, OutputCallbackInfo, SampleFormat, SizedSample, Stream, StreamConfig,
    SupportedStreamConfig, SupportedStreamConfigRange,
};

use engine_core::AudioConfig as MixFormat;

use super::output::{
    audio_startup_error, i16_sample_to_unit_f32, record_stream_error, write_output,
    NativeAudioDiagnosticsAtomics,
};

pub(super) struct DeviceStream {
    stream: Stream,
}

impl DeviceStream {
    pub(super) fn open(
        mix_format: MixFormat,
        consumer: ringbuf::HeapCons<i16>,
        diagnostics: Arc<NativeAudioDiagnosticsAtomics>,
    ) -> anyhow::Result<Self> {
        let host = cpal::default_host();
        let device = host
            .default_output_device()
            .ok_or_else(default_output_device_error)?;
        let device_label = device.to_string();
        let supported_configs = device.supported_output_configs().map_err(|error| {
            audio_startup_error(
                "query supported output configs",
                Some(&device_label),
                error.to_string(),
            )
        })?;
        let supported_configs = supported_configs.collect::<Vec<_>>();
        let selected_config = select_supported_output_config(&supported_configs, mix_format)
            .ok_or_else(|| {
                audio_startup_error(
                    "select requested output format",
                    Some(&device_label),
                    format!(
                        "requested {} Hz, {} channel(s); supported output ranges: {}",
                        mix_format.sample_rate,
                        mix_format.channels,
                        format_supported_output_ranges(&supported_configs)
                    ),
                )
            })?;
        let sample_format = selected_config.sample_format();
        let stream_config = selected_config.config();
        let stream = build_stream(&device, sample_format, stream_config, consumer, diagnostics)
            .map_err(|error| {
                audio_startup_error(
                    "build output stream",
                    Some(&device_label),
                    format!(
                        "{} Hz, {} channel(s), {sample_format:?}: {error}",
                        stream_config.sample_rate, stream_config.channels
                    ),
                )
            })?;
        stream.play().map_err(|error| {
            audio_startup_error(
                "start output stream",
                Some(&device_label),
                error.to_string(),
            )
        })?;
        Ok(Self { stream })
    }

    pub(super) fn set_paused(&self, paused: bool) -> Result<(), String> {
        let result = if paused {
            self.stream.pause()
        } else {
            self.stream.play()
        };
        result.map_err(|error| error.to_string())
    }
}

fn default_output_device_error() -> anyhow::Error {
    audio_startup_error(
        "find default output device",
        None,
        "no default output device was reported",
    )
}

fn select_supported_output_config(
    ranges: &[SupportedStreamConfigRange],
    mix_format: MixFormat,
) -> Option<SupportedStreamConfig> {
    let requested_rate = mix_format.sample_rate;
    ranges
        .iter()
        .filter(|range| {
            range.channels() == mix_format.channels && range.contains_rate(requested_rate)
        })
        .max_by(|left, right| left.cmp_default_heuristics(right))
        .and_then(|range| range.try_with_sample_rate(requested_rate))
}

fn format_supported_output_ranges(ranges: &[SupportedStreamConfigRange]) -> String {
    if ranges.is_empty() {
        return "none reported".to_owned();
    }
    const MAX_RANGES: usize = 8;
    let mut parts = ranges
        .iter()
        .take(MAX_RANGES)
        .map(|range| {
            format!(
                "{} channel(s), {}-{} Hz, {:?}",
                range.channels(),
                range.min_sample_rate(),
                range.max_sample_rate(),
                range.sample_format()
            )
        })
        .collect::<Vec<_>>();
    if ranges.len() > MAX_RANGES {
        parts.push(format!("... {} more", ranges.len() - MAX_RANGES));
    }
    parts.join("; ")
}

fn build_stream(
    device: &cpal::Device,
    sample_format: SampleFormat,
    config: StreamConfig,
    consumer: ringbuf::HeapCons<i16>,
    diagnostics: Arc<NativeAudioDiagnosticsAtomics>,
) -> anyhow::Result<Stream> {
    let stream_error_diagnostics = diagnostics.clone();
    let err_fn = move |error| {
        record_stream_error(&stream_error_diagnostics, error);
    };
    match sample_format {
        SampleFormat::I8 => {
            build_stream_typed::<i8, _>(device, config, consumer, diagnostics, err_fn)
        }
        SampleFormat::I16 => {
            build_stream_typed::<i16, _>(device, config, consumer, diagnostics, err_fn)
        }
        SampleFormat::I32 => {
            build_stream_typed::<i32, _>(device, config, consumer, diagnostics, err_fn)
        }
        SampleFormat::I64 => {
            build_stream_typed::<i64, _>(device, config, consumer, diagnostics, err_fn)
        }
        SampleFormat::U8 => {
            build_stream_typed::<u8, _>(device, config, consumer, diagnostics, err_fn)
        }
        SampleFormat::U16 => {
            build_stream_typed::<u16, _>(device, config, consumer, diagnostics, err_fn)
        }
        SampleFormat::U32 => {
            build_stream_typed::<u32, _>(device, config, consumer, diagnostics, err_fn)
        }
        SampleFormat::U64 => {
            build_stream_typed::<u64, _>(device, config, consumer, diagnostics, err_fn)
        }
        SampleFormat::F32 => {
            build_stream_typed::<f32, _>(device, config, consumer, diagnostics, err_fn)
        }
        SampleFormat::F64 => {
            build_stream_typed::<f64, _>(device, config, consumer, diagnostics, err_fn)
        }
        other => anyhow::bail!("native audio sample format {other:?} is not supported"),
    }
}

fn build_stream_typed<T, E>(
    device: &cpal::Device,
    config: StreamConfig,
    mut consumer: ringbuf::HeapCons<i16>,
    diagnostics: Arc<NativeAudioDiagnosticsAtomics>,
    err_fn: E,
) -> anyhow::Result<Stream>
where
    T: SizedSample + FromSample<f32>,
    E: FnMut(cpal::Error) + Send + 'static,
{
    Ok(device.build_output_stream(
        config,
        move |data: &mut [T], _info: &OutputCallbackInfo| {
            write_output(data, &mut consumer, &diagnostics, |sample| {
                T::from_sample(i16_sample_to_unit_f32(sample))
            })
        },
        err_fn,
        None,
    )?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn range(
        channels: u16,
        min_sample_rate: u32,
        max_sample_rate: u32,
        sample_format: SampleFormat,
    ) -> SupportedStreamConfigRange {
        SupportedStreamConfigRange::new(
            channels,
            min_sample_rate,
            max_sample_rate,
            cpal::SupportedBufferSize::Unknown,
            sample_format,
        )
    }

    #[test]
    fn selects_requested_supported_output_config() {
        let ranges = [
            range(1, 44_100, 44_100, SampleFormat::I16),
            range(2, 44_100, 96_000, SampleFormat::F32),
        ];

        let selected = select_supported_output_config(
            &ranges,
            MixFormat {
                sample_rate: 48_000,
                channels: 2,
            },
        )
        .expect("matching output range should be selected");

        assert_eq!(selected.channels(), 2);
        assert_eq!(selected.sample_rate(), 48_000);
        assert_eq!(selected.sample_format(), SampleFormat::F32);
    }

    #[test]
    fn prefers_the_best_sample_format_over_the_first_listed() {
        // ALSA lists its formats from 8-bit up.
        let ranges = [
            range(2, 8_000, 192_000, SampleFormat::I8),
            range(2, 8_000, 192_000, SampleFormat::U8),
            range(2, 8_000, 192_000, SampleFormat::I16),
            range(2, 8_000, 192_000, SampleFormat::F32),
        ];
        let mix_format = MixFormat {
            sample_rate: 48_000,
            channels: 2,
        };

        let selected = select_supported_output_config(&ranges, mix_format)
            .expect("matching output range should be selected");
        assert_eq!(selected.sample_format(), SampleFormat::F32);

        let selected = select_supported_output_config(&ranges[..3], mix_format)
            .expect("matching output range should be selected");
        assert_eq!(selected.sample_format(), SampleFormat::I16);
    }

    #[test]
    fn rejects_unsupported_requested_output_config() {
        let ranges = [range(1, 44_100, 44_100, SampleFormat::I16)];

        assert!(select_supported_output_config(
            &ranges,
            MixFormat {
                sample_rate: 48_000,
                channels: 2,
            },
        )
        .is_none());
    }

    #[test]
    fn formats_supported_output_ranges_for_diagnostics() {
        let ranges = [
            range(1, 44_100, 44_100, SampleFormat::I16),
            range(2, 44_100, 96_000, SampleFormat::F32),
        ];
        let message = format_supported_output_ranges(&ranges);

        assert!(message.contains("1 channel(s), 44100-44100 Hz, I16"));
        assert!(message.contains("2 channel(s), 44100-96000 Hz, F32"));
        assert_eq!(format_supported_output_ranges(&[]), "none reported");
    }
}
