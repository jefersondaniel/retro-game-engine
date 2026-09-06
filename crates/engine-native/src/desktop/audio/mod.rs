//! Native desktop audio backend coordinator.
//!
//! Game code still sees only `engine_core::Audio`. This module selects the
//! host-local decoder worker, software mixer, and cpal output bridge that
//! implement the `AudioBackend` seam for desktop.

use std::collections::{HashMap, VecDeque};
use std::sync::Arc;

use engine_core::{
    AudioBackend, AudioConfig, BackendInstall, BackendPlay, BackendPlayDeferredReason,
    BackendPlaybackEvent, BackendPlaybackId, BackendResume, BackendSoundId, BackendStartGate,
    DecodedPcm, PlayParams, SoundPayload, StreamedAudioSource,
};

mod decoder;
mod mixer;
mod output;
mod stream;

use decoder::{DecodePayload, DecodeWorker};
use mixer::{output_sample, MixFormat, Playback, ResidentSound};
use output::NativeAudioOutput;
pub(super) use output::{NativeAudioDiagnostics, NativeAudioDiagnosticsReader};
use stream::worker::{Retirement, MAX_STREAM_WORKERS};
use stream::{StreamWorkerReaper, StreamedPlayback, StreamedSound};

pub(super) struct NativeAudioBackend {
    output: NativeAudioOutput,
    worker: DecodeWorker,
    stream_worker_reaper: StreamWorkerReaper,
    stream_worker_slots: [bool; MAX_STREAM_WORKERS],
    retiring_stream_workers: [Option<Retirement>; MAX_STREAM_WORKERS],
    sounds: HashMap<BackendSoundId, NativeSound>,
    playbacks: HashMap<BackendPlaybackId, NativePlayback>,
    next_playback_id: u64,
    playback_events: VecDeque<(BackendPlaybackId, BackendPlaybackEvent)>,
    playback_scratch: Vec<BackendPlaybackId>,
    mix_format: MixFormat,
    // One maximum 250 ms host tick plus rounding headroom; larger fills use chunks.
    mix_scratch: Vec<i64>,
}

impl NativeAudioBackend {
    pub(super) fn new(config: AudioConfig) -> anyhow::Result<Self> {
        let mix_format = MixFormat {
            sample_rate: config.sample_rate,
            channels: config.channels,
        };
        Ok(Self {
            output: NativeAudioOutput::new(mix_format)?,
            worker: DecodeWorker::start()?,
            stream_worker_reaper: StreamWorkerReaper::start()?,
            stream_worker_slots: [false; MAX_STREAM_WORKERS],
            retiring_stream_workers: std::array::from_fn(|_| None),
            sounds: HashMap::new(),
            playbacks: HashMap::new(),
            next_playback_id: 1,
            playback_events: VecDeque::new(),
            playback_scratch: Vec::new(),
            mix_scratch: vec![
                0;
                (mix_format.sample_rate as usize / 4 + 1)
                    * mix_format.channels as usize
            ],
            mix_format,
        })
    }

    #[cfg(feature = "smoke")]
    #[allow(dead_code)]
    pub(super) fn diagnostic_counts(&self) -> (u64, u64, u64, u64, u64, u64) {
        let diagnostics = self.output.diagnostics_reader().snapshot();
        (
            diagnostics.callbacks,
            diagnostics.drained_samples,
            diagnostics.underrun_samples,
            diagnostics.non_zero_samples,
            diagnostics.dropped_samples,
            diagnostics.stream_errors,
        )
    }

    pub(super) fn diagnostics_reader(&self) -> NativeAudioDiagnosticsReader {
        self.output.diagnostics_reader()
    }

    fn install_pcm(&mut self, sound_id: u64, pcm: DecodedPcm) -> BackendSoundId {
        let backend_id = BackendSoundId::new(sound_id);
        self.sounds.insert(
            backend_id,
            NativeSound::Resident(ResidentSound::from_pcm(pcm)),
        );
        backend_id
    }

    fn install_streamed_mp3(&mut self, sound_id: u64, bytes: Arc<[u8]>) -> BackendSoundId {
        let backend_id = BackendSoundId::new(sound_id);
        self.sounds.insert(
            backend_id,
            NativeSound::StreamedMp3(StreamedSound::mp3(
                bytes,
                self.output.diagnostics_recorder(),
            )),
        );
        backend_id
    }

    fn drain_worker(&mut self) -> Vec<(u64, Result<BackendSoundId, String>)> {
        let mut installs = Vec::new();
        for completed in self.worker.drain_completions() {
            match completed.result {
                Ok(pcm) => {
                    let backend_id = self.install_pcm(completed.sound_id, pcm);
                    installs.push((completed.sound_id, Ok(backend_id)));
                }
                Err(error) => installs.push((completed.sound_id, Err(error))),
            }
        }
        installs
    }

    #[cfg(test)]
    fn new_for_test(
        config: AudioConfig,
        output_capacity_samples: usize,
    ) -> (Self, ringbuf::HeapCons<i16>) {
        let mix_format = MixFormat {
            sample_rate: config.sample_rate,
            channels: config.channels,
        };
        let (output, output_consumer) = NativeAudioOutput::new_for_test(output_capacity_samples);
        (
            Self {
                output,
                worker: DecodeWorker::start().expect("test decode worker should start"),
                stream_worker_reaper: StreamWorkerReaper::start()
                    .expect("test stream reaper should start"),
                stream_worker_slots: [false; MAX_STREAM_WORKERS],
                retiring_stream_workers: std::array::from_fn(|_| None),
                sounds: HashMap::new(),
                playbacks: HashMap::new(),
                next_playback_id: 1,
                playback_events: VecDeque::new(),
                playback_scratch: Vec::new(),
                mix_scratch: vec![
                    0;
                    (mix_format.sample_rate as usize / 4 + 1)
                        * mix_format.channels as usize
                ],
                mix_format,
            },
            output_consumer,
        )
    }

    fn reserve_playback_scratch(&mut self) {
        let target = self.playbacks.len() + 1;
        if self.playback_scratch.capacity() < target {
            self.playback_scratch.reserve(target);
        }
        let event_target = self
            .playback_events
            .len()
            .saturating_add(self.playbacks.len())
            .saturating_add(1);
        if self.playback_events.capacity() < event_target {
            self.playback_events
                .reserve(event_target.saturating_sub(self.playback_events.len()));
        }
    }

    fn acquire_stream_worker_slot(&mut self) -> Option<usize> {
        self.drain_stream_worker_acknowledgements();
        let slot = self
            .stream_worker_slots
            .iter()
            .position(|occupied| !occupied)?;
        self.stream_worker_slots[slot] = true;
        Some(slot)
    }

    fn drain_stream_worker_acknowledgements(&mut self) {
        for _ in 0..MAX_STREAM_WORKERS {
            let Some(slot) = self.stream_worker_reaper.try_recv_joined_slot() else {
                return;
            };
            debug_assert!(slot < MAX_STREAM_WORKERS);
            debug_assert!(self.stream_worker_slots[slot]);
            debug_assert!(self.retiring_stream_workers[slot].is_none());
            self.stream_worker_slots[slot] = false;
        }
    }

    fn submit_stream_retirement(&mut self, retirement: Retirement) {
        match self.stream_worker_reaper.try_retire(retirement) {
            Ok(()) => {}
            Err(retirement) => {
                let slot = retirement.slot;
                debug_assert!(slot < MAX_STREAM_WORKERS);
                debug_assert!(self.stream_worker_slots[slot]);
                debug_assert!(self.retiring_stream_workers[slot].is_none());
                self.retiring_stream_workers[slot] = Some(retirement);
            }
        }
    }

    fn retire_playback(&mut self, playback: NativePlayback) {
        let retirement = match playback {
            NativePlayback::Resident(_) => return,
            NativePlayback::Streamed(playback) => playback
                .begin_retire()
                .map(|(slot, worker)| Retirement { slot, worker }),
        };
        if let Some(retirement) = retirement {
            self.submit_stream_retirement(retirement);
        }
    }

    fn retry_retiring_playbacks(&mut self) {
        self.drain_stream_worker_acknowledgements();
        for slot in 0..MAX_STREAM_WORKERS {
            let Some(retirement) = self.retiring_stream_workers[slot].take() else {
                continue;
            };
            if let Err(retirement) = self.stream_worker_reaper.try_retire(retirement) {
                self.retiring_stream_workers[slot] = Some(retirement);
            }
        }
        self.drain_stream_worker_acknowledgements();
    }
}

impl AudioBackend for NativeAudioBackend {
    fn playback_start_gate(&self) -> BackendStartGate {
        BackendStartGate::Open
    }

    fn install_sound(
        &mut self,
        sound_id: u64,
        payload: &SoundPayload,
    ) -> anyhow::Result<BackendInstall> {
        match payload {
            SoundPayload::Pcm(pcm) => {
                let backend_id = self.install_pcm(sound_id, pcm.clone());
                Ok(BackendInstall::Ready(backend_id))
            }
            SoundPayload::Encoded { bytes, mime } if *mime == "audio/ogg" => {
                self.worker
                    .enqueue(sound_id, DecodePayload::Ogg(bytes.clone()))?;
                Ok(BackendInstall::Pending)
            }
            SoundPayload::Streamed {
                source: StreamedAudioSource::Bytes(bytes),
                mime,
            } if *mime == "audio/mpeg" => {
                let backend_id = self.install_streamed_mp3(sound_id, bytes.clone());
                Ok(BackendInstall::Ready(backend_id))
            }
            SoundPayload::Encoded { mime, .. } => {
                anyhow::bail!("native audio does not support encoded payload MIME {mime:?}");
            }
            SoundPayload::Streamed { source, mime } => {
                anyhow::bail!(
                    "native audio does not support streamed payload source {source:?} with MIME {mime:?}"
                );
            }
        }
    }

    fn poll_installs(&mut self) -> Vec<(u64, Result<BackendSoundId, String>)> {
        self.drain_worker()
    }

    fn cancel_sound_install(&mut self, sound_id: u64) {
        self.worker.cancel(sound_id);
    }

    fn play(&mut self, sound: BackendSoundId, params: &PlayParams) -> anyhow::Result<BackendPlay> {
        self.reserve_playback_scratch();
        let Some(sound_data) = self.sounds.get(&sound) else {
            anyhow::bail!("native audio sound id {} is not installed", sound.raw());
        };
        let playback_id = BackendPlaybackId::new(self.next_playback_id);
        self.next_playback_id = self.next_playback_id.saturating_add(1);
        let streamed = matches!(sound_data, NativeSound::StreamedMp3(_));
        let playback = if streamed {
            let Some(worker_slot) = self.acquire_stream_worker_slot() else {
                return Ok(BackendPlay::Deferred(BackendPlayDeferredReason::Capacity {
                    resource: "native streamed decoder workers",
                    limit: MAX_STREAM_WORKERS,
                }));
            };
            let NativeSound::StreamedMp3(streamed) = self
                .sounds
                .get(&sound)
                .expect("streamed sound was validated before slot acquisition")
            else {
                unreachable!();
            };
            match streamed.play(sound, *params, worker_slot) {
                Ok(playback) => NativePlayback::Streamed(playback),
                Err(error) => {
                    self.stream_worker_slots[worker_slot] = false;
                    return Err(error.context(format!(
                        "native streamed audio failed to start sound #{} in worker slot {worker_slot}",
                        sound.raw()
                    )));
                }
            }
        } else {
            let NativeSound::Resident(resident) = self
                .sounds
                .get(&sound)
                .expect("resident sound was validated before playback construction")
            else {
                unreachable!();
            };
            NativePlayback::Resident(Playback::new(sound, resident, *params)?)
        };
        self.playbacks.insert(playback_id, playback);
        Ok(BackendPlay::Started(playback_id))
    }

    fn stop(&mut self, playback: BackendPlaybackId) {
        if let Some(playback_state) = self.playbacks.remove(&playback) {
            self.retire_playback(playback_state);
        }
    }

    fn pause(&mut self, playback: BackendPlaybackId) -> anyhow::Result<()> {
        if let Some(playback) = self.playbacks.get_mut(&playback) {
            playback.set_paused(true);
        }
        Ok(())
    }

    fn resume(
        &mut self,
        playback: BackendPlaybackId,
        _params: &PlayParams,
    ) -> anyhow::Result<BackendResume> {
        let Some(playback) = self.playbacks.get_mut(&playback) else {
            return Ok(BackendResume::Finished);
        };
        playback.set_paused(false);
        Ok(BackendResume::Resumed)
    }

    fn set_params(
        &mut self,
        playback: BackendPlaybackId,
        params: &PlayParams,
    ) -> anyhow::Result<()> {
        if let Some(playback) = self.playbacks.get_mut(&playback) {
            playback.set_params(*params);
        }
        Ok(())
    }

    fn poll_playback_events(&mut self) -> Vec<(BackendPlaybackId, BackendPlaybackEvent)> {
        self.retry_retiring_playbacks();
        self.playback_events.drain(..).collect()
    }

    fn drop_sound(&mut self, sound: BackendSoundId) {
        self.sounds.remove(&sound);
        self.playback_scratch.clear();
        for (playback_id, playback) in &self.playbacks {
            if playback.sound_id() == sound {
                self.playback_scratch.push(*playback_id);
            }
        }
        while let Some(playback_id) = self.playback_scratch.pop() {
            if let Some(playback) = self.playbacks.remove(&playback_id) {
                self.retire_playback(playback);
            }
        }
    }

    fn fill(&mut self, buffer: &mut [i16]) {
        buffer.fill(0);
        let channels = self.mix_format.channels as usize;
        if channels == 0 {
            return;
        }

        for chunk in buffer.chunks_mut(self.mix_scratch.len()) {
            let scratch = &mut self.mix_scratch[..chunk.len()];
            scratch.fill(0);
            self.playback_scratch.clear();
            for (playback_id, playback) in self.playbacks.iter_mut() {
                if playback.paused() {
                    continue;
                }
                let Some(sound) = self.sounds.get(&playback.sound_id()) else {
                    self.playback_scratch.push(*playback_id);
                    continue;
                };
                if playback.mix_into(scratch, sound, self.mix_format) {
                    self.playback_scratch.push(*playback_id);
                }
            }

            while let Some(playback_id) = self.playback_scratch.pop() {
                let playback = self
                    .playbacks
                    .remove(&playback_id)
                    .expect("finished native playback must remain present");
                self.playback_events
                    .push_back((playback_id, BackendPlaybackEvent::Finished));
                self.retire_playback(playback);
            }

            for (sample, mixed) in chunk.iter_mut().zip(self.mix_scratch.iter()) {
                *sample = output_sample(*mixed);
            }
        }

        self.output.push_samples(buffer);
    }
}

enum NativeSound {
    Resident(ResidentSound),
    StreamedMp3(StreamedSound),
}

enum NativePlayback {
    Resident(Playback),
    Streamed(StreamedPlayback),
}

impl NativePlayback {
    fn sound_id(&self) -> BackendSoundId {
        match self {
            Self::Resident(playback) => playback.sound_id,
            Self::Streamed(playback) => playback.sound_id,
        }
    }

    fn paused(&self) -> bool {
        match self {
            Self::Resident(playback) => playback.paused,
            Self::Streamed(playback) => playback.paused,
        }
    }

    fn set_paused(&mut self, paused: bool) {
        match self {
            Self::Resident(playback) => playback.paused = paused,
            Self::Streamed(playback) => playback.paused = paused,
        }
    }

    fn set_params(&mut self, params: PlayParams) {
        match self {
            Self::Resident(playback) => playback.params = params,
            Self::Streamed(playback) => playback.set_params(params),
        }
    }

    fn mix_into(&mut self, buffer: &mut [i64], sound: &NativeSound, mix_format: MixFormat) -> bool {
        match (self, sound) {
            (Self::Resident(playback), NativeSound::Resident(sound)) => {
                playback.mix_into(buffer, sound, mix_format)
            }
            (Self::Streamed(playback), NativeSound::StreamedMp3(_)) => {
                playback.mix_into(buffer, mix_format)
            }
            _ => true,
        }
    }
}

impl Drop for NativeAudioBackend {
    fn drop(&mut self) {
        for slot in 0..MAX_STREAM_WORKERS {
            let Some(retirement) = self.retiring_stream_workers[slot].take() else {
                continue;
            };
            if let Err(retirement) = self.stream_worker_reaper.retire_blocking(retirement) {
                self.retiring_stream_workers[slot] = Some(retirement);
            }
        }
        for (_, playback) in self.playbacks.drain() {
            let retirement = match playback {
                NativePlayback::Streamed(playback) => playback
                    .begin_retire()
                    .map(|(slot, worker)| Retirement { slot, worker }),
                NativePlayback::Resident(_) => None,
            };
            if let Some(retirement) = retirement {
                let slot = retirement.slot;
                if let Err(retirement) = self.stream_worker_reaper.retire_blocking(retirement) {
                    self.retiring_stream_workers[slot] = Some(retirement);
                }
            }
        }
        self.stream_worker_reaper.shutdown();
        self.drain_stream_worker_acknowledgements();
        debug_assert!(
            self.retiring_stream_workers.iter().all(Option::is_none),
            "backend shutdown retained stream workers after reaper closure"
        );
        debug_assert!(
            self.stream_worker_slots.iter().all(|occupied| !occupied),
            "backend shutdown completed without acknowledgements for every stream worker slot"
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::TryRecvError;
    use std::time::Duration;

    use engine_core::host::{GameAdapter, HostAdapter};
    use engine_core::{
        decode_load_request, decode_sound_data, Assets, Audio, AudioBackend, ButtonState,
        DecodedPcm, FrameContext, Game, HostEffect, InputResolver, PlayerButton, PlayerId,
        PlayerInputSet, RenderStats, RendererConfig, SampledInputs, SoundPayload,
        SystemInputSnapshot, TextInputSnapshot, ViewportConfig,
    };
    use ringbuf::traits::Consumer;

    #[test]
    fn backend_fill_reaches_fake_output_callback_with_non_zero_samples() {
        let config = AudioConfig {
            sample_rate: 48_000,
            channels: 2,
        };
        let (mut backend, mut output_consumer) = NativeAudioBackend::new_for_test(config, 512);
        let pcm = DecodedPcm::new(48_000, 2, vec![i16::MAX / 4; 512]).unwrap();
        let install = backend
            .install_sound(7, &SoundPayload::Pcm(pcm))
            .expect("test PCM should install");
        let BackendInstall::Ready(sound_id) = install else {
            panic!("test PCM should install synchronously");
        };
        backend
            .play(sound_id, &PlayParams::default())
            .expect("installed test sound should play");

        let mut mix_buffer = vec![0; 128];
        backend.fill(&mut mix_buffer);

        let mut device_buffer = [0.0_f32; 128];
        backend
            .output
            .drain_for_test(&mut device_buffer, &mut output_consumer);

        assert!(device_buffer.iter().any(|sample| sample.abs() > 0.01));
        let (callbacks, drained, underrun, non_zero, dropped, stream_errors) =
            backend.output.diagnostic_counts_for_test();
        assert_eq!(callbacks, 1);
        assert_eq!(drained, 128);
        assert_eq!(underrun, 0);
        assert!(non_zero > 0);
        assert_eq!(dropped, 0);
        assert_eq!(stream_errors, 0);
    }

    #[test]
    fn resident_pause_resume_preserves_cursor_and_reports_finished() {
        let config = AudioConfig {
            sample_rate: 4,
            channels: 1,
        };
        let (mut backend, _output_consumer) = NativeAudioBackend::new_for_test(config, 64);
        let pcm = DecodedPcm::new(4, 1, vec![10, 20, 30, 40]).unwrap();
        let install = backend
            .install_sound(8, &SoundPayload::Pcm(pcm))
            .expect("test PCM should install");
        let BackendInstall::Ready(sound_id) = install else {
            panic!("test PCM should install synchronously");
        };
        let BackendPlay::Started(playback_id) = backend
            .play(sound_id, &PlayParams::default())
            .expect("installed test sound should play")
        else {
            panic!("installed test sound should not be suppressed");
        };

        let mut mix_buffer = vec![0; 2];
        backend.fill(&mut mix_buffer);
        assert_eq!(mix_buffer, vec![10, 20]);
        assert!(backend.poll_playback_events().is_empty());

        backend.pause(playback_id).expect("pause should succeed");
        backend.fill(&mut mix_buffer);
        assert_eq!(mix_buffer, vec![0, 0]);
        assert!(backend.poll_playback_events().is_empty());

        backend
            .resume(playback_id, &PlayParams::default())
            .expect("resume should succeed");
        backend.fill(&mut mix_buffer);
        assert_eq!(mix_buffer, vec![30, 40]);
        assert!(backend.poll_playback_events().is_empty());

        let mut finish_probe = vec![0; 1];
        backend.fill(&mut finish_probe);
        assert_eq!(finish_probe, vec![0]);
        assert_eq!(
            backend.poll_playback_events(),
            vec![(playback_id, BackendPlaybackEvent::Finished)]
        );
    }

    #[test]
    fn streamed_mp3_payload_installs_without_resident_pcm_and_outputs_audio() {
        let config = AudioConfig {
            sample_rate: 48_000,
            channels: 2,
        };
        let (mut backend, mut output_consumer) = NativeAudioBackend::new_for_test(config, 8192);
        let bytes =
            include_bytes!("../../../../../examples/assets/komiku-poupi-adventures/adventure.mp3");
        let install = backend
            .install_sound(
                9,
                &SoundPayload::Streamed {
                    source: StreamedAudioSource::Bytes(Arc::from(&bytes[..])),
                    mime: "audio/mpeg",
                },
            )
            .expect("streamed test MP3 should install");
        let BackendInstall::Ready(sound_id) = install else {
            panic!("streamed MP3 should install as compressed native stream state");
        };
        assert!(matches!(
            backend.sounds.get(&sound_id),
            Some(NativeSound::StreamedMp3(_))
        ));
        backend
            .play(sound_id, &PlayParams::default())
            .expect("streamed test MP3 should play");

        let mut mix_buffer = vec![0; 4096];
        let mut device_buffer = [0.0_f32; 4096];
        for _ in 0..120 {
            backend.fill(&mut mix_buffer);
            backend
                .output
                .drain_for_test(&mut device_buffer, &mut output_consumer);
            if device_buffer.iter().any(|sample| sample.abs() > 0.01) {
                return;
            }
            std::thread::yield_now();
        }

        panic!("streamed MP3 backend path did not reach fake output callback");
    }

    #[test]
    fn streamed_mp3_install_shares_payload_bytes() {
        let config = AudioConfig {
            sample_rate: 48_000,
            channels: 2,
        };
        let (mut backend, _output_consumer) = NativeAudioBackend::new_for_test(config, 512);
        let payload = decode_sound_data(
            "examples/assets/komiku-poupi-adventures/adventure.mp3",
            include_bytes!("../../../../../examples/assets/komiku-poupi-adventures/adventure.mp3")
                .to_vec(),
        )
        .expect("MP3 fixture should route")
        .payload;
        let payload_bytes = match &payload {
            SoundPayload::Streamed {
                source: StreamedAudioSource::Bytes(bytes),
                ..
            } => bytes,
            _ => panic!("long MP3 should route to streamed bytes"),
        };
        assert_eq!(Arc::strong_count(payload_bytes), 1);

        let BackendInstall::Ready(sound_id) = backend
            .install_sound(14, &payload)
            .expect("streamed MP3 should install")
        else {
            panic!("streamed MP3 should install synchronously");
        };
        let Some(NativeSound::StreamedMp3(installed)) = backend.sounds.get(&sound_id) else {
            panic!("streamed MP3 should retain native stream state");
        };

        assert!(installed.shares_bytes_with(payload_bytes));
        assert_eq!(Arc::strong_count(payload_bytes), 2);
    }

    #[test]
    fn failed_async_ogg_enqueue_does_not_leave_pending_install() {
        let config = AudioConfig {
            sample_rate: 48_000,
            channels: 2,
        };
        let (mut backend, _output_consumer) = NativeAudioBackend::new_for_test(config, 512);
        backend.worker.stop_accepting_for_test();

        let error = match backend.install_sound(
            13,
            &SoundPayload::Encoded {
                bytes: vec![1, 2, 3],
                mime: "audio/ogg",
            },
        ) {
            Ok(_) => panic!("stopped decode worker should reject install"),
            Err(error) => error,
        };

        assert!(error.to_string().contains("decode worker stopped"));
    }

    #[test]
    fn committed_audio_fixture_routes_install_play_and_reach_fake_output() {
        let config = AudioConfig {
            sample_rate: 48_000,
            channels: 2,
        };
        let wav = decode_sound_data(
            "examples/assets/audio-formats/kenney-sfx-coin.wav",
            include_bytes!("../../../../../examples/assets/audio-formats/kenney-sfx-coin.wav")
                .to_vec(),
        )
        .expect("WAV fixture should decode");
        let ogg = decode_sound_data(
            "examples/assets/kenney-new-platformer-pack/sounds/sfx_jump.ogg",
            include_bytes!(
                "../../../../../examples/assets/kenney-new-platformer-pack/sounds/sfx_jump.ogg"
            )
            .to_vec(),
        )
        .expect("OGG fixture should route");
        let mp3 = decode_sound_data(
            "examples/assets/komiku-poupi-adventures/adventure.mp3",
            include_bytes!("../../../../../examples/assets/komiku-poupi-adventures/adventure.mp3")
                .to_vec(),
        )
        .expect("MP3 fixture should route");

        assert_payload_reaches_fake_output(config, 10, &wav.payload, "WAV fixture");
        assert_payload_reaches_fake_output(config, 11, &ogg.payload, "OGG fixture");
        assert_payload_reaches_fake_output(config, 12, &mp3.payload, "MP3 fixture");
    }

    #[test]
    fn shared_platform_scene_audio_controls_reach_native_fake_output() {
        let config = platform_scene::PlatformScene::config();
        let input_config = config.input.validate().expect("example input config");
        let mut runtime = engine_core::host::RuntimeBuilder::new().expect("test runtime");
        let mut assets = runtime.take_assets().expect("test assets");
        let channels = assets.load_channels().expect("asset channels");
        let mut renderer = runtime
            .take_renderer(RendererConfig {
                viewport: ViewportConfig {
                    size: config.internal_resolution,
                    projection: config.projection,
                },
                ..RendererConfig::default()
            })
            .expect("renderer should construct");
        let (backend, mut output_consumer) = NativeAudioBackend::new_for_test(config.audio, 16_384);
        let mut audio = runtime
            .take_audio_with_backend(config.audio, Box::new(backend))
            .expect("native test audio");
        let mut host_effects = Vec::<HostEffect>::new();
        let mut resolver = InputResolver::new(&input_config);
        let mut raw_input = SampledInputs::empty_for_host_config(&input_config);
        let mut input = SampledInputs::empty_for_host_config(&input_config);

        let mut first_ctx = FrameContext {
            frame: 0,
            dt: Duration::ZERO,
            input: &input,
            render_stats: RenderStats::default(),
            assets: &mut assets,
            renderer: &mut renderer,
            audio: &mut audio,
            host_effects: &mut host_effects,
        };
        let mut adapter = GameAdapter::<platform_scene::PlatformScene>::new(&mut first_ctx)
            .expect("shared platform-scene should construct");
        drop(first_ctx);

        complete_audio_requests_from_files(&channels);
        prepare_audio_until_installed(&mut assets, &mut audio);

        set_player_buttons(
            &mut raw_input,
            &input_config,
            &[
                (
                    PlayerButton::Left,
                    ButtonState::from_down_transition(false, true),
                ),
                (
                    PlayerButton::A,
                    ButtonState::from_down_transition(false, true),
                ),
            ],
        );

        let mut mix_buffer =
            vec![0; (config.audio.sample_rate / 30) as usize * config.audio.channels as usize];
        for frame in 1..=12 {
            resolver.resolve_into(&raw_input, &mut input);
            assets.prepare().expect("assets prepare");
            assets
                .prepare_renderer(&mut renderer)
                .expect("renderer asset prepare");
            assets
                .prepare_audio(&mut audio)
                .expect("audio asset prepare");
            audio.prepare().expect("audio prepare");
            renderer.prepare().expect("renderer prepare");

            let mut ctx = FrameContext {
                frame,
                dt: Duration::from_millis(100),
                input: &input,
                render_stats: RenderStats::default(),
                assets: &mut assets,
                renderer: &mut renderer,
                audio: &mut audio,
                host_effects: &mut host_effects,
            };
            adapter.frame(&mut ctx).expect("example frame should run");
            drop(ctx);

            audio.fill(&mut mix_buffer);
            if consumer_has_non_zero_sample(&mut output_consumer) {
                return;
            }

            set_player_buttons(
                &mut raw_input,
                &input_config,
                &[
                    (
                        PlayerButton::Left,
                        ButtonState::from_down_transition(true, true),
                    ),
                    (
                        PlayerButton::A,
                        ButtonState::from_down_transition(true, false),
                    ),
                ],
            );
        }

        panic!("shared platform-scene audio controls did not reach native fake output");
    }

    fn install_payload_for_test(
        backend: &mut NativeAudioBackend,
        sound_id: u64,
        payload: &SoundPayload,
    ) -> BackendSoundId {
        match backend
            .install_sound(sound_id, payload)
            .expect("fixture payload should install")
        {
            BackendInstall::Ready(sound) => sound,
            BackendInstall::Pending => {
                for _ in 0..200 {
                    for (completed_id, completed) in backend.poll_installs() {
                        if completed_id == sound_id {
                            return completed.expect("fixture async install should complete");
                        }
                    }
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
                panic!("fixture async install did not complete");
            }
        }
    }

    fn assert_payload_reaches_fake_output(
        config: AudioConfig,
        sound_id: u64,
        payload: &SoundPayload,
        label: &str,
    ) {
        let (mut backend, mut output_consumer) = NativeAudioBackend::new_for_test(config, 16_384);
        let backend_id = install_payload_for_test(&mut backend, sound_id, payload);
        backend
            .play(backend_id, &PlayParams::default())
            .unwrap_or_else(|error| panic!("{label} should play: {error}"));

        let mut mix_buffer = vec![0; 4096];
        let mut device_buffer = [0.0_f32; 4096];
        for _ in 0..120 {
            backend.fill(&mut mix_buffer);
            backend
                .output
                .drain_for_test(&mut device_buffer, &mut output_consumer);
            if device_buffer.iter().any(|sample| sample.abs() > 0.01) {
                return;
            }
            std::thread::yield_now();
        }

        panic!("{label} did not reach fake output callback");
    }

    fn complete_audio_requests_from_files(channels: &engine_core::LoadChannels) {
        let workspace_root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .canonicalize()
            .expect("workspace root should resolve");
        loop {
            match channels.requests.try_recv() {
                Ok(request) if request.kind == engine_core::AssetKind::Sound => {
                    let resolved = workspace_root.join(&request.path);
                    let bytes = std::fs::read(&resolved)
                        .unwrap_or_else(|error| panic!("failed to read {resolved:?}: {error}"));
                    channels
                        .completions
                        .send(decode_load_request(&request, bytes))
                        .expect("audio completion should send");
                }
                Ok(_request) => {}
                Err(TryRecvError::Empty | TryRecvError::Disconnected) => return,
            }
        }
    }

    fn prepare_audio_until_installed(assets: &mut Assets, audio: &mut Audio) {
        for _ in 0..200 {
            assets.prepare().expect("assets prepare");
            assets.prepare_audio(audio).expect("audio asset prepare");
            audio.prepare().expect("audio prepare");
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    fn set_player_buttons(
        raw_input: &mut SampledInputs,
        input_config: &engine_core::ValidatedInputConfig,
        buttons: &[(PlayerButton, ButtonState)],
    ) {
        let mut players = PlayerInputSet::empty_for_host_config(input_config);
        let p1 = players
            .player_mut_for_host(PlayerId::P1)
            .expect("platform-scene declares P1");
        for &(button, state) in buttons {
            p1.set_button_for_host(button, state);
        }
        raw_input.set_raw_snapshots_for_host(
            SystemInputSnapshot::default(),
            &players,
            engine_core::PointerInputSnapshot::default(),
            TextInputSnapshot::empty_for_host(),
        );
    }

    fn consumer_has_non_zero_sample(consumer: &mut ringbuf::HeapCons<i16>) -> bool {
        let mut observed_non_zero = false;
        while let Some(sample) = consumer.try_pop() {
            observed_non_zero |= sample.unsigned_abs() > 32;
        }
        observed_non_zero
    }
}

#[cfg(test)]
mod mix_output_tests;
