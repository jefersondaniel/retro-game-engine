//! Streamed-audio regression suite organized by protocol responsibility.
//!
//! Consumer state, worker behavior, retirement, and backend integration live in
//! cohesive child modules. This root keeps only fixtures shared across more than
//! one area so individual test files remain readable.

mod backend;
mod consumer;
mod corruption;
mod differential;
mod retirement;
mod start;
mod worker;

use std::sync::atomic::AtomicBool;
use std::sync::mpsc;
use std::thread;

use engine_core::{BackendSoundId, PlayParams};

use super::worker::{self as stream_worker, DecodePassOutcome, RetiredStreamWorker, Retirement};
use super::{MixFormat, StreamedPlayback};

const MONO_FORMAT: MixFormat = MixFormat {
    sample_rate: 48_000,
    channels: 1,
};

fn synthetic(params: PlayParams) -> (StreamedPlayback, stream_worker::SyntheticStreamTransport) {
    StreamedPlayback::synthetic(BackendSoundId::new(1), params)
}

fn retirement(playback: StreamedPlayback) -> Retirement {
    let (slot, worker) = playback
        .begin_retire()
        .expect("real playback owns one worker");
    Retirement { slot, worker }
}

fn test_retirement(slot: usize, handle: thread::JoinHandle<()>) -> Retirement {
    Retirement {
        slot,
        worker: RetiredStreamWorker::from_test_handle(handle),
    }
}

fn emit_driver_chunk(
    generation: u64,
    cancelled: &AtomicBool,
    messages: &mpsc::SyncSender<stream_worker::StreamMessage>,
    recycle: &mpsc::Receiver<Vec<i16>>,
    samples: &[i16],
) -> anyhow::Result<DecodePassOutcome> {
    let Some(mut chunk) = stream_worker::wait_for_recycled_buffer_for_test(recycle, cancelled)
    else {
        return Ok(DecodePassOutcome::Cancelled);
    };
    chunk.extend_from_slice(samples);
    messages
        .send(stream_worker::StreamMessage::Chunk(
            stream_worker::StreamChunk {
                generation,
                sample_rate: 48_000,
                channels: 1,
                samples: chunk,
            },
        ))
        .map_err(|_| anyhow::anyhow!("test stream consumer disconnected"))?;
    Ok(DecodePassOutcome::EndOfFile { produced_pcm: true })
}
