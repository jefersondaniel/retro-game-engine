//! Sound: the engine's mix, handed to the system by a thread of its own.
//!
//! `sceAudioOutOutput` takes a block of fixed length and returns once the
//! block before it has played, so it needs a thread. The engine mixes on the
//! game thread (ADR 0022): once a frame, `pump` mixes enough to bring the
//! queue between the two back to 50 ms, as the desktop host keeps. A frame
//! that runs long eats into the queue; if it runs dry the thread plays
//! silence and carries on.
//!
//! The music port at 44.1 kHz in blocks of 512, at the thread's ordinary
//! priority, is what a Godot port found clean on a console, after 48 kHz in
//! blocks of 2048 crackled there. So every game is mixed at that rate:
//! <https://github.com/WolffsRoom/godot4-psvita/blob/45b0181/platform/vita/AUDIO_BACKEND.md>

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;

use anyhow::Result;
use engine_core::{log, Audio, AudioConfig};

use crate::sys::{self, check};

const SAMPLE_RATE: u32 = 44_100;
/// Sound kept queued ahead of the device: 50 ms.
const TARGET_FRAMES: usize = SAMPLE_RATE as usize / 20;
/// Frames in a block, a multiple of 64: about 12 ms.
const BLOCK_FRAMES: usize = 512;

type Queue = Mutex<VecDeque<i16>>;

pub(crate) struct Output {
    queue: Arc<Queue>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    channels: usize,
    scratch: Vec<i16>,
}

fn lock(queue: &Queue) -> std::sync::MutexGuard<'_, VecDeque<i16>> {
    queue.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Output {
    /// The output, and the format to mix in: 44.1 kHz, mono if that is what
    /// the game mixes, otherwise stereo.
    pub(crate) fn open(config: AudioConfig) -> (Self, AudioConfig) {
        let format = AudioConfig {
            sample_rate: SAMPLE_RATE,
            channels: config.channels.clamp(1, 2),
        };
        if format != config {
            log::info!(
                "audio: mixing at {} Hz, {} channels (the game asks for {} Hz, {})",
                format.sample_rate,
                format.channels,
                config.sample_rate,
                config.channels
            );
        }
        let channels = format.channels as usize;
        let queue = Arc::new(Queue::default());
        let stop = Arc::new(AtomicBool::new(false));
        let thread = Port::open(channels).and_then(|port| {
            let (queue, stop) = (queue.clone(), stop.clone());
            Ok(std::thread::Builder::new()
                .name("rge-audio".into())
                .spawn(move || port.play(&queue, &stop))?)
        });
        let output = Self {
            queue,
            stop,
            thread: thread
                .inspect_err(|error| log::warn!("audio: no sound ({error:#})"))
                .ok(),
            channels,
            scratch: vec![0; TARGET_FRAMES * channels],
        };
        (output, format)
    }

    /// Mix this frame's sound.
    pub(crate) fn pump(&mut self, audio: &mut Audio, frame_seconds: f32) {
        // The thread ends early if the device fails.
        let playing = self
            .thread
            .as_ref()
            .is_some_and(|thread| !thread.is_finished());
        let missing = if playing {
            TARGET_FRAMES.saturating_sub(lock(&self.queue).len() / self.channels)
        } else {
            // No device: mix at the pace of the game, so sounds still end.
            ((frame_seconds * SAMPLE_RATE as f32) as usize).min(TARGET_FRAMES)
        };
        if missing == 0 {
            return;
        }
        let samples = &mut self.scratch[..missing * self.channels];
        audio.fill(samples);
        if playing {
            lock(&self.queue).extend(samples.iter());
        }
    }
}

impl Drop for Output {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            // It returns within a block; a panic in it was printed already.
            let _ = thread.join();
        }
    }
}

struct Port {
    port: i32,
    channels: usize,
}

impl Port {
    fn open(channels: usize) -> Result<Self> {
        let mode = if channels == 1 {
            sys::AUDIO_MONO
        } else {
            sys::AUDIO_STEREO
        };
        // SAFETY: takes numbers only.
        let port = check("sceAudioOutOpenPort", unsafe {
            sys::sceAudioOutOpenPort(
                sys::AUDIO_PORT_MUSIC,
                BLOCK_FRAMES as i32,
                SAMPLE_RATE as i32,
                mode,
            )
        })?;
        Ok(Self { port, channels })
    }

    fn play(&self, queue: &Queue, stop: &AtomicBool) {
        // The device reads a block while the next is filled.
        let mut blocks = [
            vec![0i16; BLOCK_FRAMES * self.channels],
            vec![0i16; BLOCK_FRAMES * self.channels],
        ];
        let mut turn = 0;
        while !stop.load(Ordering::Relaxed) {
            let block = &mut blocks[turn];
            {
                let mut queue = lock(queue);
                let ready = queue.len().min(block.len());
                for (out, sample) in block.iter_mut().zip(queue.drain(..ready)) {
                    *out = sample;
                }
                block[ready..].fill(0);
            }
            // SAFETY: the block is as long as the port was opened for and is
            // left alone until the next call returns.
            let result = unsafe { sys::sceAudioOutOutput(self.port, block.as_ptr().cast()) };
            if let Err(error) = check("sceAudioOutOutput", result) {
                log::warn!("audio: the output stopped ({error:#})");
                break;
            }
            turn = 1 - turn;
        }
        // SAFETY: wait for the last block before its memory goes.
        unsafe { sys::sceAudioOutOutput(self.port, std::ptr::null()) };
    }
}

impl Drop for Port {
    fn drop(&mut self) {
        // SAFETY: opened by `open`, used by nobody else.
        unsafe { sys::sceAudioOutReleasePort(self.port) };
    }
}
