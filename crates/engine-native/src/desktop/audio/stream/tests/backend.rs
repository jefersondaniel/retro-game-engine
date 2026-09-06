//! Backend slot-budget, retirement retry, and warmed-allocation regressions.
//!
//! These tests exercise `NativeAudioBackend` integration while keeping device
//! output fake. Consumer ordering and standalone reaper behavior live elsewhere.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use engine_core::{
    AudioBackend, AudioConfig, BackendPlay, BackendPlaybackId, BackendSoundId, PlayParams,
};

use super::super::worker::{StreamWorkerReaper, MAX_STREAM_CHUNK_SAMPLES, MAX_STREAM_WORKERS};
use super::super::StreamedSound;
use super::{synthetic, test_retirement};
use crate::allocation_counter::count_allocations;
use crate::desktop::audio::output::NativeAudioDiagnosticsRecorder;
use crate::desktop::audio::{NativeAudioBackend, NativePlayback, NativeSound};

#[test]
fn stream_backend_retiring_state_retries_after_reaper_saturation() {
    let config = AudioConfig {
        sample_rate: 48_000,
        channels: 1,
    };
    let (mut backend, _output_consumer) = NativeAudioBackend::new_for_test(config, 64);
    backend.stream_worker_reaper =
        StreamWorkerReaper::start_for_test(1).expect("test reaper should start");
    let release = Arc::new(AtomicBool::new(false));
    let active = Arc::new(AtomicBool::new(false));
    let spawn_retiree = |mark_active: bool| {
        let release = Arc::clone(&release);
        let active = Arc::clone(&active);
        thread::spawn(move || {
            if mark_active {
                active.store(true, Ordering::Release);
            }
            while !release.load(Ordering::Acquire) {
                thread::park_timeout(Duration::from_millis(1));
            }
        })
    };
    backend
        .stream_worker_reaper
        .try_retire(test_retirement(0, spawn_retiree(true)))
        .unwrap_or_else(|_| panic!("active retirement should submit"));
    backend.stream_worker_slots[0] = true;
    while !active.load(Ordering::Acquire) {
        thread::yield_now();
    }
    let mut queued = test_retirement(1, spawn_retiree(false));
    loop {
        match backend.stream_worker_reaper.try_retire(queued) {
            Ok(()) => break,
            Err(returned) => {
                queued = returned;
                thread::yield_now();
            }
        }
    }
    backend.stream_worker_slots[1] = true;
    backend.stream_worker_slots[2] = true;
    backend.submit_stream_retirement(test_retirement(2, spawn_retiree(false)));

    assert!(backend.poll_playback_events().is_empty());
    assert!(backend.retiring_stream_workers[2].is_some());

    release.store(true, Ordering::Release);
    let deadline = Instant::now() + Duration::from_secs(2);
    while backend.stream_worker_slots.iter().any(|occupied| *occupied) {
        backend.poll_playback_events();
        assert!(Instant::now() < deadline, "retiring playback did not retry");
        thread::yield_now();
    }
    assert!(backend.retiring_stream_workers.iter().all(Option::is_none));
    backend.stream_worker_reaper.shutdown();
}

#[test]
fn stream_backend_caps_active_plus_retiring_workers_at_sixteen_until_join_ack() {
    let config = AudioConfig {
        sample_rate: 48_000,
        channels: 1,
    };
    let (mut backend, _output_consumer) = NativeAudioBackend::new_for_test(config, 64);
    backend.stream_worker_reaper =
        StreamWorkerReaper::start_for_test(1).expect("test reaper should start");
    let release = Arc::new(AtomicBool::new(false));
    let entered = Arc::new(AtomicBool::new(false));
    let retiree_release = Arc::clone(&release);
    let retiree_entered = Arc::clone(&entered);
    backend.stream_worker_slots[0] = true;
    backend
        .stream_worker_reaper
        .try_retire(test_retirement(
            0,
            thread::spawn(move || {
                retiree_entered.store(true, Ordering::Release);
                while !retiree_release.load(Ordering::Acquire) {
                    thread::park_timeout(Duration::from_millis(1));
                }
            }),
        ))
        .unwrap_or_else(|_| panic!("budget retiree should submit"));
    while !entered.load(Ordering::Acquire) {
        thread::yield_now();
    }

    let bytes = include_bytes!(
        "../../../../../../../examples/assets/komiku-poupi-adventures/adventure.mp3"
    );
    let sound_id = backend.install_streamed_mp3(200, Arc::from(&bytes[..]));
    let mut playbacks = Vec::new();
    for _ in 1..MAX_STREAM_WORKERS {
        let BackendPlay::Started(playback) = backend
            .play(sound_id, &PlayParams::default())
            .expect("first fifteen streamed workers should fit beside one retiree")
        else {
            panic!("native streamed playback should start");
        };
        playbacks.push(playback);
    }
    let capacity_reason = match backend
        .play(sound_id, &PlayParams::default())
        .expect("capacity is a deferred backend outcome")
    {
        BackendPlay::Deferred(reason) => reason,
        _ => panic!("seventeenth active-or-retiring worker must be deferred"),
    };
    assert!(capacity_reason.to_string().contains("all 16"));
    assert!(capacity_reason
        .to_string()
        .contains("active or shutting down"));

    let stopped = playbacks.pop().unwrap();
    backend.stop(stopped);
    let still_retiring = match backend
        .play(sound_id, &PlayParams::default())
        .expect("retiring capacity is a deferred backend outcome")
    {
        BackendPlay::Deferred(reason) => reason,
        _ => panic!("stopped worker must keep its slot until join acknowledgement"),
    };
    assert!(still_retiring.to_string().contains("all 16"));

    release.store(true, Ordering::Release);
    let deadline = Instant::now() + Duration::from_secs(2);
    let replacement = loop {
        backend.poll_playback_events();
        match backend.play(sound_id, &PlayParams::default()) {
            Ok(BackendPlay::Started(playback)) => break playback,
            Ok(BackendPlay::Deferred(_)) => {
                assert!(
                    Instant::now() < deadline,
                    "joined slot was not acknowledged"
                );
                thread::yield_now();
            }
            Ok(BackendPlay::Suppressed) => panic!("native playback cannot be suppressed"),
            Err(error) => panic!("native backend unexpectedly failed playback: {error}"),
        }
    };

    for playback in playbacks {
        backend.stop(playback);
    }
    backend.stop(replacement);
}

#[test]
fn stream_backend_warmed_fill_recycles_and_completes_without_allocating() {
    let config = AudioConfig {
        sample_rate: 48_000,
        channels: 1,
    };
    let (mut backend, _output_consumer) = NativeAudioBackend::new_for_test(config, 256);
    backend.sounds.insert(
        BackendSoundId::new(1),
        NativeSound::StreamedMp3(StreamedSound::mp3(
            Arc::from([]),
            NativeAudioDiagnosticsRecorder::default(),
        )),
    );
    let mut transports = Vec::new();
    for index in 0..MAX_STREAM_WORKERS {
        let playback_id = BackendPlaybackId::new(77 + index as u64);
        let (playback, transport) = synthetic(PlayParams::default());
        backend.reserve_playback_scratch();
        backend
            .playbacks
            .insert(playback_id, NativePlayback::Streamed(playback));
        let mut chunk = Vec::with_capacity(MAX_STREAM_CHUNK_SAMPLES);
        chunk.resize(64, 5);
        transport.chunk(48_000, 1, chunk);
        transport.end();
        transports.push(transport);
    }
    let mut output = [0; 64];

    let allocations = count_allocations(|| {
        backend.fill(&mut output);
        backend.fill(&mut output);
    });

    assert_eq!(allocations, 0);
    assert!(output.iter().all(|sample| *sample == 0));
    assert_eq!(backend.playback_events.len(), MAX_STREAM_WORKERS);
    assert!(backend.playbacks.is_empty());
    for transport in transports {
        assert_eq!(
            transport.recycled.try_recv().unwrap().capacity(),
            MAX_STREAM_CHUNK_SAMPLES
        );
    }
}
