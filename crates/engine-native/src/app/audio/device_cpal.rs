//! cpal device stream for native audio: desktop backends and Core Audio on
//! iOS. Android uses OpenSL ES instead (`device_opensles.rs`, ADR 0031),
//! because cpal's Android backend links AAudio, which needs API 26.
//!
//! The stream picks a device config matching the requested mix format and
//! converts the ring's i16 samples to the device sample type in the callback.
//! A device that doesn't play the requested rate is opened at the rate it
//! prefers instead, and the mix follows that rate (`choose_format`).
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
    /// The format to mix at: the requested one when the default output
    /// device plays it, else the requested channels at the rate the device
    /// prefers (its default config's rate, or the nearest it supports), so
    /// a device that can't play the requested rate still plays.
    pub(super) fn choose_format(requested: MixFormat) -> anyhow::Result<MixFormat> {
        let (device, device_label, supported_configs) = default_device_configs()?;
        // Only the default config's rate counts: its channels may differ from
        // the request, and the fallback checks the rate with the requested
        // channels.
        let preferred_rate = device
            .default_output_config()
            .ok()
            .map(|config| config.sample_rate());
        format_for_device(&supported_configs, requested, preferred_rate).ok_or_else(|| {
            audio_startup_error(
                "select requested output format",
                Some(&device_label),
                format!(
                    "requested {} Hz, {} channel(s); supported output ranges: {}",
                    requested.sample_rate,
                    requested.channels,
                    format_supported_output_ranges(&supported_configs)
                ),
            )
        })
    }

    /// Opens the default output device at exactly `mix_format`, as
    /// [`DeviceStream::choose_format`] gave it.
    pub(super) fn open(
        mix_format: MixFormat,
        consumer: ringbuf::HeapCons<i16>,
        diagnostics: Arc<NativeAudioDiagnosticsAtomics>,
    ) -> anyhow::Result<Self> {
        let (device, device_label, supported_configs) = default_device_configs()?;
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

/// The default output device, its label and the configs it supports.
fn default_device_configs(
) -> anyhow::Result<(cpal::Device, String, Vec<SupportedStreamConfigRange>)> {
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
    Ok((device, device_label, supported_configs.collect()))
}

/// The requested format when a config plays it, else [`fallback_format`].
fn format_for_device(
    ranges: &[SupportedStreamConfigRange],
    requested: MixFormat,
    preferred_rate: Option<u32>,
) -> Option<MixFormat> {
    if select_supported_output_config(ranges, requested).is_some() {
        return Some(requested);
    }
    fallback_format(ranges, requested, preferred_rate)
}

/// The requested channels at `preferred_rate` when a config plays it, else
/// at the supported rate nearest the requested one. `None` when no config
/// has the requested channels.
fn fallback_format(
    ranges: &[SupportedStreamConfigRange],
    requested: MixFormat,
    preferred_rate: Option<u32>,
) -> Option<MixFormat> {
    let with_channels = || {
        ranges
            .iter()
            .filter(move |range| range.channels() == requested.channels)
    };
    let preferred =
        preferred_rate.filter(|rate| with_channels().any(|range| range.contains_rate(*rate)));
    let nearest = || {
        with_channels()
            .map(|range| {
                requested
                    .sample_rate
                    .clamp(range.min_sample_rate(), range.max_sample_rate())
            })
            .min_by_key(|rate| rate.abs_diff(requested.sample_rate))
    };
    preferred.or_else(nearest).map(|sample_rate| MixFormat {
        sample_rate,
        channels: requested.channels,
    })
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
    fn a_device_without_the_requested_rate_falls_back_to_the_rate_it_prefers() {
        // A shared-mode device that plays only its own mix rate.
        let ranges = [range(2, 48_000, 48_000, SampleFormat::F32)];
        let requested = MixFormat {
            sample_rate: 44_100,
            channels: 2,
        };
        assert!(select_supported_output_config(&ranges, requested).is_none());

        let chosen = fallback_format(&ranges, requested, Some(48_000))
            .expect("the device's own rate should be chosen");
        assert_eq!(chosen.sample_rate, 48_000);
        assert_eq!(chosen.channels, 2);
        assert!(
            select_supported_output_config(&ranges, chosen).is_some(),
            "the chosen format opens"
        );
    }

    #[test]
    fn the_preferred_rate_counts_when_the_default_config_has_other_channels() {
        // The device prefers 96 kHz in six channels and plays stereo at 32 or 96 kHz.
        let ranges = [
            range(6, 96_000, 96_000, SampleFormat::F32),
            range(2, 32_000, 32_000, SampleFormat::F32),
            range(2, 96_000, 96_000, SampleFormat::F32),
        ];
        let requested = MixFormat {
            sample_rate: 44_100,
            channels: 2,
        };
        let chosen = format_for_device(&ranges, requested, Some(96_000)).unwrap();
        assert_eq!(
            chosen.sample_rate, 96_000,
            "the device's rate, not the nearest"
        );
        assert_eq!(chosen.channels, 2);

        let playable = MixFormat {
            sample_rate: 32_000,
            channels: 2,
        };
        let kept = format_for_device(&ranges, playable, Some(96_000)).unwrap();
        assert_eq!(kept.sample_rate, 32_000, "a rate the device plays is kept");
    }

    #[test]
    fn without_a_usable_preferred_rate_the_nearest_supported_rate_is_chosen() {
        let ranges = [
            range(2, 8_000, 32_000, SampleFormat::I16),
            range(2, 96_000, 192_000, SampleFormat::I16),
            range(1, 44_100, 44_100, SampleFormat::I16),
        ];
        let requested = MixFormat {
            sample_rate: 44_100,
            channels: 2,
        };
        // A preferred rate no stereo range plays is passed over.
        let chosen = fallback_format(&ranges, requested, Some(44_100)).unwrap();
        assert_eq!(
            chosen.sample_rate, 32_000,
            "12.1 kHz away, nearer than 96 kHz"
        );
        assert_eq!(
            fallback_format(&ranges, requested, None)
                .unwrap()
                .sample_rate,
            32_000
        );
        assert!(
            fallback_format(
                &ranges,
                MixFormat {
                    sample_rate: 44_100,
                    channels: 6
                },
                None
            )
            .is_none(),
            "no range has the channels"
        );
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
