//! Native audio output: the ring between the game thread and the device.
//!
//! The game thread pushes mixed i16 samples into a bounded SPSC ring. The
//! device callback drains that ring (`write_output`), converts to the device
//! sample type, writes silence on underrun, and records bounded diagnostics
//! for smoke verification. The runtime reads the queued length to decide how
//! much to mix each frame. The device stream is cpal on desktop and iOS
//! (`device_cpal.rs`) and OpenSL ES on Android (`device_opensles.rs`, ADR
//! 0031).

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;

use ringbuf::traits::{Consumer, Observer, Producer, Split};
use ringbuf::HeapRb;

use engine_audio::StreamDiagnosticsReader;
use engine_core::AudioConfig as MixFormat;

#[cfg(not(target_os = "android"))]
use super::device_cpal::DeviceStream;
#[cfg(target_os = "android")]
use super::device_opensles::DeviceStream;

const OUTPUT_BUFFER_SECONDS: usize = 1;
const MAX_OUTPUT_RING_SAMPLES: usize = 384_000 * 32 * OUTPUT_BUFFER_SECONDS;

pub(crate) struct NativeAudioOutput {
    stream: Option<DeviceStream>,
    producer: ringbuf::HeapProd<i16>,
    diagnostics: Arc<NativeAudioDiagnosticsAtomics>,
    stream_diagnostics: StreamDiagnosticsReader,
}

impl NativeAudioOutput {
    /// The format the device will play and the mix must use: `requested`
    /// when the device plays it, else the nearest the device prefers.
    pub(crate) fn choose_format(requested: MixFormat) -> anyhow::Result<MixFormat> {
        DeviceStream::choose_format(requested)
    }

    pub(crate) fn new(
        mix_format: MixFormat,
        stream_diagnostics: StreamDiagnosticsReader,
    ) -> anyhow::Result<Self> {
        let capacity = output_ring_capacity_samples(mix_format)?;
        let ring = HeapRb::<i16>::new(capacity.max(1));
        let (producer, consumer) = ring.split();
        let diagnostics = Arc::new(NativeAudioDiagnosticsAtomics::default());
        let stream = DeviceStream::open(mix_format, consumer, diagnostics.clone())?;
        Ok(Self {
            stream: Some(stream),
            producer,
            diagnostics,
            stream_diagnostics,
        })
    }

    #[cfg(test)]
    pub(crate) fn new_for_test(capacity_samples: usize) -> (Self, ringbuf::HeapCons<i16>) {
        let ring = HeapRb::<i16>::new(capacity_samples.max(1));
        let (producer, consumer) = ring.split();
        (
            Self {
                stream: None,
                producer,
                diagnostics: Arc::new(NativeAudioDiagnosticsAtomics::default()),
                stream_diagnostics: StreamDiagnosticsReader::default(),
            },
            consumer,
        )
    }

    /// Stop or restart the device stream while the app is in the background
    /// (Android pause). Failures are reported and otherwise ignored: the game
    /// keeps running and the stream writes silence on underrun.
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    pub(crate) fn set_paused(&self, paused: bool) {
        let Some(stream) = &self.stream else {
            return;
        };
        if let Err(error) = stream.set_paused(paused) {
            eprintln!("native audio output could not change pause state to {paused}: {error}");
        }
    }

    /// Mixed samples still waiting for the device callback. The pump tops
    /// this up to its target each frame.
    pub(crate) fn queued_samples(&self) -> usize {
        self.producer.occupied_len()
    }

    pub(crate) fn push_samples(&mut self, samples: &[i16]) {
        let pushed = self.producer.push_slice(samples);
        if pushed > 0 {
            let audible = samples[..pushed].iter().any(|&sample| sample != 0);
            self.diagnostics.audible.store(audible, Ordering::Relaxed);
        }
        self.diagnostics
            .queued_samples_after_push
            .store(self.producer.occupied_len() as u64, Ordering::Relaxed);
        let dropped = samples.len().saturating_sub(pushed);
        if dropped > 0 {
            self.diagnostics
                .dropped_samples
                .fetch_add(dropped as u64, Ordering::Relaxed);
        }
    }

    pub(crate) fn diagnostics_reader(&self) -> NativeAudioDiagnosticsReader {
        NativeAudioDiagnosticsReader {
            diagnostics: Arc::clone(&self.diagnostics),
            stream_diagnostics: self.stream_diagnostics.clone(),
        }
    }

    #[cfg(test)]
    pub(crate) fn drain_for_test(&self, output: &mut [f32], consumer: &mut ringbuf::HeapCons<i16>) {
        write_output(output, consumer, &self.diagnostics, i16_sample_to_unit_f32);
    }

    #[cfg(test)]
    pub(crate) fn diagnostic_counts_for_test(&self) -> (u64, u64, u64, u64, u64, u64) {
        (
            self.diagnostics.callbacks.load(Ordering::Relaxed),
            self.diagnostics.drained_samples.load(Ordering::Relaxed),
            self.diagnostics.underrun_samples.load(Ordering::Relaxed),
            self.diagnostics.non_zero_samples.load(Ordering::Relaxed),
            self.diagnostics.dropped_samples.load(Ordering::Relaxed),
            self.diagnostics.stream_errors.load(Ordering::Relaxed),
        )
    }
}

pub(super) fn audio_startup_error(
    action: &str,
    device_label: Option<&str>,
    detail: impl Into<String>,
) -> anyhow::Error {
    let detail = detail.into();
    let detail = detail.trim().trim_end_matches('.').to_owned();
    let device = match device_label {
        Some(label) => format!(" for default output device {label:?}"),
        None => String::new(),
    };
    anyhow::anyhow!(
        "native audio failed to {action}{device}: {detail}. {} The native desktop runtime does not fall back to silent audio.",
        audio_startup_hint(&detail)
    )
}

fn audio_startup_hint(detail: &str) -> &'static str {
    let lower = detail.to_ascii_lowercase();
    if lower.contains("permission") || lower.contains("denied") || lower.contains("not permitted") {
        "Check OS audio permissions, audio service access, and container or sandbox device passthrough."
    } else if lower.contains("no default output device")
        || lower.contains("device not available")
        || lower.contains("device unavailable")
        || lower.contains("not available")
    {
        "Configure a working desktop output device before launching a native game."
    } else if lower.contains("requested") && lower.contains("supported output ranges") {
        "Adjust GameConfig audio sample rate or channel count to one of the reported device ranges."
    } else {
        "Check the host audio backend, selected default output device, and requested AudioConfig."
    }
}

fn output_ring_capacity_samples(mix_format: MixFormat) -> anyhow::Result<usize> {
    let samples = (mix_format.sample_rate as usize)
        .checked_mul(mix_format.channels as usize)
        .and_then(|samples| samples.checked_mul(OUTPUT_BUFFER_SECONDS))
        .ok_or_else(|| anyhow::anyhow!("native audio output ring capacity overflowed"))?;
    if samples > MAX_OUTPUT_RING_SAMPLES {
        anyhow::bail!(
            "native audio output ring requires {samples} samples, exceeding maximum {MAX_OUTPUT_RING_SAMPLES}"
        );
    }
    Ok(samples.max(1))
}

/// Fill a device buffer from the ring, converting each sample with
/// `convert`, and count the callback in `diagnostics`.
pub(super) fn write_output<T>(
    output: &mut [T],
    consumer: &mut ringbuf::HeapCons<i16>,
    diagnostics: &NativeAudioDiagnosticsAtomics,
    convert: impl Fn(i16) -> T,
) {
    diagnostics.callbacks.fetch_add(1, Ordering::Relaxed);
    // An empty ring after a silent mix (or before the first one) only
    // replaces silence with silence, which nobody hears: startup and window
    // stalls in a quiet game are not underruns.
    let audible = diagnostics.audible.load(Ordering::Relaxed);
    let mut drained = 0_u64;
    let mut underrun = 0_u64;
    let mut non_zero = 0_u64;
    for sample_out in output {
        let sample = match consumer.try_pop() {
            Some(sample) => {
                drained += 1;
                sample
            }
            None => {
                underrun += 1;
                0
            }
        };
        if sample != 0 {
            non_zero += 1;
        }
        *sample_out = convert(sample);
    }
    diagnostics
        .drained_samples
        .fetch_add(drained, Ordering::Relaxed);
    if audible {
        diagnostics
            .underrun_samples
            .fetch_add(underrun, Ordering::Relaxed);
    }
    diagnostics
        .non_zero_samples
        .fetch_add(non_zero, Ordering::Relaxed);
}

pub(super) fn record_stream_error(
    diagnostics: &NativeAudioDiagnosticsAtomics,
    error: impl std::fmt::Display,
) {
    diagnostics.stream_errors.fetch_add(1, Ordering::Relaxed);
    eprintln!("native audio stream error: {error}");
}

// cpal devices take f32-convertible samples; OpenSL ES takes i16 as is.
#[cfg(any(test, not(target_os = "android")))]
pub(super) fn i16_sample_to_unit_f32(sample: i16) -> f32 {
    if sample < 0 {
        sample as f32 / -(i16::MIN as f32)
    } else {
        sample as f32 / i16::MAX as f32
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)]
pub(crate) struct NativeAudioDiagnostics {
    pub(crate) callbacks: u64,
    pub(crate) drained_samples: u64,
    pub(crate) underrun_samples: u64,
    pub(crate) non_zero_samples: u64,
    pub(crate) dropped_samples: u64,
    pub(crate) stream_errors: u64,
    /// Samples queued for the device right after the latest push: the output
    /// latency the pump keeps (its target fill level), in samples.
    pub(crate) queued_samples_after_push: u64,
}

#[derive(Clone)]
pub(crate) struct NativeAudioDiagnosticsReader {
    diagnostics: Arc<NativeAudioDiagnosticsAtomics>,
    stream_diagnostics: StreamDiagnosticsReader,
}

impl NativeAudioDiagnosticsReader {
    pub(crate) fn snapshot(&self) -> NativeAudioDiagnostics {
        let mut snapshot = self.diagnostics.snapshot();
        snapshot.stream_errors = snapshot
            .stream_errors
            .saturating_add(self.stream_diagnostics.snapshot().stream_errors);
        snapshot
    }
}

#[derive(Default)]
pub(super) struct NativeAudioDiagnosticsAtomics {
    callbacks: AtomicU64,
    drained_samples: AtomicU64,
    underrun_samples: AtomicU64,
    non_zero_samples: AtomicU64,
    dropped_samples: AtomicU64,
    stream_errors: AtomicU64,
    queued_samples_after_push: AtomicU64,
    /// Whether the latest push held any sound; underruns count only then.
    audible: AtomicBool,
}

impl NativeAudioDiagnosticsAtomics {
    fn snapshot(&self) -> NativeAudioDiagnostics {
        NativeAudioDiagnostics {
            callbacks: self.callbacks.load(Ordering::Relaxed),
            drained_samples: self.drained_samples.load(Ordering::Relaxed),
            underrun_samples: self.underrun_samples.load(Ordering::Relaxed),
            non_zero_samples: self.non_zero_samples.load(Ordering::Relaxed),
            dropped_samples: self.dropped_samples.load(Ordering::Relaxed),
            stream_errors: self.stream_errors.load(Ordering::Relaxed),
            queued_samples_after_push: self.queued_samples_after_push.load(Ordering::Relaxed),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn audio_startup_errors_are_actionable_and_strict() {
        let permission_error = audio_startup_error(
            "query supported output configs",
            Some("PipeWire"),
            "Permission denied",
        )
        .to_string();
        assert!(permission_error.contains("query supported output configs"));
        assert!(permission_error.contains("PipeWire"));
        assert!(permission_error.contains("OS audio permissions"));
        assert!(permission_error.contains("does not fall back to silent audio"));

        let format_error = audio_startup_error(
            "select requested output format",
            Some("Device"),
            "requested 48000 Hz, 2 channel(s); supported output ranges: none reported",
        )
        .to_string();
        assert!(format_error.contains("Adjust GameConfig audio sample rate"));
        assert!(format_error.contains("does not fall back to silent audio"));
    }

    #[test]
    fn output_ring_capacity_is_checked_before_allocation() {
        assert_eq!(
            output_ring_capacity_samples(MixFormat {
                sample_rate: 48_000,
                channels: 2,
            })
            .expect("default mix format should fit"),
            96_000
        );

        assert_eq!(
            output_ring_capacity_samples(MixFormat {
                sample_rate: 384_000,
                channels: 32,
            })
            .expect("maximum native mix format should fit"),
            MAX_OUTPUT_RING_SAMPLES
        );

        let error = output_ring_capacity_samples(MixFormat {
            sample_rate: 384_001,
            channels: 32,
        })
        .expect_err("oversized ring should fail before allocation");
        assert!(error.to_string().contains("output ring"));
        assert!(error.to_string().contains("maximum"));
    }

    #[test]
    fn fake_callback_drains_non_zero_samples_and_reports_underrun() {
        let (mut output, mut consumer) = NativeAudioOutput::new_for_test(8);
        output.push_samples(&[i16::MAX / 2, 0, -(i16::MAX / 2), i16::MAX / 4]);

        let mut callback_output = [0.0_f32; 6];
        output.drain_for_test(&mut callback_output, &mut consumer);

        assert!(callback_output[0] > 0.49);
        assert_eq!(callback_output[1], 0.0);
        assert!(callback_output[2] < -0.49);
        assert_eq!(callback_output[4], 0.0);
        assert_eq!(callback_output[5], 0.0);
        assert_eq!(output.diagnostic_counts_for_test(), (1, 4, 2, 3, 0, 0));
    }

    #[test]
    fn running_dry_counts_as_underrun_only_after_audible_mixes() {
        let (mut output, mut consumer) = NativeAudioOutput::new_for_test(8);
        let mut callback_output = [0.0_f32; 4];

        // Before the first mix, and after a silent one: inaudible.
        output.drain_for_test(&mut callback_output, &mut consumer);
        output.push_samples(&[0, 0]);
        output.drain_for_test(&mut callback_output, &mut consumer);
        assert_eq!(output.diagnostic_counts_for_test(), (2, 2, 0, 0, 0, 0));

        // After a mix with sound, the gap is heard and counted.
        output.push_samples(&[1, 2]);
        output.drain_for_test(&mut callback_output, &mut consumer);
        assert_eq!(output.diagnostic_counts_for_test(), (3, 4, 2, 2, 0, 0));
    }

    #[test]
    fn callback_sample_conversion_stays_in_unit_range() {
        assert_eq!(i16_sample_to_unit_f32(i16::MIN), -1.0);
        assert_eq!(i16_sample_to_unit_f32(0), 0.0);
        assert_eq!(i16_sample_to_unit_f32(i16::MAX), 1.0);

        let (mut output, mut consumer) = NativeAudioOutput::new_for_test(2);
        output.push_samples(&[i16::MIN, i16::MAX]);

        let mut callback_output = [0.0_f32; 2];
        output.drain_for_test(&mut callback_output, &mut consumer);

        assert_eq!(callback_output, [-1.0, 1.0]);
    }

    #[test]
    fn fake_output_counts_dropped_samples_when_ring_is_full() {
        let (mut output, _consumer) = NativeAudioOutput::new_for_test(2);
        output.push_samples(&[1, 2, 3, 4]);

        assert_eq!(output.diagnostic_counts_for_test().4, 2);
        assert_eq!(output.diagnostic_counts_for_test().5, 0);
    }

    #[test]
    fn stream_errors_are_counted_for_audio_smoke_diagnostics() {
        let diagnostics = NativeAudioDiagnosticsAtomics::default();

        record_stream_error(&diagnostics, "simulated stream failure");
        record_stream_error(&diagnostics, "simulated stream failure");

        assert_eq!(diagnostics.stream_errors.load(Ordering::Relaxed), 2);
    }
}

#[cfg(test)]
mod shared_diagnostics_tests {
    use super::*;
    use engine_audio::SoftwareAudioBackend;
    use engine_core::{
        AudioBackend, BackendInstall, PlayParams, SoundPayload, StreamedAudioSource,
    };

    #[test]
    fn output_reader_aggregates_device_and_decoder_failures() {
        let mut backend = SoftwareAudioBackend::new(MixFormat {
            sample_rate: 48_000,
            channels: 2,
        })
        .unwrap();
        let device = Arc::new(NativeAudioDiagnosticsAtomics::default());
        device.stream_errors.store(1, Ordering::Relaxed);
        let reader = NativeAudioDiagnosticsReader {
            diagnostics: device,
            stream_diagnostics: backend.stream_diagnostics_reader(),
        };
        let BackendInstall::Ready(sound) = backend
            .install_sound(
                1,
                &SoundPayload::Streamed {
                    source: StreamedAudioSource::Bytes(Arc::from([0_u8; 4])),
                    mime: "audio/mpeg",
                },
            )
            .unwrap()
        else {
            panic!("stream source installs before decode");
        };
        backend.play(sound, &PlayParams::default()).unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
        while reader.snapshot().stream_errors < 2 {
            assert!(
                std::time::Instant::now() < deadline,
                "decoder error was not aggregated"
            );
            std::thread::yield_now();
        }
        assert_eq!(reader.snapshot().stream_errors, 2);
    }
}
