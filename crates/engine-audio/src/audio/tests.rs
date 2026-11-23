//! Backend conformance checks without an OS device.

use super::*;
use std::sync::mpsc::TryRecvError;
use std::time::Duration;

use engine_core::host::{
    controller::HostControllerFrame, input::HostInput, GameAdapter, HostAdapter,
};
use engine_core::{
    decode_load_request, decode_sound_data, Assets, Audio, AudioBackend, ControllerButton,
    ControllerSlot, DecodedPcm, FrameContext, Game, HostEffect, InputBindings, InputResolver,
    PlaybackStatus, RenderStats, RendererConfig, SampledInputs, SoundPayload, ViewportConfig,
};

#[test]
fn resident_pause_resume_preserves_cursor_and_reports_finished() {
    let config = AudioConfig {
        sample_rate: 4,
        channels: 1,
    };
    let mut backend = SoftwareAudioBackend::new(config).expect("test backend");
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
fn playback_status_follows_a_voice_from_play_to_its_end() {
    let config = AudioConfig {
        sample_rate: 4,
        channels: 1,
    };
    let mut runtime = engine_core::host::RuntimeBuilder::new().expect("test runtime");
    let backend = SoftwareAudioBackend::new(config).expect("test backend");
    let mut audio = runtime
        .take_audio_with_backend(config, Box::new(backend))
        .expect("software test audio");
    let sound = audio
        .create_sound(SoundPayload::Pcm(
            DecodedPcm::new(4, 1, vec![10, 20, 30, 40]).unwrap(),
        ))
        .expect("PCM installs");
    let voice = audio.play(sound, PlayParams::default()).expect("plays");
    assert_eq!(audio.playback_status(voice), PlaybackStatus::Playing);

    let mut buffer = [0; 2];
    audio.fill(&mut buffer);
    audio.prepare().expect("prepare");
    audio.pause(voice).expect("pause");
    assert_eq!(audio.playback_status(voice), PlaybackStatus::Paused);
    audio.resume(voice).expect("resume");
    assert_eq!(audio.playback_status(voice), PlaybackStatus::Playing);

    // Play out the rest, then one more sample so the mixer sees the end.
    audio.fill(&mut buffer);
    audio.fill(&mut [0; 1]);
    audio.prepare().expect("prepare");
    assert_eq!(audio.playback_status(voice), PlaybackStatus::Stopped);
    assert!(!audio.playback_status(voice).is_alive());

    let stopped = audio.play(sound, PlayParams::default()).expect("plays");
    audio.stop(stopped);
    assert_eq!(audio.playback_status(stopped), PlaybackStatus::Stopped);
    let looping = audio
        .play(sound, PlayParams::default().looped())
        .expect("plays");
    audio.fill(&mut [0; 9]);
    audio.prepare().expect("prepare");
    assert_eq!(audio.playback_status(looping), PlaybackStatus::Playing);
}

#[test]
fn streamed_mp3_payload_installs_without_resident_pcm_and_outputs_audio() {
    let config = AudioConfig {
        sample_rate: 48_000,
        channels: 2,
    };
    let mut backend = SoftwareAudioBackend::new(config).expect("test backend");
    let bytes = include_bytes!("../../../../examples/assets/komiku-poupi-adventures/adventure.mp3");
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
        panic!("streamed MP3 should install as compressed software stream state");
    };
    assert!(matches!(
        backend.sounds.get(&sound_id),
        Some(SoftwareSound::Streamed(_))
    ));
    backend
        .play(sound_id, &PlayParams::default())
        .expect("streamed test MP3 should play");

    let mut mix_buffer = vec![0; 4096];
    // The decoder runs on its own thread, and a stream sounds once it holds
    // a fill's worth (`holds_start`): wait for it by time, not by a count
    // of yields.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while std::time::Instant::now() < deadline {
        backend.fill(&mut mix_buffer);
        if mix_buffer.iter().any(|sample| sample.unsigned_abs() > 327) {
            return;
        }
        std::thread::yield_now();
    }

    panic!("streamed MP3 backend path did not reach mixed output");
}

#[test]
fn streamed_mp3_install_shares_payload_bytes() {
    let config = AudioConfig {
        sample_rate: 48_000,
        channels: 2,
    };
    let mut backend = SoftwareAudioBackend::new(config).expect("test backend");
    let payload = decode_sound_data(
        "examples/assets/komiku-poupi-adventures/adventure.mp3",
        include_bytes!("../../../../examples/assets/komiku-poupi-adventures/adventure.mp3")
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
    let Some(SoftwareSound::Streamed(installed)) = backend.sounds.get(&sound_id) else {
        panic!("streamed MP3 should retain software stream state");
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
    let mut backend = SoftwareAudioBackend::new(config).expect("test backend");
    backend.worker.stop_accepting_for_test();

    let error = match backend.install_sound(
        13,
        // A real OGG: a payload that isn't one is refused before the worker.
        &SoundPayload::Encoded {
            bytes: include_bytes!(
                "../../../../examples/assets/kenney-new-platformer-pack/sounds/sfx_jump.ogg"
            )
            .to_vec(),
            mime: "audio/ogg",
        },
    ) {
        Ok(_) => panic!("stopped decode worker should reject install"),
        Err(error) => error,
    };

    assert!(error.to_string().contains("decode worker stopped"));
}

#[test]
fn committed_audio_fixture_routes_install_play_and_reach_mixed_samples() {
    let config = AudioConfig {
        sample_rate: 48_000,
        channels: 2,
    };
    let wav = decode_sound_data(
        "examples/assets/audio-formats/kenney-sfx-coin.wav",
        include_bytes!("../../../../examples/assets/audio-formats/kenney-sfx-coin.wav").to_vec(),
    )
    .expect("WAV fixture should decode");
    let ogg = decode_sound_data(
        "examples/assets/kenney-new-platformer-pack/sounds/sfx_jump.ogg",
        include_bytes!(
            "../../../../examples/assets/kenney-new-platformer-pack/sounds/sfx_jump.ogg"
        )
        .to_vec(),
    )
    .expect("OGG fixture should route");
    let mp3 = decode_sound_data(
        "examples/assets/komiku-poupi-adventures/adventure.mp3",
        include_bytes!("../../../../examples/assets/komiku-poupi-adventures/adventure.mp3")
            .to_vec(),
    )
    .expect("MP3 fixture should route");

    assert_payload_reaches_mixed_samples(config, 10, &wav.payload, "WAV fixture");
    assert_payload_reaches_mixed_samples(config, 11, &ogg.payload, "OGG fixture");
    assert_payload_reaches_mixed_samples(config, 12, &mp3.payload, "MP3 fixture");
}

#[test]
fn shared_platform_scene_audio_controls_reach_software_mixed_samples() {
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
    let backend = SoftwareAudioBackend::new(config.audio).expect("test backend");
    let mut audio = runtime
        .take_audio_with_backend(config.audio, Box::new(backend))
        .expect("software test audio");
    let mut host_effects = Vec::<HostEffect>::new();
    let mut resolver = InputResolver::new(&input_config);
    let mut host_input = HostInput::new(&input_config);
    let mut input = SampledInputs::empty_for_host_config(&input_config);
    let mut input_bindings = InputBindings::for_host_config(&input_config);

    let mut first_ctx = FrameContext {
        frame: 0,
        dt: Duration::ZERO,
        time: engine_core::FrameTime::default(),
        focused: true,
        input: &input,
        input_bindings: &mut input_bindings,
        rumble: &mut engine_core::Rumble::default(),
        render_stats: RenderStats::default(),
        assets: &mut assets,
        renderer: &mut renderer,
        audio: &mut audio,
        storage: &mut engine_core::Storage::default(),
        workers: &mut engine_core::Workers::default(),
        host_effects: &mut host_effects,
    };
    let mut adapter = GameAdapter::<platform_scene::PlatformScene>::new(&mut first_ctx)
        .expect("shared platform-scene should construct");
    drop(first_ctx);

    complete_audio_requests_from_files(&channels);
    prepare_audio_until_installed(&mut assets, &mut audio);

    // P1 holds left and taps A on a pad in slot 0.
    hold_pad(
        &mut host_input,
        &[ControllerButton::DpadLeft, ControllerButton::South],
    );

    let mut mix_buffer =
        vec![0; (config.audio.sample_rate / 30) as usize * config.audio.channels as usize];
    for frame in 1..=12 {
        host_input.sample_into(
            Duration::from_millis(frame * 100),
            engine_core::PointerInputSnapshot::default(),
            &input_bindings,
            &mut input,
        );
        resolver.resolve(&mut input);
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
            time: engine_core::FrameTime::default(),
            focused: true,
            input: &input,
            input_bindings: &mut input_bindings,
            rumble: &mut engine_core::Rumble::default(),
            render_stats: RenderStats::default(),
            assets: &mut assets,
            renderer: &mut renderer,
            audio: &mut audio,
            storage: &mut engine_core::Storage::default(),
            workers: &mut engine_core::Workers::default(),
            host_effects: &mut host_effects,
        };
        adapter.frame(&mut ctx).expect("example frame should run");
        drop(ctx);

        audio.fill(&mut mix_buffer);
        if mix_buffer.iter().any(|sample| sample.unsigned_abs() > 32) {
            return;
        }

        hold_pad(&mut host_input, &[ControllerButton::DpadLeft]);
    }

    panic!("shared platform-scene audio controls did not reach mixed output");
}

fn install_payload_for_test(
    backend: &mut SoftwareAudioBackend,
    sound_id: u64,
    payload: &SoundPayload,
) -> BackendSoundId {
    match backend
        .install_sound(sound_id, payload)
        .expect("fixture payload should install")
    {
        BackendInstall::Ready(sound) => sound,
        BackendInstall::Deferred => panic!("fixture found the decode queue full"),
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

fn assert_payload_reaches_mixed_samples(
    config: AudioConfig,
    sound_id: u64,
    payload: &SoundPayload,
    label: &str,
) {
    let mut backend = SoftwareAudioBackend::new(config).expect("test backend");
    let backend_id = install_payload_for_test(&mut backend, sound_id, payload);
    backend
        .play(backend_id, &PlayParams::default())
        .unwrap_or_else(|error| panic!("{label} should play: {error}"));

    let mut mix_buffer = vec![0; 4096];
    // The decoder runs on its own thread, and a stream sounds once it holds
    // a fill's worth (`holds_start`): wait for it by time, not by a count
    // of yields.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while std::time::Instant::now() < deadline {
        backend.fill(&mut mix_buffer);
        if mix_buffer.iter().any(|sample| sample.unsigned_abs() > 327) {
            return;
        }
        std::thread::yield_now();
    }

    panic!("{label} did not reach mixed output");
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

fn hold_pad(host_input: &mut HostInput, buttons: &[ControllerButton]) {
    let mut frame = HostControllerFrame::new();
    for &button in buttons {
        frame.set_button(button, true);
    }
    host_input.controller(ControllerSlot::from_index(0), frame, Duration::ZERO);
}

#[test]
fn invalid_mix_configuration_fails_before_allocating_or_spawning() {
    for config in [
        AudioConfig {
            sample_rate: 0,
            channels: 2,
        },
        AudioConfig {
            sample_rate: 384_001,
            channels: 2,
        },
        AudioConfig {
            sample_rate: 48_000,
            channels: 0,
        },
        AudioConfig {
            sample_rate: 48_000,
            channels: 33,
        },
    ] {
        assert!(SoftwareAudioBackend::new(config).is_err());
    }
}

#[test]
fn idle_backend_overwrites_output_with_silence() {
    let mut backend = SoftwareAudioBackend::new(AudioConfig {
        sample_rate: 48_000,
        channels: 2,
    })
    .unwrap();
    let mut samples = [1234; 1600];
    backend.fill(&mut samples);
    assert_eq!(samples, [0; 1600]);
}
