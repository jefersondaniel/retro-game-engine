//! cpal device stream for native audio: desktop backends and Core Audio on
//! iOS. Android uses OpenSL ES instead (`device_opensles.rs`, ADR 0031),
//! because cpal's Android backend links AAudio, which needs API 26.
//!
//! The stream opens the requested mix format when the device takes it, else a
//! format the device prefers, and the mix follows whatever opened
//! (`DeviceStream::open`, ADR 0105). A device's own list of formats only
//! orders the attempts: cpal 0.18.1 lists every common rate on Windows and
//! then refuses all but the shared mode's own, so a listed format counts as
//! playable only once its stream is open.
//!
//! The callback converts the ring's i16 samples to the device sample type.
//! Among the configs of one format the stream takes the best sample format by
//! cpal's own ranking (float first, 8-bit near last), as rodio does: ALSA
//! lists 8-bit formats first, and taking the first match played everything at
//! 8 bits.

use std::sync::Arc;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{
    FromSample, OutputCallbackInfo, SampleFormat, SizedSample, Stream, StreamConfig,
    SupportedStreamConfig, SupportedStreamConfigRange, I24, U24,
};

use engine_core::AudioConfig as MixFormat;

use super::super::runtime::MAX_NATIVE_AUDIO_SAMPLE_RATE;
use super::output::{
    audio_startup_error, i16_sample_to_unit_f32, output_ring, record_stream_error, write_output,
    FrameLayout, NativeAudioDiagnosticsAtomics, OpenedStream,
};

pub(super) struct DeviceStream {
    stream: Stream,
}

impl DeviceStream {
    /// Opens and starts the default output device in the first of
    /// [`configs_to_try`] it takes. The mix format given back is the opened
    /// stream's, never one the device only claimed to play.
    pub(super) fn open(
        requested: MixFormat,
        diagnostics: &Arc<NativeAudioDiagnosticsAtomics>,
    ) -> anyhow::Result<OpenedStream<Self>> {
        let device = cpal::default_host()
            .default_output_device()
            .ok_or_else(default_output_device_error)?;
        let device_label = device.to_string();
        // The default config alone is enough to play, so a failed query
        // matters only when there is nothing to try.
        let (supported_configs, query_error) = match device.supported_output_configs() {
            Ok(configs) => (configs.collect(), None),
            Err(error) => (Vec::new(), Some(error)),
        };
        let configs = configs_to_try(
            &supported_configs,
            requested,
            device.default_output_config().ok(),
        );
        if configs.is_empty() {
            return Err(match query_error {
                Some(error) => audio_startup_error(
                    "query supported output configs",
                    Some(&device_label),
                    error.to_string(),
                ),
                None => audio_startup_error(
                    "select requested output format",
                    Some(&device_label),
                    format!(
                        "requested {} Hz, {} channel(s); supported output ranges: {}",
                        requested.sample_rate,
                        requested.channels,
                        format_supported_output_ranges(&supported_configs)
                    ),
                ),
            });
        }
        open_first(&configs, |config| {
            // A refused stream takes its ring's reading end with it, so each
            // attempt gets its own ring, sized for its own format.
            let mix_format = mix_format_on(config, requested);
            let (producer, consumer) = output_ring(mix_format)?;
            let stream = build_stream(
                &device,
                config.sample_format(),
                config.config(),
                FrameLayout::new(config.channels(), mix_format.channels),
                consumer,
                Arc::clone(diagnostics),
            )?;
            stream.play()?;
            Ok(OpenedStream {
                stream: Self { stream },
                mix_format,
                producer,
            })
        })
        .map_err(|refusals| {
            audio_startup_error("open output stream", Some(&device_label), refusals)
        })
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

/// The configs to open the device in, in order, without repeats:
///
/// 1. the requested format, when the device lists it;
/// 2. the requested channels at the rate the device prefers, or the nearest
///    it lists ([`fallback_format`]);
/// 3. the device's default config as it is, whatever its rate, channels and
///    sample format: in shared mode, the one format that always plays.
///
/// A format the device doesn't list is not tried, although some would convert
/// it: cpal's ALSA host opens the nearest rate instead of failing, which would
/// play the game at the wrong pitch.
fn configs_to_try(
    ranges: &[SupportedStreamConfigRange],
    requested: MixFormat,
    default: Option<SupportedStreamConfig>,
) -> Vec<SupportedStreamConfig> {
    let default = default.filter(|config| {
        config.channels() > 0 && (1..=MAX_NATIVE_AUDIO_SAMPLE_RATE).contains(&config.sample_rate())
    });
    // Only the default config's rate counts here: its channels may differ
    // from the request.
    let fallback = fallback_format(
        ranges,
        requested,
        default.map(|config| config.sample_rate()),
    );
    let candidates = [
        select_supported_output_config(ranges, requested),
        fallback.and_then(|format| select_supported_output_config(ranges, format)),
        default,
    ];
    let stream_format = |config: &SupportedStreamConfig| {
        (
            config.channels(),
            config.sample_rate(),
            config.sample_format(),
        )
    };
    let mut configs: Vec<SupportedStreamConfig> = Vec::with_capacity(candidates.len());
    for config in candidates.into_iter().flatten() {
        if !configs
            .iter()
            .any(|earlier| stream_format(earlier) == stream_format(&config))
        {
            configs.push(config);
        }
    }
    configs
}

/// What `open` gives for the first config it doesn't refuse, or every refusal
/// in one line.
fn open_first<S>(
    configs: &[SupportedStreamConfig],
    mut open: impl FnMut(&SupportedStreamConfig) -> anyhow::Result<S>,
) -> Result<S, String> {
    let mut refusals = Vec::new();
    for config in configs {
        match open(config) {
            Ok(opened) => return Ok(opened),
            Err(error) => refusals.push(format!(
                "{} Hz, {} channel(s), {:?}: {error}",
                config.sample_rate(),
                config.channels(),
                config.sample_format()
            )),
        }
    }
    Err(refusals.join("; "))
}

/// The format to mix for a stream opened in `config`: the stream's rate, and
/// the requested channels as far as the device has them. A mono request on a
/// wider device is mixed in stereo, since mono on the first channel alone
/// would play on the left only.
fn mix_format_on(config: &SupportedStreamConfig, requested: MixFormat) -> MixFormat {
    MixFormat {
        sample_rate: config.sample_rate(),
        channels: config.channels().min(requested.channels.max(2)),
    }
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
    layout: FrameLayout,
    consumer: ringbuf::HeapCons<i16>,
    diagnostics: Arc<NativeAudioDiagnosticsAtomics>,
) -> anyhow::Result<Stream> {
    let stream_error_diagnostics = diagnostics.clone();
    let err_fn = move |error| {
        record_stream_error(&stream_error_diagnostics, error);
    };
    match sample_format {
        SampleFormat::I8 => {
            build_stream_typed::<i8, _>(device, config, layout, consumer, diagnostics, err_fn)
        }
        SampleFormat::I16 => {
            build_stream_typed::<i16, _>(device, config, layout, consumer, diagnostics, err_fn)
        }
        SampleFormat::I24 => {
            build_stream_typed::<I24, _>(device, config, layout, consumer, diagnostics, err_fn)
        }
        SampleFormat::I32 => {
            build_stream_typed::<i32, _>(device, config, layout, consumer, diagnostics, err_fn)
        }
        SampleFormat::I64 => {
            build_stream_typed::<i64, _>(device, config, layout, consumer, diagnostics, err_fn)
        }
        SampleFormat::U8 => {
            build_stream_typed::<u8, _>(device, config, layout, consumer, diagnostics, err_fn)
        }
        SampleFormat::U16 => {
            build_stream_typed::<u16, _>(device, config, layout, consumer, diagnostics, err_fn)
        }
        SampleFormat::U24 => {
            build_stream_typed::<U24, _>(device, config, layout, consumer, diagnostics, err_fn)
        }
        SampleFormat::U32 => {
            build_stream_typed::<u32, _>(device, config, layout, consumer, diagnostics, err_fn)
        }
        SampleFormat::U64 => {
            build_stream_typed::<u64, _>(device, config, layout, consumer, diagnostics, err_fn)
        }
        SampleFormat::F32 => {
            build_stream_typed::<f32, _>(device, config, layout, consumer, diagnostics, err_fn)
        }
        SampleFormat::F64 => {
            build_stream_typed::<f64, _>(device, config, layout, consumer, diagnostics, err_fn)
        }
        other => anyhow::bail!("native audio sample format {other:?} is not supported"),
    }
}

fn build_stream_typed<T, E>(
    device: &cpal::Device,
    config: StreamConfig,
    layout: FrameLayout,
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
            write_output(data, layout, &mut consumer, &diagnostics, |sample| {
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

    fn format(sample_rate: u32, channels: u16) -> MixFormat {
        MixFormat {
            sample_rate,
            channels,
        }
    }

    fn config(
        sample_rate: u32,
        channels: u16,
        sample_format: SampleFormat,
    ) -> SupportedStreamConfig {
        SupportedStreamConfig::new(
            channels,
            sample_rate,
            cpal::SupportedBufferSize::Unknown,
            sample_format,
        )
    }

    /// Goes through the opening of a device that lists `ranges` but takes only
    /// what `takes` says, and gives the mix format and the opened config.
    fn open_fake_device(
        ranges: &[SupportedStreamConfigRange],
        default: Option<SupportedStreamConfig>,
        requested: MixFormat,
        takes: impl Fn(&SupportedStreamConfig) -> bool,
    ) -> Result<(MixFormat, SupportedStreamConfig), String> {
        open_first(&configs_to_try(ranges, requested, default), |config| {
            anyhow::ensure!(takes(config), "refused");
            Ok((mix_format_on(config, requested), *config))
        })
    }

    /// The common rates in `channels`, as cpal lists them for any Windows
    /// output device.
    fn common_rates(channels: u16) -> Vec<SupportedStreamConfigRange> {
        [32_000, 44_100, 48_000, 96_000]
            .into_iter()
            .flat_map(|rate| {
                [SampleFormat::I16, SampleFormat::F32]
                    .map(|sample_format| range(channels, rate, rate, sample_format))
            })
            .collect()
    }

    #[test]
    fn a_format_the_device_takes_is_kept() {
        let (mix, opened) = open_fake_device(
            &common_rates(2),
            Some(config(48_000, 2, SampleFormat::F32)),
            format(44_100, 2),
            |_| true,
        )
        .unwrap();
        assert_eq!(mix, format(44_100, 2));
        assert_eq!(opened, config(44_100, 2, SampleFormat::F32));
    }

    #[test]
    fn a_listed_format_the_device_refuses_gives_way_to_the_devices_own() {
        for own_rate in [48_000, 96_000] {
            let (mix, opened) = open_fake_device(
                &common_rates(2),
                Some(config(own_rate, 2, SampleFormat::F32)),
                format(44_100, 2),
                |config| config.sample_rate() == own_rate,
            )
            .unwrap();
            assert_eq!(opened.sample_rate(), own_rate);
            assert_eq!(
                mix,
                format(own_rate, 2),
                "the mix runs at the opened rate, so pitch and speed are right"
            );
        }
    }

    #[test]
    fn the_default_config_opens_even_when_the_list_does_not_have_it() {
        // Another sample format, another rate, and no list at all.
        for (ranges, default) in [
            (common_rates(2), config(48_000, 2, SampleFormat::I24)),
            (common_rates(2), config(192_000, 2, SampleFormat::I32)),
            (Vec::new(), config(48_000, 2, SampleFormat::I16)),
        ] {
            let (mix, opened) =
                open_fake_device(&ranges, Some(default), format(44_100, 2), |config| {
                    *config == default
                })
                .unwrap();
            assert_eq!(opened, default);
            assert_eq!(mix, format(default.sample_rate(), 2));
        }
    }

    #[test]
    fn a_device_with_other_channels_opens_with_its_own() {
        for (requested_channels, device_channels, mix_channels) in
            [(2, 1, 1), (1, 2, 2), (2, 6, 2), (1, 8, 2), (6, 2, 2)]
        {
            let default = config(48_000, device_channels, SampleFormat::F32);
            let (mix, opened) = open_fake_device(
                &common_rates(device_channels),
                Some(default),
                format(44_100, requested_channels),
                |config| *config == default,
            )
            .unwrap();
            assert_eq!(opened, default);
            assert_eq!(
                mix,
                format(48_000, mix_channels),
                "{requested_channels} channel(s) asked of {device_channels}"
            );
        }
    }

    #[test]
    fn a_device_that_refuses_everything_reports_each_attempt_once() {
        let error = open_fake_device(
            &common_rates(2),
            Some(config(48_000, 2, SampleFormat::F32)),
            format(44_100, 2),
            |_| false,
        )
        .unwrap_err();
        assert_eq!(
            error,
            "44100 Hz, 2 channel(s), F32: refused; 48000 Hz, 2 channel(s), F32: refused"
        );
    }

    #[test]
    fn a_default_rate_the_mixer_cannot_run_at_is_passed_over() {
        let default = Some(config(768_000, 2, SampleFormat::F32));
        assert!(configs_to_try(&[], format(44_100, 2), default).is_empty());
        assert_eq!(
            configs_to_try(
                &[range(2, 48_000, 768_000, SampleFormat::F32)],
                format(44_100, 2),
                default
            ),
            [config(48_000, 2, SampleFormat::F32)]
        );
    }

    #[test]
    fn a_device_without_the_requested_rate_falls_back_to_the_rate_it_prefers() {
        // The device lists only its own mix rate.
        let ranges = [range(2, 48_000, 48_000, SampleFormat::F32)];
        assert_eq!(
            configs_to_try(
                &ranges,
                format(44_100, 2),
                Some(config(48_000, 2, SampleFormat::F32))
            ),
            [config(48_000, 2, SampleFormat::F32)]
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
        let default = config(96_000, 6, SampleFormat::F32);
        assert_eq!(
            configs_to_try(&ranges, format(44_100, 2), Some(default)),
            [config(96_000, 2, SampleFormat::F32), default],
            "stereo at the device's rate, not the nearest"
        );
        assert_eq!(
            configs_to_try(&ranges, format(32_000, 2), Some(default))[0],
            config(32_000, 2, SampleFormat::F32),
            "a rate the device lists comes first"
        );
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
