//! The thread that mixes, for hosts that play sound themselves (ADR 0108).
//!
//! `SoftwareAudioBackend::split` gives the mixer away as a [`SoftwareMixer`],
//! and a [`SoundThread`] runs the host's loop with it. Whichever of the thread
//! and the backend ends first, the mixer goes back to the backend, which owns
//! the decoders of the voices in it.

use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, PoisonError};
use std::thread::{self, JoinHandle, Thread};
use std::time::Duration;

use super::software_mixer::Mixer;
use crate::diagnostics::join_worker_with_warning;

/// How long an ending backend waits for its mixer: far longer than a host's
/// loop takes to see [`SoftwareMixer::wanted`].
const HOMECOMING: Duration = Duration::from_secs(2);

/// Where a mixer goes when its thread ends.
#[derive(Default)]
pub(super) struct Home {
    mixer: Mutex<Option<Mixer>>,
    came: Condvar,
    ending: AtomicBool,
    paused: AtomicBool,
    /// The thread that has it, which may rest in a pause.
    thread: OnceLock<Thread>,
}

impl Home {
    fn mixer(&self) -> MutexGuard<'_, Option<Mixer>> {
        self.mixer.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The mixer, if its thread has ended.
    pub(super) fn take(&self) -> Option<Mixer> {
        self.mixer().take()
    }

    fn end(&self) {
        self.ending.store(true, Ordering::Release);
        self.wake();
    }

    fn wake(&self) {
        if let Some(thread) = self.thread.get() {
            thread.unpark();
        }
    }

    /// Asks the thread to end, and waits for the mixer.
    pub(super) fn call(&self) -> Option<Mixer> {
        self.end();
        let (mut mixer, _) = self
            .came
            .wait_timeout_while(self.mixer(), HOMECOMING, |mixer| mixer.is_none())
            .unwrap_or_else(PoisonError::into_inner);
        mixer.take()
    }
}

/// The mixing half of a [`SoftwareAudioBackend`](super::SoftwareAudioBackend),
/// for the thread that plays.
pub struct SoftwareMixer {
    /// Always there until the drop.
    mixer: Option<Mixer>,
    home: Arc<Home>,
}

impl SoftwareMixer {
    pub(super) fn new(mixer: Mixer, home: Arc<Home>) -> Self {
        Self {
            mixer: Some(mixer),
            home,
        }
    }

    /// Mixes the next samples, interleaved, and writes silence where nothing
    /// sounds. It does not wait, allocate or free.
    pub fn fill(&mut self, buffer: &mut [i16]) {
        match &mut self.mixer {
            Some(mixer) => mixer.fill(buffer),
            None => buffer.fill(0),
        }
    }

    /// Whether to go on. A host's loop has to look at this often.
    pub fn wanted(&self) -> bool {
        !self.home.ending.load(Ordering::Acquire)
    }

    /// Sleeps, or while the game is paused waits for as long as that lasts.
    pub fn rest(&self, duration: Duration) {
        thread::sleep(duration);
        while self.home.paused.load(Ordering::Acquire) && self.wanted() {
            thread::park();
        }
    }
}

impl Drop for SoftwareMixer {
    fn drop(&mut self) {
        *self.home.mixer() = self.mixer.take();
        self.home.came.notify_all();
    }
}

/// A thread that plays what a [`SoftwareMixer`] mixes, until this is dropped or
/// the mixer's backend is.
pub struct SoundThread {
    home: Arc<Home>,
    thread: Option<JoinHandle<()>>,
}

impl SoundThread {
    /// `play` runs on the new thread, and has to return soon after the mixer
    /// is no longer [`wanted`](SoftwareMixer::wanted). If the thread cannot
    /// start, or when `play` returns, the backend mixes again itself, in
    /// `AudioBackend::fill`.
    pub fn start(
        mixer: SoftwareMixer,
        play: impl FnOnce(&mut SoftwareMixer) + Send + 'static,
    ) -> io::Result<Self> {
        let home = Arc::clone(&mixer.home);
        let thread = thread::Builder::new()
            .name("rge-sound".into())
            .spawn(move || {
                let mut mixer = mixer;
                play(&mut mixer);
            })?;
        let _ = home.thread.set(thread.thread().clone());
        Ok(Self {
            home,
            thread: Some(thread),
        })
    }

    /// Whether `play` still runs.
    pub fn is_playing(&self) -> bool {
        self.thread
            .as_ref()
            .is_some_and(|thread| !thread.is_finished())
    }

    /// While paused, the thread stays in [`SoftwareMixer::rest`].
    pub fn set_paused(&self, paused: bool) {
        self.home.paused.store(paused, Ordering::Release);
        self.home.wake();
    }
}

impl Drop for SoundThread {
    fn drop(&mut self) {
        self.home.end();
        if let Some(thread) = self.thread.take() {
            join_worker_with_warning(thread);
        }
    }
}
