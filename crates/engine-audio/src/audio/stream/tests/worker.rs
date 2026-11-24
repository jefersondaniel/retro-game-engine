//! Persistent worker restart, cancellation, decode, and ownership regressions.
//!
//! These tests exercise real worker threads through the codec-independent driver
//! seam or committed MP3 fixtures. Reaper queue policy and backend slot accounting
//! remain in their dedicated sibling modules.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{mpsc, Arc};
use std::thread;
use std::time::{Duration, Instant};

use engine_core::{BackendSoundId, LoopRegion, PlayParams};

use super::super::worker::{
    self as stream_worker, DecodePassOutcome, StreamWorker, StreamWorkerReaper,
    MAX_STREAM_CHUNK_SAMPLES, STREAM_CHUNK_BUFFER_COUNT, STREAM_RING_CHUNKS,
};
use super::super::{MixFormat, StreamCodec, StreamConsumerState, StreamedPlayback, StreamedSound};
use super::{emit_driver_chunk, retirement, synthetic, MONO_FORMAT};
use crate::diagnostics::StreamDiagnosticsRecorder;

#[test]
fn late_loop_real_worker_restarts_the_injected_driver_on_the_same_thread() {
    let passes = Arc::new(AtomicUsize::new(0));
    let restarted_sent = Arc::new(AtomicBool::new(false));
    let driver_passes = Arc::clone(&passes);
    let driver_restarted_sent = Arc::clone(&restarted_sent);
    let driver = Arc::new(move |pass: &stream_worker::DecodePass<'_>| {
        let generation = pass.generation;
        let cancelled = pass.cancelled;
        let messages = pass.messages;
        let recycle = pass.recycle;

        let pass = driver_passes.fetch_add(1, Ordering::AcqRel);
        let samples: &[i16] = if pass == 0 { &[1, 2, 3, 4] } else { &[9, 10] };
        let outcome = emit_driver_chunk(generation, cancelled, messages, recycle, samples)?;
        if pass > 0 {
            driver_restarted_sent.store(true, Ordering::Release);
        }
        Ok(outcome)
    });
    let stream_worker = StreamWorker::start_with_driver(
        Arc::from([]),
        false,
        None,
        StreamDiagnosticsRecorder::default(),
        driver,
    )
    .expect("injected stream worker should start");
    let mut playback = StreamedPlayback::with_worker(
        BackendSoundId::new(1),
        PlayParams::default(),
        0,
        stream_worker,
    );
    let deadline = Instant::now() + Duration::from_secs(2);
    while !matches!(playback.consumer_state, StreamConsumerState::Ended) {
        playback.mix_into(&mut [], MONO_FORMAT);
        assert!(Instant::now() < deadline, "first decode pass did not end");
        thread::yield_now();
    }
    let mut first = [0; 2];
    playback.mix_into(&mut first, MONO_FORMAT);
    assert_eq!(first, [1, 2]);

    playback.set_params(PlayParams::default().looped());
    while !restarted_sent.load(Ordering::Acquire) {
        assert!(Instant::now() < deadline, "restarted PCM was not sent");
        thread::yield_now();
    }
    let mut restarted = [0; 4];
    playback.mix_into(&mut restarted, MONO_FORMAT);
    assert_eq!(restarted, [3, 4, 9, 10]);
    let pass_count = passes.load(Ordering::Acquire);
    let worker_counts = playback.worker_counts();

    let mut reaper = StreamWorkerReaper::start().expect("stream reaper should start");
    assert!(reaper.retire_blocking(retirement(playback)).is_ok());
    reaper.shutdown();
    assert!(pass_count >= 2);
    assert_eq!(worker_counts, (1, 1, 1));
}

#[test]
fn late_loop_disable_after_restart_begins_discards_restart_pcm() {
    let passes = Arc::new(AtomicUsize::new(0));
    let second_pass_entered = Arc::new(AtomicBool::new(false));
    let release_restart_pcm = Arc::new(AtomicBool::new(false));
    let restart_pcm_sent = Arc::new(AtomicBool::new(false));
    let driver_passes = Arc::clone(&passes);
    let driver_entered = Arc::clone(&second_pass_entered);
    let driver_release = Arc::clone(&release_restart_pcm);
    let driver_sent = Arc::clone(&restart_pcm_sent);
    let driver = Arc::new(move |pass: &stream_worker::DecodePass<'_>| {
        let generation = pass.generation;
        let cancelled = pass.cancelled;
        let messages = pass.messages;
        let recycle = pass.recycle;

        if driver_passes.fetch_add(1, Ordering::AcqRel) == 0 {
            return emit_driver_chunk(generation, cancelled, messages, recycle, &[1, 2, 3, 4]);
        }
        driver_entered.store(true, Ordering::Release);
        while !driver_release.load(Ordering::Acquire) {
            thread::park_timeout(Duration::from_millis(1));
        }
        let outcome = emit_driver_chunk(generation, cancelled, messages, recycle, &[9, 10])?;
        driver_sent.store(true, Ordering::Release);
        Ok(outcome)
    });
    let stream_worker = StreamWorker::start_with_driver(
        Arc::from([]),
        false,
        None,
        StreamDiagnosticsRecorder::default(),
        driver,
    )
    .expect("injected stream worker should start");
    let mut playback = StreamedPlayback::with_worker(
        BackendSoundId::new(1),
        PlayParams::default(),
        0,
        stream_worker,
    );
    let deadline = Instant::now() + Duration::from_secs(2);
    while !matches!(playback.consumer_state, StreamConsumerState::Ended) {
        playback.mix_into(&mut [], MONO_FORMAT);
        assert!(Instant::now() < deadline, "first decode pass did not end");
        thread::yield_now();
    }
    let mut first = [0; 2];
    playback.mix_into(&mut first, MONO_FORMAT);
    assert_eq!(first, [1, 2]);
    playback.set_params(PlayParams::default().looped());
    while !second_pass_entered.load(Ordering::Acquire) {
        assert!(Instant::now() < deadline, "restart pass did not begin");
        thread::yield_now();
    }
    playback.set_params(PlayParams::default());
    assert!(matches!(
        playback.consumer_state,
        StreamConsumerState::Ended
    ));
    release_restart_pcm.store(true, Ordering::Release);
    while !restart_pcm_sent.load(Ordering::Acquire) {
        assert!(Instant::now() < deadline, "restart PCM was not sent");
        thread::yield_now();
    }
    let mut tail = [0; 4];
    assert!(playback.mix_into(&mut tail, MONO_FORMAT));
    assert_eq!(tail, [3, 4, 0, 0]);

    let mut reaper = StreamWorkerReaper::start().expect("stream reaper should start");
    assert!(reaper.retire_blocking(retirement(playback)).is_ok());
    reaper.shutdown();
}

#[test]
fn stream_worker_wake_is_capacity_one_and_authoritative_atomics_win() {
    let (mut playback, transport) = synthetic(PlayParams::default());

    playback.set_params(PlayParams::default().looped());
    playback.set_params(PlayParams::default());
    playback.set_params(PlayParams::default().looped());
    transport.cancel();

    assert!(transport.looping());
    assert!(transport.cancelled());
    assert_eq!(transport.wake_count(), 1);
}

#[test]
fn stream_worker_cancel_escapes_when_all_four_buffers_await_recycle() {
    let (_recycle_tx, recycle_rx) = mpsc::sync_channel::<Vec<i16>>(STREAM_CHUNK_BUFFER_COUNT);
    let cancelled = Arc::new(AtomicBool::new(false));
    let worker_cancelled = Arc::clone(&cancelled);
    let entered = Arc::new(AtomicBool::new(false));
    let worker_entered = Arc::clone(&entered);
    let waiter = thread::spawn(move || {
        worker_entered.store(true, Ordering::Release);
        stream_worker::wait_for_recycled_buffer_for_test(&recycle_rx, &worker_cancelled)
    });
    while !entered.load(Ordering::Acquire) {
        thread::yield_now();
    }

    cancelled.store(true, Ordering::Release);
    assert!(waiter.join().expect("recycle waiter should exit").is_none());
}

#[test]
fn stream_worker_real_thread_cancel_escapes_after_four_in_flight_buffers() {
    let waiting_for_recycle = Arc::new(AtomicBool::new(false));
    let driver_waiting = Arc::clone(&waiting_for_recycle);
    let driver = Arc::new(move |pass: &stream_worker::DecodePass<'_>| {
        let generation = pass.generation;
        let cancelled = pass.cancelled;
        let messages = pass.messages;
        let recycle = pass.recycle;

        for sample in 0..STREAM_CHUNK_BUFFER_COUNT {
            let outcome = emit_driver_chunk(
                generation,
                cancelled,
                messages,
                recycle,
                &[sample as i16 + 1],
            )?;
            debug_assert!(matches!(outcome, DecodePassOutcome::EndOfFile { .. }));
        }
        driver_waiting.store(true, Ordering::Release);
        let Some(_fifth) = stream_worker::wait_for_recycled_buffer_for_test(recycle, cancelled)
        else {
            return Ok(DecodePassOutcome::Cancelled);
        };
        anyhow::bail!("fifth buffer unexpectedly became available")
    });
    let stream_worker = StreamWorker::start_with_driver(
        Arc::from([]),
        false,
        None,
        StreamDiagnosticsRecorder::default(),
        driver,
    )
    .expect("injected stream worker should start");
    let playback = StreamedPlayback::with_worker(
        BackendSoundId::new(1),
        PlayParams::default(),
        0,
        stream_worker,
    );
    let deadline = Instant::now() + Duration::from_secs(2);
    while !waiting_for_recycle.load(Ordering::Acquire) {
        assert!(
            Instant::now() < deadline,
            "worker did not exhaust recycle buffers"
        );
        thread::yield_now();
    }

    let counts = playback.worker_counts_handle();
    let mut reaper = StreamWorkerReaper::start().expect("stream reaper should start");
    assert!(reaper.retire_blocking(retirement(playback)).is_ok());
    reaper.shutdown();
    assert_eq!(counts.snapshot(), (1, 0, 1));
}

#[test]
fn stream_worker_zero_output_loop_pass_is_terminal_without_spin() {
    let passes = Arc::new(AtomicUsize::new(0));
    let driver_passes = Arc::clone(&passes);
    let driver = Arc::new(move |_: &stream_worker::DecodePass<'_>| {
        driver_passes.fetch_add(1, Ordering::AcqRel);
        Ok(DecodePassOutcome::EndOfFile {
            produced_pcm: false,
        })
    });
    let stream_worker = StreamWorker::start_with_driver(
        Arc::from([]),
        true,
        None,
        StreamDiagnosticsRecorder::default(),
        driver,
    )
    .expect("injected stream worker should start");
    let mut playback = StreamedPlayback::with_worker(
        BackendSoundId::new(1),
        PlayParams::default().looped(),
        0,
        stream_worker,
    );
    let deadline = Instant::now() + Duration::from_secs(2);
    while !playback.mix_into(&mut [], MONO_FORMAT) {
        assert!(
            Instant::now() < deadline,
            "zero-output pass was not terminal"
        );
        thread::yield_now();
    }
    assert!(playback
        .failure_message()
        .is_some_and(|error| error.contains("without producing PCM")));
    assert_eq!(passes.load(Ordering::Acquire), 1);

    let mut reaper = StreamWorkerReaper::start().expect("stream reaper should start");
    assert!(reaper.retire_blocking(retirement(playback)).is_ok());
    reaper.shutdown();
}

#[test]
fn stream_worker_drop_fallback_cancels_and_reports_unmoved_ownership() {
    let entered = Arc::new(AtomicBool::new(false));
    let exited = Arc::new(AtomicBool::new(false));
    let driver_entered = Arc::clone(&entered);
    let driver_exited = Arc::clone(&exited);
    let driver = Arc::new(move |pass: &stream_worker::DecodePass<'_>| {
        let cancelled = pass.cancelled;

        driver_entered.store(true, Ordering::Release);
        while !cancelled.load(Ordering::Acquire) {
            thread::park_timeout(Duration::from_millis(1));
        }
        driver_exited.store(true, Ordering::Release);
        Ok(DecodePassOutcome::Cancelled)
    });
    let stream_worker = StreamWorker::start_with_driver(
        Arc::from([]),
        false,
        None,
        StreamDiagnosticsRecorder::default(),
        driver,
    )
    .expect("injected stream worker should start");
    while !entered.load(Ordering::Acquire) {
        thread::yield_now();
    }

    let misuse = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| drop(stream_worker)));
    if cfg!(debug_assertions) {
        assert!(
            misuse.is_err(),
            "debug builds must report unmoved worker ownership"
        );
    } else {
        assert!(
            misuse.is_ok(),
            "release builds should apply the nonblocking fallback"
        );
    }
    let deadline = Instant::now() + Duration::from_secs(2);
    while !exited.load(Ordering::Acquire) {
        assert!(
            Instant::now() < deadline,
            "drop fallback did not cancel worker"
        );
        thread::yield_now();
    }
}

#[test]
fn stream_worker_real_playback_keeps_one_worker_across_loop_updates() {
    let bytes =
        include_bytes!("../../../../../../examples/assets/komiku-poupi-adventures/adventure.mp3");
    let sound = StreamedSound::mp3(Arc::from(&bytes[..]), StreamDiagnosticsRecorder::default());
    let mut playback = sound
        .play(BackendSoundId::new(9), PlayParams::default(), 0)
        .expect("stream worker should start");
    let deadline = Instant::now() + Duration::from_secs(2);
    while playback.worker_counts().0 == 0 {
        assert!(Instant::now() < deadline, "stream worker did not start");
        thread::yield_now();
    }

    for index in 0..100 {
        let params = if index % 2 == 0 {
            PlayParams::default().looped()
        } else {
            PlayParams::default()
        };
        playback.set_params(params);
    }
    assert_eq!(playback.worker_counts(), (1, 1, 1));

    let mut reaper = StreamWorkerReaper::start().expect("stream reaper should start");
    assert!(reaper.retire_blocking(retirement(playback)).is_ok());
    reaper.shutdown();
}

#[test]
fn stream_worker_repeated_loop_stop_play_leaves_no_live_workers() {
    let bytes =
        include_bytes!("../../../../../../examples/assets/komiku-poupi-adventures/adventure.mp3");
    let sound = StreamedSound::mp3(Arc::from(&bytes[..]), StreamDiagnosticsRecorder::default());
    let mut reaper = StreamWorkerReaper::start().expect("stream reaper should start");
    let mut counts = Vec::new();

    for playback_id in 0..8 {
        let mut playback = sound
            .play(
                BackendSoundId::new(playback_id),
                PlayParams::default(),
                playback_id as usize,
            )
            .expect("stream worker should start");
        let deadline = Instant::now() + Duration::from_secs(2);
        while playback.worker_counts().0 == 0 {
            assert!(Instant::now() < deadline, "stream worker did not start");
            thread::yield_now();
        }
        playback.set_params(PlayParams::default().looped());
        playback.set_params(PlayParams::default());
        counts.push(playback.worker_counts_handle());
        assert!(reaper.retire_blocking(retirement(playback)).is_ok());
    }

    reaper.shutdown();
    for count in counts {
        assert_eq!(count.snapshot(), (1, 0, 1));
    }
}

#[test]
fn stream_worker_decode_failure_is_terminal_and_updates_diagnostics() {
    let diagnostics = StreamDiagnosticsRecorder::default();
    let reader = diagnostics.reader();
    let sound = StreamedSound::mp3(Arc::from([0_u8; 4]), diagnostics);
    let mut playback = sound
        .play(BackendSoundId::new(4), PlayParams::default().looped(), 0)
        .expect("stream worker should start");
    let deadline = Instant::now() + Duration::from_secs(2);
    let mut output = [0; 8];
    while !playback.mix_into(&mut output, MONO_FORMAT) {
        assert!(Instant::now() < deadline, "decode failure did not arrive");
        thread::yield_now();
    }

    assert!(playback.failure_message().is_some());
    assert_eq!(reader.snapshot().stream_errors, 1);
    let mut reaper = StreamWorkerReaper::start().expect("stream reaper should start");
    assert!(reaper.retire_blocking(retirement(playback)).is_ok());
    reaper.shutdown();
}

#[test]
fn streamed_mp3_mixes_without_retaining_full_decoded_file() {
    let bytes =
        include_bytes!("../../../../../../examples/assets/komiku-poupi-adventures/adventure.mp3");
    let sound = StreamedSound::mp3(Arc::from(&bytes[..]), StreamDiagnosticsRecorder::default());
    let mut playback = sound
        .play(BackendSoundId::new(1), PlayParams::default(), 0)
        .expect("stream worker should start");
    let format = super::super::MixFormat {
        sample_rate: 48_000,
        channels: 2,
    };
    let mut output = vec![0; 48_000];

    // The decoder runs on its own thread, and a stream sounds once it holds
    // a fill's worth (`holds_start`): wait for it by time, not by a count
    // of yields.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while std::time::Instant::now() < deadline {
        if playback.mix_into(&mut output, format) {
            break;
        }
        if output.iter().any(|sample| *sample != 0) {
            assert!(playback.source_samples.len() <= MAX_STREAM_CHUNK_SAMPLES * STREAM_RING_CHUNKS);
            let mut reaper = StreamWorkerReaper::start().expect("stream reaper should start");
            assert!(reaper.retire_blocking(retirement(playback)).is_ok());
            reaper.shutdown();
            return;
        }
        thread::yield_now();
    }

    panic!("streamed MP3 did not produce non-zero samples");
}

#[test]
fn streamed_ogg_plays_its_intro_then_repeats_the_loop_region() {
    let bytes = include_bytes!(
        "../../../../../../examples/assets/audio-formats/komiku-adventure-excerpt.ogg"
    );
    let bytes: Arc<[u8]> = Arc::from(&bytes[..]);
    let format = MixFormat {
        sample_rate: 22_050,
        channels: 1,
    };
    let mix_all = |params: PlayParams, frames: usize| {
        let sound = StreamedSound::new(
            Arc::clone(&bytes),
            StreamCodec::Ogg,
            StreamDiagnosticsRecorder::default(),
        );
        let mut playback = sound
            .play(BackendSoundId::new(1), params, 0)
            .expect("stream worker should start");
        let deadline = Instant::now() + Duration::from_secs(10);
        let mut output = Vec::with_capacity(frames);
        let mut block = [0_i32; 256];
        while output.len() < frames {
            // Mix only blocks the ring already holds, so no underrun gap
            // lands in the output.
            playback.mix_into(&mut [], format);
            let wanted = block.len().min(frames - output.len());
            if playback.available_frames() > wanted {
                block.fill(0);
                playback.mix_into(&mut block[..wanted], format);
                output.extend(block[..wanted].iter().map(|sample| *sample as i16));
            }
            assert!(Instant::now() < deadline, "stream did not keep up");
            thread::yield_now();
        }
        let mut reaper = StreamWorkerReaper::start().expect("stream reaper should start");
        assert!(reaper.retire_blocking(retirement(playback)).is_ok());
        reaper.shutdown();
        output
    };

    let whole = mix_all(PlayParams::default(), 60_000);
    let region = LoopRegion::frames(40_000..41_000).expect("valid region");
    let looped = mix_all(PlayParams::default().loop_region(region), 43_500);
    assert_eq!(looped[..41_000], whole[..41_000]);
    for repeat in [41_000, 42_000] {
        assert_eq!(looped[repeat..repeat + 1_000], whole[40_000..41_000]);
    }
    assert_eq!(looped[43_000..], whole[40_000..40_500]);
}

#[test]
fn a_looping_streamed_ogg_with_text_after_its_last_page_keeps_looping() {
    // Text a download appended after the last page must not end a looping
    // stream: the voice plays the sound, then its loop, without failing.
    let mut bytes = include_bytes!(
        "../../../../../../examples/assets/audio-formats/komiku-adventure-excerpt.ogg"
    )
    .to_vec();
    bytes.extend_from_slice(b"<br />\n<b>Warning</b>: text appended by a download<br />\n");
    let sound = StreamedSound::new(
        Arc::from(bytes),
        StreamCodec::Ogg,
        StreamDiagnosticsRecorder::default(),
    );
    let mut playback = sound
        .play(BackendSoundId::new(1), PlayParams::default().looped(), 0)
        .expect("stream worker should start");
    let format = MixFormat {
        sample_rate: 22_050,
        channels: 1,
    };
    // Twice the sound's 66,150 frames: the second half comes from the loop.
    let mut mixed = 0;
    let mut block = [0_i32; 1_024];
    let deadline = Instant::now() + Duration::from_secs(10);
    while mixed < 2 * 66_150 {
        playback.mix_into(&mut [], format);
        if playback.available_frames() > block.len() {
            assert!(!playback.mix_into(&mut block, format), "the stream ended");
            mixed += block.len();
        }
        assert!(
            playback.failure_message().is_none(),
            "the stream failed: {:?}",
            playback.failure_message()
        );
        assert!(Instant::now() < deadline, "stream did not keep up");
        thread::yield_now();
    }
    let mut reaper = StreamWorkerReaper::start().expect("stream reaper should start");
    assert!(reaper.retire_blocking(retirement(playback)).is_ok());
    reaper.shutdown();
}

#[test]
fn a_decoder_panic_fails_the_stream_with_its_message() {
    let diagnostics = StreamDiagnosticsRecorder::default();
    let reader = diagnostics.reader();
    let driver: Arc<stream_worker::DecodePassDriver> = Arc::new(|_pass| panic!("decoder bug"));
    let stream_worker =
        StreamWorker::start_with_driver(Arc::from([]), true, None, diagnostics, driver)
            .expect("injected stream worker should start");
    let mut playback = StreamedPlayback::with_worker(
        BackendSoundId::new(1),
        PlayParams::default().looped(),
        0,
        stream_worker,
    );
    let deadline = Instant::now() + Duration::from_secs(2);
    let mut output = [0; 8];
    while !playback.mix_into(&mut output, MONO_FORMAT) {
        assert!(Instant::now() < deadline, "the failure did not arrive");
        thread::yield_now();
    }

    let message = playback.failure_message().expect("the stream failed");
    assert!(
        message.contains("panicked") && message.contains("decoder bug"),
        "{message}"
    );
    assert_eq!(reader.snapshot().stream_errors, 1);
    let mut reaper = StreamWorkerReaper::start().expect("stream reaper should start");
    assert!(reaper.retire_blocking(retirement(playback)).is_ok());
    reaper.shutdown();
}

#[test]
fn a_looping_ogg_walks_its_pages_once_however_often_it_wraps() {
    use crate::audio::decoder::ogg_vorbis::page_walks;
    let bytes: Arc<[u8]> = Arc::from(
        &include_bytes!(
            "../../../../../../examples/assets/audio-formats/komiku-adventure-31s-8000-mono.ogg"
        )[..],
    );
    page_walks::reset(&bytes);
    let sound = StreamedSound::new(
        Arc::clone(&bytes),
        StreamCodec::Ogg,
        StreamDiagnosticsRecorder::default(),
    );
    // A one-second loop near the start of a 31 s file, eight wraps.
    let region = LoopRegion::frames(1_000..9_000).expect("valid region");
    let mut playback = sound
        .play(
            BackendSoundId::new(1),
            PlayParams::default().loop_region(region),
            0,
        )
        .expect("stream worker should start");
    let format = MixFormat {
        sample_rate: 8_000,
        channels: 1,
    };
    let mut mixed = 0;
    let mut block = [0_i32; 256];
    let deadline = Instant::now() + Duration::from_secs(20);
    while mixed < 9_000 + 8 * 8_000 {
        playback.mix_into(&mut [], format);
        if playback.available_frames() > block.len() {
            playback.mix_into(&mut block, format);
            mixed += block.len();
        }
        assert!(playback.failure_message().is_none());
        assert!(Instant::now() < deadline, "stream did not keep up");
        thread::yield_now();
    }
    let mut reaper = StreamWorkerReaper::start().expect("stream reaper should start");
    assert!(reaper.retire_blocking(retirement(playback)).is_ok());
    reaper.shutdown();
    assert!(
        page_walks::of(&bytes) <= 1,
        "{} walks over the pages",
        page_walks::of(&bytes)
    );
}

#[test]
fn a_loop_inside_the_first_audio_page_checks_no_page_past_it() {
    use crate::audio::decoder::ogg_vorbis::page_walks;
    let bytes: Arc<[u8]> = Arc::from(
        &include_bytes!(
            "../../../../../../examples/assets/audio-formats/komiku-adventure-31s-8000-mono.ogg"
        )[..],
    );
    page_walks::reset(&bytes);
    // Where the first audio page (the first with a granule position) ends.
    let mut first_audio_page_end = 0;
    while first_audio_page_end + 27 <= bytes.len() {
        let at = first_audio_page_end;
        let segments = usize::from(bytes[at + 26]);
        let body: usize = bytes[at + 27..at + 27 + segments]
            .iter()
            .map(|size| usize::from(*size))
            .sum();
        first_audio_page_end += 27 + segments + body;
        if i64::from_le_bytes(bytes[at + 6..at + 14].try_into().unwrap()) > 0 {
            break;
        }
    }
    let sound = StreamedSound::new(
        Arc::clone(&bytes),
        StreamCodec::Ogg,
        StreamDiagnosticsRecorder::default(),
    );
    let region = LoopRegion::frames(1..65).expect("valid region");
    let mut playback = sound
        .play(
            BackendSoundId::new(1),
            PlayParams::default().loop_region(region),
            0,
        )
        .expect("stream worker should start");
    let format = MixFormat {
        sample_rate: 8_000,
        channels: 1,
    };
    // Past the first wrap and many more.
    let mut mixed = 0;
    let mut block = [0_i32; 256];
    let deadline = Instant::now() + Duration::from_secs(20);
    while mixed < 2_048 {
        playback.mix_into(&mut [], format);
        if playback.available_frames() > block.len() {
            playback.mix_into(&mut block, format);
            mixed += block.len();
        }
        assert!(playback.failure_message().is_none());
        assert!(Instant::now() < deadline, "stream did not keep up");
        thread::yield_now();
    }
    let mut reaper = StreamWorkerReaper::start().expect("stream reaper should start");
    assert!(reaper.retire_blocking(retirement(playback)).is_ok());
    reaper.shutdown();
    let checked = page_walks::bytes_checked(&bytes);
    assert!(
        checked <= first_audio_page_end,
        "{checked} bytes checked, the first audio page ends at {first_audio_page_end} of {}",
        bytes.len()
    );
}
