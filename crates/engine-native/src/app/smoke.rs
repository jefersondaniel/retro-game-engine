//! Private automated native smoke capture helpers.
//!
//! These helpers are feature-gated so examples and game-facing APIs do not grow
//! desktop-only test hooks. They run the same runtime as `engine::run!`, capture
//! a warm frame as the window shows it (through `glReadPixels` on OpenGL, from
//! the presented picture on the CPU renderer), in top-left image row order,
//! and then exit the event loop.

use std::path::Path;
use std::thread;
use std::time::Duration;

use engine_core::{
    decode_sound_data, AudioBackend, AudioConfig, BackendInstall, BackendPlay, BackendSoundId,
    DecodedPcm, Game, PlayParams, RenderStats, SoundPayload, UVec2,
};

use super::audio::{NativeAudioDiagnostics, NativeAudioOutput};
use super::runtime::{self, RuntimeAudioMode, RuntimeOptions};
use engine_audio::SoftwareAudioBackend;

#[derive(Debug, Clone, Copy)]
pub struct SmokeOptions {
    pub capture_frame: u64,
    pub max_frames: u64,
}

impl Default for SmokeOptions {
    fn default() -> Self {
        Self {
            capture_frame: 2,
            max_frames: 3,
        }
    }
}

#[derive(Debug)]
pub struct Capture {
    pub frame: u64,
    pub size: UVec2,
    pub pixels_rgba8: Vec<u8>,
    pub stats: CaptureStats,
}

impl Capture {
    pub fn pixel_summary(&self) -> PixelSummary {
        PixelSummary::from_rgba8(&self.pixels_rgba8)
    }

    pub fn validate_rgba8_len(&self) -> anyhow::Result<usize> {
        let expected_len = capture_rgba8_len(self.size)?;
        if self.pixels_rgba8.len() != expected_len {
            anyhow::bail!(
                "native capture byte length mismatch: got {}, expected {}",
                self.pixels_rgba8.len(),
                expected_len
            );
        }
        Ok(expected_len)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PixelSummary {
    pub pixels: usize,
    pub non_blank_pixels: usize,
    pub min_rgb: [u8; 3],
    pub max_rgb: [u8; 3],
    pub average_rgb: [u8; 3],
}

impl PixelSummary {
    pub fn from_rgba8(rgba: &[u8]) -> Self {
        let mut pixels = 0_usize;
        let mut non_blank_pixels = 0_usize;
        let mut min_rgb = [u8::MAX; 3];
        let mut max_rgb = [u8::MIN; 3];
        let mut totals = [0_u64; 3];
        for pixel in rgba.chunks_exact(4) {
            pixels += 1;
            if pixel[0] > 8 || pixel[1] > 8 || pixel[2] > 8 {
                non_blank_pixels += 1;
            }
            for channel in 0..3 {
                min_rgb[channel] = min_rgb[channel].min(pixel[channel]);
                max_rgb[channel] = max_rgb[channel].max(pixel[channel]);
                totals[channel] += pixel[channel] as u64;
            }
        }
        if pixels == 0 {
            return Self::default();
        }
        Self {
            pixels,
            non_blank_pixels,
            min_rgb,
            max_rgb,
            average_rgb: [
                (totals[0] / pixels as u64) as u8,
                (totals[1] / pixels as u64) as u8,
                (totals[2] / pixels as u64) as u8,
            ],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CaptureStats {
    pub render: RenderStats,
    pub gl: GlCaptureStats,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct GlCaptureStats {
    pub draw_calls: u32,
    pub render_batches: u32,
    pub texture_uploads: u32,
    pub texture_upload_bytes: u64,
    pub buffer_data_calls: u32,
    pub buffer_data_bytes: u64,
    pub texture_binds: u32,
    pub sampler_changes: u32,
    pub state_commands: u32,
    pub effective_state_changes: u32,
    pub attribute_pointer_applications: u32,
}

/// Whether the window of this run is drawn by the CPU renderer
/// (`--renderer software`, or a fallback from OpenGL), once it has opened.
///
/// A smoke example checks the picture on either renderer. What it checks of
/// the work behind the picture differs: draw calls and batches are what the
/// OpenGL renderer submitted, and the CPU renderer has neither. It reports as
/// draw calls the quads and meshes it drew again this frame, which on a
/// still scene is none, and it leaves out of its quad count the ones off the
/// screen, which it reports as culled.
pub fn draws_on_the_cpu() -> bool {
    super::graphics::draws_on_the_cpu()
}

pub fn run_capture<G: Game>(options: SmokeOptions) -> anyhow::Result<Capture> {
    run_capture_with_predicate::<G>(options, None)
}

/// Capture the first ready frame at or after `capture_frame`, then exit.
///
/// The predicate sees submitted render statistics without reading pixels on
/// rejected frames. `max_frames` still bounds the run if readiness never arrives.
pub fn run_capture_when<G: Game>(
    options: SmokeOptions,
    ready: fn(RenderStats) -> bool,
) -> anyhow::Result<Capture> {
    run_capture_with_predicate::<G>(options, Some(ready))
}

fn run_capture_with_predicate<G: Game>(
    options: SmokeOptions,
    capture_ready: Option<fn(RenderStats) -> bool>,
) -> anyhow::Result<Capture> {
    if options.max_frames == 0 {
        anyhow::bail!("native smoke max_frames must be non-zero");
    }
    if options.capture_frame >= options.max_frames {
        anyhow::bail!(
            "native smoke capture_frame {} must be before max_frames {}",
            options.capture_frame,
            options.max_frames
        );
    }
    let capture = runtime::run_with_options::<G>(RuntimeOptions {
        capture_frame: Some(options.capture_frame),
        capture_ready,
        max_frames: Some(options.max_frames),
        audio_mode: RuntimeAudioMode::SilentForVisualSmoke,
    })?
    .ok_or_else(|| anyhow::anyhow!("native smoke capture frame was not produced"))?;
    Ok(Capture {
        frame: capture.frame,
        size: capture.size,
        pixels_rgba8: capture.pixels_rgba8,
        stats: CaptureStats {
            render: capture.render_stats,
            gl: GlCaptureStats {
                draw_calls: capture.diagnostics.draw_calls,
                render_batches: capture.diagnostics.render_batches,
                texture_uploads: capture.diagnostics.texture_uploads,
                texture_upload_bytes: capture.diagnostics.texture_upload_bytes,
                buffer_data_calls: capture.diagnostics.buffer_data_calls,
                buffer_data_bytes: capture.diagnostics.buffer_data_bytes,
                texture_binds: capture.diagnostics.texture_binds,
                sampler_changes: capture.diagnostics.sampler_changes,
                state_commands: capture.diagnostics.state_commands,
                effective_state_changes: capture.diagnostics.effective_state_changes,
                attribute_pointer_applications: capture.diagnostics.attribute_pointer_applications,
            },
        },
    })
}

pub fn write_capture_ppm(path: impl AsRef<Path>, capture: &Capture) -> anyhow::Result<()> {
    let path = path.as_ref();
    capture.validate_rgba8_len().map_err(|error| {
        anyhow::anyhow!("native capture invalid before writing {path:?}: {error}")
    })?;
    let rgb_len = capture_rgb8_len(capture.size)?;

    let mut bytes = format!("P6\n{} {}\n255\n", capture.size.x, capture.size.y).into_bytes();
    bytes.reserve(rgb_len);
    for pixel in capture.pixels_rgba8.chunks_exact(4) {
        bytes.extend_from_slice(&pixel[..3]);
    }
    std::fs::write(path, bytes)
        .map_err(|error| anyhow::anyhow!("failed to write native capture {path:?}: {error}"))
}

fn capture_rgba8_len(size: UVec2) -> anyhow::Result<usize> {
    checked_capture_byte_len(size, 4, "RGBA8")
}

fn capture_rgb8_len(size: UVec2) -> anyhow::Result<usize> {
    checked_capture_byte_len(size, 3, "RGB8")
}

fn checked_capture_byte_len(
    size: UVec2,
    bytes_per_pixel: usize,
    label: &str,
) -> anyhow::Result<usize> {
    (size.x as usize)
        .checked_mul(size.y as usize)
        .and_then(|pixels| pixels.checked_mul(bytes_per_pixel))
        .ok_or_else(|| {
            anyhow::anyhow!(
                "native {label} capture byte length overflowed for {}x{}",
                size.x,
                size.y
            )
        })
}

#[derive(Debug, Clone, Copy)]
pub struct AudioSmokeOptions {
    pub sample_rate: u32,
    pub channels: u16,
    pub frames_per_fill: usize,
    pub max_fills: u32,
    pub sleep_per_fill: Duration,
}

impl Default for AudioSmokeOptions {
    fn default() -> Self {
        Self {
            sample_rate: 48_000,
            channels: 2,
            frames_per_fill: 1024,
            max_fills: 120,
            sleep_per_fill: Duration::from_millis(8),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AudioSmokeOutcome {
    Device(AudioSmokeReport),
    Unavailable { reason: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudioSmokeReport {
    pub fills: u32,
    pub diagnostics: AudioSmokeDiagnostics,
    pub routes: AudioSmokeRoutes,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct AudioSmokeRoutes {
    pub generated_pcm: bool,
    pub resident_wav: bool,
    pub encoded_ogg: bool,
    pub streamed_mp3: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct AudioSmokeDiagnostics {
    pub callbacks: u64,
    pub drained_samples: u64,
    pub underrun_samples: u64,
    pub non_zero_samples: u64,
    pub dropped_samples: u64,
    pub stream_errors: u64,
    /// Output ring fill right after the latest push: the latency the pump
    /// keeps, in samples.
    pub queued_samples_after_push: u64,
}

pub fn run_audio_probe(options: AudioSmokeOptions) -> anyhow::Result<AudioSmokeOutcome> {
    if options.sample_rate == 0 {
        anyhow::bail!("native audio smoke sample_rate must be non-zero");
    }
    if options.channels == 0 {
        anyhow::bail!("native audio smoke channel count must be non-zero");
    }
    if options.frames_per_fill == 0 {
        anyhow::bail!("native audio smoke frames_per_fill must be non-zero");
    }
    if options.max_fills == 0 {
        anyhow::bail!("native audio smoke max_fills must be non-zero");
    }

    let config = AudioConfig {
        sample_rate: options.sample_rate,
        channels: options.channels,
    };
    let mut backend = SoftwareAudioBackend::new(config)?;
    let mut output = match NativeAudioOutput::new(config, backend.stream_diagnostics_reader()) {
        Ok(output) => output,
        Err(error) => {
            if let Some(reason) = audio_backend_startup_unavailable_reason(&error) {
                return Ok(AudioSmokeOutcome::Unavailable { reason });
            }
            return Err(error.context("native audio smoke backend startup failed"));
        }
    };
    let diagnostics_reader = output.diagnostics_reader();
    let routes =
        install_and_start_audio_smoke_routes(&mut backend, config, options.sleep_per_fill)?;

    let samples_per_fill = options.frames_per_fill * options.channels as usize;
    let mut mix_buffer = vec![0; samples_per_fill];
    for fill in 1..=options.max_fills {
        backend.fill(&mut mix_buffer);
        output.push_samples(&mix_buffer);
        thread::sleep(options.sleep_per_fill);
        let diagnostics = audio_smoke_diagnostics(diagnostics_reader.snapshot());
        if let Some(failure) = audio_smoke_failure(&diagnostics) {
            anyhow::bail!("{failure}");
        }
        if audio_smoke_device_proven(&diagnostics) {
            return Ok(AudioSmokeOutcome::Device(AudioSmokeReport {
                fills: fill,
                diagnostics,
                routes,
            }));
        }
    }

    let diagnostics = audio_smoke_diagnostics(diagnostics_reader.snapshot());
    anyhow::bail!(
        "native audio smoke did not observe non-zero samples in the output callback after {} fills: callbacks={}, drained_samples={}, non_zero_samples={}, underrun_samples={}, dropped_samples={}, stream_errors={}",
        options.max_fills,
        diagnostics.callbacks,
        diagnostics.drained_samples,
        diagnostics.non_zero_samples,
        diagnostics.underrun_samples,
        diagnostics.dropped_samples,
        diagnostics.stream_errors
    );
}

fn audio_backend_startup_unavailable_reason(error: &anyhow::Error) -> Option<String> {
    let reason = error.to_string();
    let output_startup_prefixes = [
        "native audio failed to find default output device",
        "native audio failed to query supported output configs",
        "native audio failed to select requested output format",
        "native audio failed to build output stream",
        "native audio failed to start output stream",
    ];
    if output_startup_prefixes
        .iter()
        .any(|prefix| reason.starts_with(prefix))
    {
        Some(reason)
    } else {
        None
    }
}

fn generated_tone(config: AudioConfig) -> anyhow::Result<DecodedPcm> {
    let frames = (config.sample_rate / 2).max(1) as usize;
    let channels = config.channels as usize;
    let half_period = (config.sample_rate / 880).max(1) as usize;
    let mut samples = Vec::with_capacity(frames * channels);
    for frame in 0..frames {
        let sample = if (frame / half_period) % 2 == 0 {
            i16::MAX / 4
        } else {
            -(i16::MAX / 4)
        };
        for _ in 0..channels {
            samples.push(sample);
        }
    }
    DecodedPcm::new(config.sample_rate, config.channels, samples)
}

fn install_and_start_audio_smoke_routes(
    backend: &mut SoftwareAudioBackend,
    config: AudioConfig,
    poll_sleep: Duration,
) -> anyhow::Result<AudioSmokeRoutes> {
    let generated_pcm = install_ready_sound(
        backend,
        1,
        &SoundPayload::Pcm(generated_tone(config)?),
        "generated PCM tone",
        poll_sleep,
    )?;
    let resident_wav_payload = decode_sound_data(
        "examples/assets/audio-formats/kenney-sfx-coin.wav",
        include_bytes!("../../../../examples/assets/audio-formats/kenney-sfx-coin.wav").to_vec(),
    )?
    .payload;
    let resident_wav = install_ready_sound(
        backend,
        2,
        &resident_wav_payload,
        "resident WAV fixture",
        poll_sleep,
    )?;
    let encoded_ogg_payload = decode_sound_data(
        "examples/assets/kenney-new-platformer-pack/sounds/sfx_jump.ogg",
        include_bytes!(
            "../../../../examples/assets/kenney-new-platformer-pack/sounds/sfx_jump.ogg"
        )
        .to_vec(),
    )?
    .payload;
    let encoded_ogg = install_ready_sound(
        backend,
        3,
        &encoded_ogg_payload,
        "encoded OGG fixture",
        poll_sleep,
    )?;
    let streamed_mp3_payload = decode_sound_data(
        "examples/assets/komiku-poupi-adventures/adventure.mp3",
        include_bytes!("../../../../examples/assets/komiku-poupi-adventures/adventure.mp3")
            .to_vec(),
    )?
    .payload;
    let streamed_mp3 = install_ready_sound(
        backend,
        4,
        &streamed_mp3_payload,
        "streamed MP3 fixture",
        poll_sleep,
    )?;

    start_smoke_playback(backend, generated_pcm, "generated PCM tone")?;
    start_smoke_playback(backend, resident_wav, "resident WAV fixture")?;
    start_smoke_playback(backend, encoded_ogg, "encoded OGG fixture")?;
    start_smoke_playback(backend, streamed_mp3, "streamed MP3 fixture")?;

    Ok(AudioSmokeRoutes {
        generated_pcm: true,
        resident_wav: true,
        encoded_ogg: true,
        streamed_mp3: true,
    })
}

fn install_ready_sound(
    backend: &mut SoftwareAudioBackend,
    sound_id: u64,
    payload: &SoundPayload,
    label: &str,
    poll_sleep: Duration,
) -> anyhow::Result<BackendSoundId> {
    match backend.install_sound(sound_id, payload)? {
        BackendInstall::Ready(sound) => Ok(sound),
        BackendInstall::Deferred => {
            anyhow::bail!("native audio smoke found the decode queue full for {label}")
        }
        BackendInstall::Pending => {
            const MAX_POLLS: usize = 200;
            for _ in 0..MAX_POLLS {
                for (completed_id, completed) in backend.poll_installs() {
                    if completed_id != sound_id {
                        continue;
                    }
                    return completed.map_err(|error| {
                        anyhow::anyhow!("native audio smoke failed to install {label}: {error}")
                    });
                }
                thread::sleep(poll_sleep);
            }
            anyhow::bail!("native audio smoke timed out installing {label}");
        }
    }
}

fn start_smoke_playback(
    backend: &mut SoftwareAudioBackend,
    sound: BackendSoundId,
    label: &str,
) -> anyhow::Result<()> {
    let BackendPlay::Started(_playback_id) = backend.play(sound, &PlayParams::default())? else {
        anyhow::bail!("native audio smoke playback was suppressed for {label}");
    };
    Ok(())
}

fn audio_smoke_diagnostics(diagnostics: NativeAudioDiagnostics) -> AudioSmokeDiagnostics {
    AudioSmokeDiagnostics {
        callbacks: diagnostics.callbacks,
        drained_samples: diagnostics.drained_samples,
        underrun_samples: diagnostics.underrun_samples,
        non_zero_samples: diagnostics.non_zero_samples,
        dropped_samples: diagnostics.dropped_samples,
        stream_errors: diagnostics.stream_errors,
        queued_samples_after_push: diagnostics.queued_samples_after_push,
    }
}

fn audio_smoke_failure(diagnostics: &AudioSmokeDiagnostics) -> Option<String> {
    if diagnostics.stream_errors > 0 {
        return Some(format!(
            "native audio smoke observed {} runtime audio stream error(s)",
            diagnostics.stream_errors
        ));
    }
    if diagnostics.dropped_samples > 0 {
        return Some(format!(
            "native audio smoke dropped {} sample(s) before proving real-device output",
            diagnostics.dropped_samples
        ));
    }
    None
}

fn audio_smoke_device_proven(diagnostics: &AudioSmokeDiagnostics) -> bool {
    diagnostics.callbacks > 0
        && diagnostics.drained_samples > 0
        && diagnostics.non_zero_samples > 0
        && diagnostics.dropped_samples == 0
        && diagnostics.stream_errors == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capture_byte_lengths_are_checked() {
        assert_eq!(capture_rgba8_len(UVec2::new(320, 180)).unwrap(), 230_400);
        assert_eq!(capture_rgb8_len(UVec2::new(320, 180)).unwrap(), 172_800);

        let error = capture_rgba8_len(UVec2::new(u32::MAX, u32::MAX))
            .expect_err("oversized capture dimensions should overflow");
        assert!(error.to_string().contains("overflowed"));
    }

    #[test]
    fn capture_validates_exact_rgba8_length() {
        let mut capture = Capture {
            frame: 0,
            size: UVec2::new(2, 2),
            pixels_rgba8: vec![0; 16],
            stats: CaptureStats {
                render: RenderStats::default(),
                gl: GlCaptureStats::default(),
            },
        };
        assert_eq!(capture.validate_rgba8_len().unwrap(), 16);

        capture.pixels_rgba8.pop();
        let error = capture
            .validate_rgba8_len()
            .expect_err("short capture buffer should fail validation");
        assert!(error.to_string().contains("byte length mismatch"));
    }

    #[test]
    fn audio_backend_startup_classification_only_marks_device_output_unavailable() {
        for action in [
            "find default output device",
            "query supported output configs",
            "select requested output format",
            "build output stream",
            "start output stream",
        ] {
            let output_error = anyhow::anyhow!(
                "native audio failed to {action} for default output device \
                 \"Default Audio Device\": Permission denied. Check OS audio permissions."
            );
            let reason = audio_backend_startup_unavailable_reason(&output_error)
                .expect("output-device errors should be reported as unavailable");
            assert!(reason.contains(action));
        }

        let worker_error =
            anyhow::anyhow!("native audio decode worker failed to start: resource exhausted");
        assert!(
            audio_backend_startup_unavailable_reason(&worker_error).is_none(),
            "internal backend startup errors must fail the smoke instead of becoming unavailable"
        );

        let ring_error = anyhow::anyhow!(
            "native audio output ring requires 12288001 samples, exceeding maximum 12288000"
        );
        assert!(
            audio_backend_startup_unavailable_reason(&ring_error).is_none(),
            "configuration/allocation guard errors are implementation failures, not device unavailability"
        );
    }

    #[test]
    fn audio_smoke_success_requires_clean_callback_output() {
        let clean = AudioSmokeDiagnostics {
            callbacks: 1,
            drained_samples: 128,
            non_zero_samples: 64,
            ..AudioSmokeDiagnostics::default()
        };
        assert!(audio_smoke_device_proven(&clean));
        assert!(audio_smoke_failure(&clean).is_none());

        let dropped = AudioSmokeDiagnostics {
            dropped_samples: 1,
            ..clean
        };
        assert!(!audio_smoke_device_proven(&dropped));
        assert!(audio_smoke_failure(&dropped)
            .expect("dropped output samples should fail smoke")
            .contains("dropped 1 sample"));

        let stream_error = AudioSmokeDiagnostics {
            stream_errors: 2,
            ..clean
        };
        assert!(!audio_smoke_device_proven(&stream_error));
        assert!(audio_smoke_failure(&stream_error)
            .expect("stream errors should fail smoke")
            .contains("2 runtime audio stream error"));
    }
}
