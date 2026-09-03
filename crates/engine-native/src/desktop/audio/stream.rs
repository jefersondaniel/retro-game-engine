//! Memory-bounded streamed MP3 playback for native desktop audio.
//!
//! Streamed sounds retain compressed bytes, not decoded PCM. Each active
//! streamed playback owns a bounded decoder worker that feeds source-rate PCM
//! chunks to the game thread. The game thread performs lightweight resampling
//! and mixing into the native output buffer; the cpal callback only drains the
//! final output ring.

use std::io::Cursor;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender, TryRecvError};
use std::sync::Arc;
use std::thread::{Builder as ThreadBuilder, JoinHandle};

use engine_core::{BackendSoundId, PlayParams};
use symphonia::core::audio::GenericAudioBufferRef;
use symphonia::core::codecs::audio::AudioDecoderOptions;
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::FormatOptions;
use symphonia::core::formats::TrackType;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;

use super::super::diagnostics::join_worker_with_warning;
use super::mixer::{mix_sample, remix_sample, stereo_gains, MixFormat};
use super::output::NativeAudioDiagnosticsRecorder;

const STREAM_CHANNEL_CAPACITY: usize = 4;
const COMPACT_THRESHOLD_FRAMES: usize = 4096;

pub(super) struct StreamedSound {
    bytes: Arc<[u8]>,
    diagnostics: NativeAudioDiagnosticsRecorder,
}

impl StreamedSound {
    pub(super) fn mp3(bytes: Arc<[u8]>, diagnostics: NativeAudioDiagnosticsRecorder) -> Self {
        Self { bytes, diagnostics }
    }

    #[cfg(test)]
    pub(super) fn shares_bytes_with(&self, bytes: &Arc<[u8]>) -> bool {
        Arc::ptr_eq(&self.bytes, bytes)
    }

    pub(super) fn play(
        &self,
        sound_id: BackendSoundId,
        params: PlayParams,
    ) -> anyhow::Result<StreamedPlayback> {
        StreamedPlayback::new(
            sound_id,
            self.bytes.clone(),
            params,
            self.diagnostics.clone(),
        )
    }
}

pub(super) struct StreamedPlayback {
    pub(super) sound_id: BackendSoundId,
    pub(super) params: PlayParams,
    pub(super) paused: bool,
    loop_flag: Arc<AtomicBool>,
    receiver: Receiver<StreamMessage>,
    worker: Option<JoinHandle<()>>,
    source_sample_rate: Option<u32>,
    source_channels: Option<u16>,
    source_samples: Vec<i16>,
    position_frames: f64,
    ended: bool,
    failed: Option<String>,
}

impl StreamedPlayback {
    fn new(
        sound_id: BackendSoundId,
        bytes: Arc<[u8]>,
        params: PlayParams,
        diagnostics: NativeAudioDiagnosticsRecorder,
    ) -> anyhow::Result<Self> {
        let loop_flag = Arc::new(AtomicBool::new(params.looping));
        let (sender, receiver) = mpsc::sync_channel(STREAM_CHANNEL_CAPACITY);
        let worker_loop_flag = loop_flag.clone();
        let worker = ThreadBuilder::new()
            .name("engine-native-audio-mp3-stream-worker".to_owned())
            .spawn(move || {
                run_mp3_stream_worker(bytes, worker_loop_flag, sender, diagnostics);
            })
            .map_err(|error| {
                anyhow::anyhow!("native streamed MP3 worker failed to start: {error}")
            })?;
        Ok(Self {
            sound_id,
            params,
            paused: false,
            loop_flag,
            receiver,
            worker: Some(worker),
            source_sample_rate: None,
            source_channels: None,
            source_samples: Vec::new(),
            position_frames: 0.0,
            ended: false,
            failed: None,
        })
    }

    #[cfg(test)]
    fn new_for_test(sound_id: BackendSoundId, params: PlayParams) -> Self {
        let (_sender, receiver) = mpsc::sync_channel(STREAM_CHANNEL_CAPACITY);
        Self {
            sound_id,
            params,
            paused: false,
            loop_flag: Arc::new(AtomicBool::new(params.looping)),
            receiver,
            worker: None,
            source_sample_rate: None,
            source_channels: None,
            source_samples: Vec::new(),
            position_frames: 0.0,
            ended: false,
            failed: None,
        }
    }

    pub(super) fn set_params(&mut self, params: PlayParams) {
        self.params = params;
        self.loop_flag.store(params.looping, Ordering::Relaxed);
    }

    pub(super) fn mix_into(&mut self, output: &mut [i16], mix_format: MixFormat) -> bool {
        self.drain_available_chunks();
        if self.failed.is_some() {
            return true;
        }

        let Some(source_sample_rate) = self.source_sample_rate else {
            return self.ended;
        };
        let Some(source_channels) = self.source_channels else {
            return self.ended;
        };
        let output_channels = mix_format.channels as usize;
        if output_channels == 0 || source_channels == 0 {
            return true;
        }
        let source_step = (source_sample_rate as f64 / mix_format.sample_rate as f64)
            * self.params.pitch.max(0.0) as f64;
        if source_step == 0.0 {
            return false;
        }
        let (left_gain, right_gain) = stereo_gains(self.params);
        let mut finished = false;

        for frame in output.chunks_mut(output_channels) {
            let available_frames = self.available_frames();
            if available_frames == 0 {
                if self.ended {
                    finished = true;
                }
                break;
            }
            let source_frame = self.position_frames.floor() as usize;
            if source_frame >= available_frames {
                self.compact_consumed_frames(source_channels as usize);
                self.drain_available_chunks();
                if self.available_frames() == 0 {
                    if self.ended {
                        finished = true;
                    }
                    break;
                }
            }
            let source_frame = self.position_frames.floor() as usize;
            if source_frame >= self.available_frames() {
                break;
            }

            for (channel, sample_out) in frame.iter_mut().enumerate() {
                let sample = remix_sample(
                    &self.source_samples,
                    source_frame,
                    source_channels as usize,
                    channel,
                    output_channels,
                );
                let gain = if output_channels == 1 {
                    self.params.volume
                } else if channel == 0 {
                    left_gain
                } else if channel == 1 {
                    right_gain
                } else {
                    self.params.volume
                };
                *sample_out = mix_sample(*sample_out, sample, gain);
            }

            self.position_frames += source_step;
            if self.position_frames as usize > COMPACT_THRESHOLD_FRAMES {
                self.compact_consumed_frames(source_channels as usize);
            }
        }

        self.compact_consumed_frames(source_channels as usize);
        finished
    }

    fn drain_available_chunks(&mut self) {
        loop {
            match self.receiver.try_recv() {
                Ok(StreamMessage::Chunk(chunk)) => {
                    self.source_sample_rate.get_or_insert(chunk.sample_rate);
                    self.source_channels.get_or_insert(chunk.channels);
                    if self.source_sample_rate == Some(chunk.sample_rate)
                        && self.source_channels == Some(chunk.channels)
                    {
                        self.source_samples.extend(chunk.samples);
                    } else {
                        self.failed = Some("streamed MP3 changed audio format mid-stream".into());
                        return;
                    }
                }
                Ok(StreamMessage::End) => {
                    self.ended = true;
                    return;
                }
                Ok(StreamMessage::Error(error)) => {
                    self.failed = Some(error);
                    return;
                }
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => {
                    self.ended = true;
                    return;
                }
            }
        }
    }

    fn available_frames(&self) -> usize {
        let channels = self.source_channels.unwrap_or(1) as usize;
        self.source_samples.len() / channels
    }

    fn compact_consumed_frames(&mut self, source_channels: usize) {
        if source_channels == 0 {
            return;
        }
        let consumed_frames = self.position_frames.floor() as usize;
        if consumed_frames == 0 {
            return;
        }
        let consumed_samples = consumed_frames
            .saturating_mul(source_channels)
            .min(self.source_samples.len());
        self.source_samples.drain(0..consumed_samples);
        self.position_frames -= consumed_frames as f64;
    }
}

impl Drop for StreamedPlayback {
    fn drop(&mut self) {
        self.loop_flag.store(false, Ordering::Relaxed);
        let (_replacement_tx, replacement_rx) = mpsc::sync_channel(0);
        let old_receiver = std::mem::replace(&mut self.receiver, replacement_rx);
        drop(old_receiver);
        if let Some(worker) = self.worker.take() {
            join_worker_with_warning(worker);
        }
    }
}

enum StreamMessage {
    Chunk(StreamChunk),
    End,
    Error(String),
}

struct StreamChunk {
    sample_rate: u32,
    channels: u16,
    samples: Vec<i16>,
}

fn run_mp3_stream_worker(
    bytes: Arc<[u8]>,
    loop_flag: Arc<AtomicBool>,
    sender: SyncSender<StreamMessage>,
    diagnostics: NativeAudioDiagnosticsRecorder,
) {
    loop {
        match stream_mp3_once(bytes.clone(), &sender) {
            Ok(StreamOnceOutcome::EndOfFile) => {
                if loop_flag.load(Ordering::Relaxed) {
                    continue;
                }
                if sender.send(StreamMessage::End).is_err() {
                    return;
                }
                return;
            }
            Ok(StreamOnceOutcome::OutputDisconnected) => return,
            Err(error) => {
                diagnostics.record_stream_error(&error);
                if sender
                    .send(StreamMessage::Error(error.to_string()))
                    .is_err()
                {
                    return;
                }
                return;
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StreamOnceOutcome {
    EndOfFile,
    OutputDisconnected,
}

fn stream_mp3_once(
    bytes: Arc<[u8]>,
    sender: &SyncSender<StreamMessage>,
) -> anyhow::Result<StreamOnceOutcome> {
    let source = Box::new(Cursor::new(bytes));
    let stream = MediaSourceStream::new(source, Default::default());
    let mut hint = Hint::new();
    hint.with_extension("mp3");
    let mut format = symphonia::default::get_probe()
        .probe(
            &hint,
            stream,
            FormatOptions::default(),
            MetadataOptions::default(),
        )
        .map_err(|error| anyhow::anyhow!("failed to probe streamed MP3 audio: {error}"))?;
    let track = format
        .default_track(TrackType::Audio)
        .ok_or_else(|| anyhow::anyhow!("streamed MP3 has no default audio track"))?;
    let codec_params = track
        .codec_params
        .as_ref()
        .and_then(|params| params.audio())
        .ok_or_else(|| anyhow::anyhow!("streamed MP3 track has no audio codec parameters"))?;
    let track_id = track.id;
    let sample_rate = codec_params
        .sample_rate
        .ok_or_else(|| anyhow::anyhow!("streamed MP3 track has no sample rate"))?;
    let channels = codec_params
        .channels
        .as_ref()
        .ok_or_else(|| anyhow::anyhow!("streamed MP3 track has no channel layout"))?
        .count() as u16;
    if channels == 0 {
        anyhow::bail!("streamed MP3 track has zero channels");
    }
    let mut decoder = symphonia::default::get_codecs()
        .make_audio_decoder(codec_params, &AudioDecoderOptions::default())
        .map_err(|error| anyhow::anyhow!("failed to create streamed MP3 decoder: {error}"))?;

    loop {
        let Some(packet) = format.next_packet()? else {
            break;
        };
        if packet.track_id != track_id {
            continue;
        }
        match decoder.decode(&packet) {
            Ok(buffer) => {
                let mut samples = Vec::with_capacity(buffer.samples_interleaved());
                push_symphonia_samples(&mut samples, buffer);
                if !samples.is_empty()
                    && sender
                        .send(StreamMessage::Chunk(StreamChunk {
                            sample_rate,
                            channels,
                            samples,
                        }))
                        .is_err()
                {
                    return Ok(StreamOnceOutcome::OutputDisconnected);
                }
            }
            Err(SymphoniaError::DecodeError(error)) => {
                return Err(anyhow::anyhow!(
                    "failed to decode streamed MP3 packet: {error}"
                ))
            }
            Err(SymphoniaError::ResetRequired) => {
                anyhow::bail!("streamed MP3 decoder reset is not supported in native audio")
            }
            Err(error) => {
                return Err(anyhow::anyhow!(
                    "failed to decode streamed MP3 packet: {error}"
                ))
            }
        }
    }
    Ok(StreamOnceOutcome::EndOfFile)
}

fn push_symphonia_samples(samples: &mut Vec<i16>, buffer: GenericAudioBufferRef<'_>) {
    let old_len = samples.len();
    samples.resize(old_len + buffer.samples_interleaved(), 0);
    buffer.copy_to_slice_interleaved(&mut samples[old_len..]);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn streamed_mp3_mixes_without_retaining_full_decoded_file() {
        let bytes =
            include_bytes!("../../../../../examples/assets/komiku-poupi-adventures/adventure.mp3");
        let sound = StreamedSound::mp3(
            Arc::from(&bytes[..]),
            NativeAudioDiagnosticsRecorder::default(),
        );
        let format = MixFormat {
            sample_rate: 48_000,
            channels: 2,
        };
        let mut playback = sound
            .play(BackendSoundId::new(1), PlayParams::default())
            .expect("stream worker should start");
        let mut output = vec![0; 48_000];

        for _ in 0..120 {
            if playback.mix_into(&mut output, format) {
                break;
            }
            if output.iter().any(|sample| *sample != 0) {
                assert!(playback.source_samples.len() < bytes.len() / 2);
                return;
            }
            std::thread::yield_now();
        }

        panic!("streamed MP3 did not produce non-zero samples");
    }

    #[test]
    fn disconnected_stream_output_stops_worker_even_for_looping_playback() -> anyhow::Result<()> {
        let bytes =
            include_bytes!("../../../../../examples/assets/komiku-poupi-adventures/adventure.mp3");
        let (sender, receiver) = mpsc::sync_channel(0);
        drop(receiver);

        let outcome = stream_mp3_once(Arc::<[u8]>::from(&bytes[..]), &sender)?;

        assert_eq!(outcome, StreamOnceOutcome::OutputDisconnected);
        Ok(())
    }

    #[test]
    fn streamed_corruption_surfaces_as_worker_diagnostic() {
        let mut bytes = valid_vbr_equivalent_mp3();
        let corrupt_frame = 500;
        assert!(corrupt_frame * 576 > 8_000 * 30);
        let corrupt_offset =
            HIGH_BITRATE_FRAME_BYTES + (corrupt_frame - 1) * LOW_BITRATE_FRAME.len();
        let (prefix_sender, _prefix_receiver) = mpsc::sync_channel(corrupt_frame);
        let prefix_outcome =
            stream_mp3_once(Arc::<[u8]>::from(&bytes[..corrupt_offset]), &prefix_sender)
                .expect("all complete frames before the post-budget corruption should decode");
        assert_eq!(prefix_outcome, StreamOnceOutcome::EndOfFile);

        bytes[corrupt_offset + 4..corrupt_offset + LOW_BITRATE_FRAME.len()].fill(0xff);
        let routed = engine_core::decode_sound_data("post-boundary-corruption.mp3", bytes)
            .expect("post-boundary corruption should not require full validation before routing");
        let engine_core::SoundPayload::Streamed {
            source: engine_core::StreamedAudioSource::Bytes(bytes),
            mime: "audio/mpeg",
        } = routed.payload
        else {
            panic!("over-budget MP3 with post-boundary corruption should route to streaming");
        };
        let diagnostics = NativeAudioDiagnosticsRecorder::default();
        let reader = diagnostics.reader();
        let sound = StreamedSound::mp3(bytes, diagnostics);
        let mut playback = sound
            .play(BackendSoundId::new(2), PlayParams::default())
            .expect("stream worker should start");
        let format = MixFormat {
            sample_rate: 8_000,
            channels: 1,
        };
        let mut output = vec![0; 4_096];

        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        let worker_error = loop {
            playback.mix_into(&mut output, format);
            if let Some(error) = playback.failed.as_deref() {
                break error.to_owned();
            }
            assert!(
                std::time::Instant::now() < deadline,
                "post-boundary MP3 corruption did not reach the streamed playback"
            );
            std::thread::sleep(std::time::Duration::from_millis(1));
        };

        assert!(worker_error.contains("failed to decode streamed MP3 packet"));
        assert_eq!(reader.snapshot().stream_errors, 1);
    }

    #[test]
    fn streamed_playback_applies_volume_and_pan() {
        let format = MixFormat {
            sample_rate: 48_000,
            channels: 2,
        };
        let mut playback = StreamedPlayback::new_for_test(
            BackendSoundId::new(1),
            PlayParams::default().volume(0.5).pan(1.0),
        );
        playback.source_sample_rate = Some(48_000);
        playback.source_channels = Some(1);
        playback.source_samples = vec![1000; 8];
        let mut output = vec![0; 8];

        assert!(!playback.mix_into(&mut output, format));
        assert_eq!(output[0], 0);
        assert_eq!(output[1], 500);
    }

    #[test]
    fn streamed_stereo_to_mono_averages_both_channels() {
        let format = MixFormat {
            sample_rate: 48_000,
            channels: 1,
        };
        let mut playback =
            StreamedPlayback::new_for_test(BackendSoundId::new(1), PlayParams::default());
        playback.source_sample_rate = Some(48_000);
        playback.source_channels = Some(2);
        playback.source_samples = vec![0, 20_000, -20_000, 19_999];
        let mut output = vec![0; 3];

        assert!(playback.mix_into(&mut output, format));
        assert_eq!(output, vec![10_000, 0, 0]);
    }

    #[test]
    fn streamed_playback_advances_cursor_and_finishes_after_buffered_audio() {
        let format = MixFormat {
            sample_rate: 48_000,
            channels: 2,
        };
        let mut playback =
            StreamedPlayback::new_for_test(BackendSoundId::new(1), PlayParams::default());
        playback.source_sample_rate = Some(48_000);
        playback.source_channels = Some(2);
        playback.source_samples = vec![10, 20, 30, 40, 50, 60];
        let mut output = vec![0; 4];

        assert!(!playback.mix_into(&mut output, format));
        assert_eq!(output, vec![10, 20, 30, 40]);
        assert_eq!(playback.position_frames, 0.0);
        assert_eq!(playback.source_samples, vec![50, 60]);

        output.fill(0);
        assert!(playback.mix_into(&mut output, format));
        assert_eq!(output, vec![50, 60, 0, 0]);
        assert_eq!(playback.position_frames, 0.0);
        assert!(playback.source_samples.is_empty());
    }

    const HIGH_BITRATE_FRAME_BYTES: usize = 1_440;
    const VBR_EQUIVALENT_FRAME_COUNT: usize = 562;
    const LOW_BITRATE_FRAME: [u8; 72] = [
        0xff, 0xe3, 0x18, 0xc4, 0x00, 0x0b, 0xb0, 0x02, 0xc5, 0xb9, 0x43, 0x00, 0x02, 0x40, 0xb8,
        0x00, 0x03, 0x70, 0x01, 0xf0, 0x7c, 0x1f, 0xc4, 0x10, 0x7c, 0x1f, 0x04, 0x01, 0x08, 0x63,
        0x07, 0xcf, 0xe2, 0x00, 0xc7, 0xff, 0xff, 0xff, 0xff, 0xd1, 0xef, 0xe8, 0xc1, 0x00, 0x40,
        0x1f, 0x07, 0xc1, 0xf0, 0x7c, 0x1c, 0x04, 0x01, 0x00, 0x40, 0x10, 0x07, 0xc1, 0xf0, 0x7d,
        0x08, 0x40, 0x84, 0x0f, 0xb3, 0x5a, 0x4e, 0x66, 0xe3, 0xff, 0xf1, 0xff,
    ];

    fn valid_vbr_equivalent_mp3() -> Vec<u8> {
        let mut high_bitrate_frame = vec![0; HIGH_BITRATE_FRAME_BYTES];
        high_bitrate_frame[..LOW_BITRATE_FRAME.len()].copy_from_slice(&LOW_BITRATE_FRAME);
        high_bitrate_frame[2] = 0xe8;

        let mut bytes = Vec::with_capacity(
            HIGH_BITRATE_FRAME_BYTES + (VBR_EQUIVALENT_FRAME_COUNT - 1) * LOW_BITRATE_FRAME.len(),
        );
        bytes.extend_from_slice(&high_bitrate_frame);
        for _ in 1..VBR_EQUIVALENT_FRAME_COUNT {
            bytes.extend_from_slice(&LOW_BITRATE_FRAME);
        }
        bytes
    }
}
