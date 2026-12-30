//! Sound: the engine's mix, played by a thread of its own (ADR 0108).
//!
//! `sceAudioOutOutput` takes a block of fixed length and returns once the
//! block before it has played. So the thread mixes a block, hands it over and
//! waits there, one block ahead of what is heard, whatever the game does.
//!
//! The music port at 44.1 kHz in blocks of 512 is what a Godot port found
//! clean on a console, after 48 kHz in blocks of 2048 crackled there. So
//! every game is mixed at that rate:
//! <https://github.com/WolffsRoom/godot4-psvita/blob/45b0181/platform/vita/AUDIO_BACKEND.md>

use std::time::{Duration, Instant};

use anyhow::Result;
use engine_audio::{SoftwareMixer, SoundThread};
use engine_core::{log, Audio, AudioConfig};

use crate::sys::{self, check};

const SAMPLE_RATE: u32 = 44_100;
/// Frames in a block, a multiple of 64: about 12 ms.
const BLOCK_FRAMES: usize = 512;
/// Between tries to get the device back after it failed.
const REOPEN_WAIT: Duration = Duration::from_millis(250);

/// The format to mix in: 44.1 kHz, mono if that is what the game mixes,
/// otherwise stereo.
pub(crate) fn mix_format(config: AudioConfig) -> AudioConfig {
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
    format
}

pub(crate) struct Output {
    thread: Option<SoundThread>,
    /// What the game mixes itself when the thread could not start.
    scratch: Vec<i16>,
}

impl Output {
    pub(crate) fn start(mixer: SoftwareMixer, format: AudioConfig) -> Self {
        let channels = format.channels as usize;
        Self {
            thread: SoundThread::start(mixer, move |mixer| keep_playing(mixer, channels))
                .inspect_err(|error| log::warn!("audio: no sound ({error})"))
                .ok(),
            scratch: vec![0; BLOCK_FRAMES * channels],
        }
    }

    /// Without the thread, mix this frame's sound, so that sounds still end.
    pub(crate) fn pump(&mut self, audio: &mut Audio, frame_seconds: f32) {
        if self.thread.as_ref().is_some_and(SoundThread::is_playing) {
            return;
        }
        let blocks = frame_seconds * SAMPLE_RATE as f32 / BLOCK_FRAMES as f32;
        for _ in 0..blocks.round() as usize {
            audio.fill(&mut self.scratch);
        }
    }
}

/// Play while the mixer is wanted. A device that fails is opened again.
fn keep_playing(mixer: &mut SoftwareMixer, channels: usize) {
    sys::set_priority(sys::PRIORITY_SOUND);
    let mut reported = false;
    while mixer.wanted() {
        let played = Port::open(channels).and_then(|port| port.play(mixer));
        let Err(error) = played else {
            return;
        };
        if !reported {
            log::warn!("audio: the output failed and is opened again ({error:#})");
            reported = true;
        }
        play_silently(mixer, channels);
    }
}

/// Mix at the pace of the device that is missing, so that sounds still end.
fn play_silently(mixer: &mut SoftwareMixer, channels: usize) {
    let mut block = vec![0; BLOCK_FRAMES * channels];
    let end = Instant::now() + REOPEN_WAIT;
    while mixer.wanted() && Instant::now() < end {
        mixer.fill(&mut block);
        mixer.rest(Duration::from_secs(BLOCK_FRAMES as u64) / SAMPLE_RATE);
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

    /// Until the mixer is not wanted any more, or an error.
    fn play(&self, mixer: &mut SoftwareMixer) -> Result<()> {
        // The device reads a block while the next is mixed.
        let mut blocks = [
            vec![0i16; BLOCK_FRAMES * self.channels],
            vec![0i16; BLOCK_FRAMES * self.channels],
        ];
        let mut turn = 0;
        let mut result = Ok(());
        while result.is_ok() && mixer.wanted() {
            let block = &mut blocks[turn];
            mixer.fill(block);
            // SAFETY: the block is as long as the port was opened for and is
            // left alone until the next call returns.
            let code = unsafe { sys::sceAudioOutOutput(self.port, block.as_ptr().cast()) };
            result = check("sceAudioOutOutput", code).map(|_| ());
            turn = 1 - turn;
        }
        // SAFETY: wait for the last block before its memory goes, after an
        // error too.
        unsafe { sys::sceAudioOutOutput(self.port, std::ptr::null()) };
        result
    }
}

impl Drop for Port {
    fn drop(&mut self) {
        // SAFETY: opened by `open`, used by nobody else.
        unsafe { sys::sceAudioOutReleasePort(self.port) };
    }
}
