//! The half of the software backend that mixes, on whatever thread plays.
//!
//! `SoftwareAudioBackend` decides what sounds and this mixes it (ADR 0108).
//! The two talk through a pair of bounded queues. Nothing here allocates,
//! frees, decodes, starts a thread or waits: what arrives was built by the
//! backend, and what is done with goes back to it to be freed.

use std::sync::Arc;

use engine_core::{BackendPlaybackId, BackendSoundId, PlayParams};
use ringbuf::traits::{Consumer, Observer, Producer, Split};
use ringbuf::{HeapCons, HeapProd, HeapRb};

use super::mixer::{output_sample, MixFormat, Playback, ResidentSound};
use super::pcm_stream::{PcmStreamPlayback, PcmStreamSound};
use super::stream::StreamedPlayback;

/// Commands that wait for the mixer. More than this wait in the backend.
const COMMANDS: usize = 512;
/// Things that wait for the backend. While it is full, finished voices stay
/// here, silent, and commands wait.
const RETURNS: usize = 256;

/// A sound that plays. It holds what it plays.
pub(super) struct Voice {
    pub(super) id: BackendPlaybackId,
    pub(super) kind: VoiceKind,
}

pub(super) enum VoiceKind {
    Resident(Playback, Arc<ResidentSound>),
    Streamed(StreamedPlayback),
    /// Its samples are in the stream of its sound (`Room::streams`).
    PcmStream(PcmStreamPlayback),
}

impl Voice {
    fn paused(&self) -> bool {
        match &self.kind {
            VoiceKind::Resident(playback, _) => playback.paused,
            VoiceKind::Streamed(playback) => playback.paused,
            VoiceKind::PcmStream(playback) => playback.paused,
        }
    }

    fn set_paused(&mut self, paused: bool) {
        match &mut self.kind {
            VoiceKind::Resident(playback, _) => playback.paused = paused,
            VoiceKind::Streamed(playback) => playback.paused = paused,
            VoiceKind::PcmStream(playback) => playback.paused = paused,
        }
    }

    fn set_params(&mut self, params: PlayParams) {
        match &mut self.kind {
            VoiceKind::Resident(playback, _) => playback.params = params,
            VoiceKind::Streamed(playback) => playback.set_params(params),
            VoiceKind::PcmStream(playback) => playback.params = params,
        }
    }

    /// Returns whether the voice has ended.
    fn mix_into(
        &mut self,
        buffer: &mut [i32],
        streams: &mut [Box<PcmStreamSound>],
        format: MixFormat,
    ) -> bool {
        match &mut self.kind {
            VoiceKind::Resident(playback, sound) => playback.mix_into(buffer, sound, format),
            VoiceKind::Streamed(playback) => playback.mix_into(buffer, format),
            VoiceKind::PcmStream(playback) => {
                match streams
                    .iter_mut()
                    .find(|sound| sound.id == playback.sound_id)
                {
                    Some(sound) => playback.mix_into(buffer, sound, format),
                    None => true,
                }
            }
        }
    }
}

/// What the backend asks for. The mixer does it in the order asked.
pub(super) enum Command {
    Start(Box<Voice>),
    Stop(BackendPlaybackId),
    SetPaused(BackendPlaybackId, bool),
    SetParams(BackendPlaybackId, PlayParams),
    AddStream(Box<PcmStreamSound>),
    RemoveStream(BackendSoundId),
    /// Longer lists, before more is added than the present ones can hold.
    MoveInto(Room),
}

/// What the mixer is done with.
pub(super) enum Returned {
    /// It ended, or was stopped.
    Voice(Box<Voice>),
    Stream(#[allow(dead_code, reason = "sent to be freed")] Box<PcmStreamSound>),
    Lists(#[allow(dead_code, reason = "sent to be freed")] Room),
}

/// The lists of a mixer. The backend makes sure that they have room.
#[expect(
    clippy::vec_box,
    reason = "a box crosses the queues and is freed by the backend"
)]
pub(super) struct Room {
    voices: Vec<Box<Voice>>,
    streams: Vec<Box<PcmStreamSound>>,
}

impl Room {
    pub(super) fn new(voices: usize, streams: usize) -> Self {
        Self {
            voices: Vec::with_capacity(voices),
            streams: Vec::with_capacity(streams),
        }
    }
}

pub(super) struct Mixer {
    format: MixFormat,
    room: Room,
    commands: HeapCons<Command>,
    returned: HeapProd<Returned>,
    /// The mix bus: one maximum 250 ms host tick plus rounding headroom;
    /// larger fills use chunks.
    ///
    /// Voices add their contributions to it with saturating `i32` additions,
    /// each contribution clamped to `i32` first, and `output_sample` clamps
    /// the sum to `i16`.
    ///
    /// The bound on this bus: while every single contribution and every
    /// partial sum (after each voice, in mixing order) stays inside `i32`,
    /// each sample is the exact sum, independent of the order of the voices,
    /// and so equal to the earlier `i64` bus. A full-scale sample at gain 1
    /// is at most 2^15 in magnitude, so leaving it takes more than 65,536
    /// full-scale voices at gain 1, or gains of 2^16 and above.
    ///
    /// Beyond the bound a sample is still defined, but it is not the `i64`
    /// bus's: a contribution outside `i32` is clamped before it is added,
    /// and a partial sum that leaves `i32` stops at the limit, so the later
    /// voices add to the clamped value, even where the exact sum would have
    /// come back inside `i32`. A voice of the other sign can then bring the
    /// sample back inside the `i16` range, and the result can depend on the
    /// order the voices were mixed in. The differential tests and
    /// `the_i32_bus_is_exact_inside_its_bound_and_saturates_outside` in
    /// `mixer.rs` test both sides.
    pub(super) scratch: Vec<i32>,
}

/// A mixer, and the backend's ends of its queues.
pub(super) fn mixer(
    format: MixFormat,
    room: Room,
) -> (Mixer, HeapProd<Command>, HeapCons<Returned>) {
    let (command_sender, commands) = HeapRb::new(COMMANDS).split();
    let (returned, returns) = HeapRb::new(RETURNS).split();
    let mixer = Mixer {
        format,
        room,
        commands,
        returned,
        scratch: vec![0; (format.sample_rate as usize / 4 + 1) * format.channels as usize],
    };
    (mixer, command_sender, returns)
}

impl Mixer {
    /// Does what was asked, as far as there is room for what that returns.
    pub(super) fn obey(&mut self) {
        while !self.returned.is_full() {
            let Some(command) = self.commands.try_pop() else {
                return;
            };
            let returned = match command {
                Command::Start(voice) => {
                    debug_assert!(self.room.voices.len() < self.room.voices.capacity());
                    self.room.voices.push(voice);
                    None
                }
                Command::Stop(id) => self
                    .room
                    .voices
                    .iter()
                    .position(|voice| voice.id == id)
                    .map(|index| Returned::Voice(self.room.voices.swap_remove(index))),
                Command::SetPaused(id, paused) => {
                    if let Some(voice) = self.voice(id) {
                        voice.set_paused(paused);
                    }
                    None
                }
                Command::SetParams(id, params) => {
                    if let Some(voice) = self.voice(id) {
                        voice.set_params(params);
                    }
                    None
                }
                Command::AddStream(stream) => {
                    debug_assert!(self.room.streams.len() < self.room.streams.capacity());
                    self.room.streams.push(stream);
                    None
                }
                Command::RemoveStream(id) => self
                    .room
                    .streams
                    .iter()
                    .position(|stream| stream.id == id)
                    .map(|index| Returned::Stream(self.room.streams.swap_remove(index))),
                Command::MoveInto(mut longer) => {
                    longer.voices.append(&mut self.room.voices);
                    longer.streams.append(&mut self.room.streams);
                    Some(Returned::Lists(std::mem::replace(&mut self.room, longer)))
                }
            };
            if let Some(returned) = returned {
                self.give_back(returned);
            }
        }
    }

    /// Only when the queue is not full.
    fn give_back(&mut self, returned: Returned) {
        let sent = self.returned.try_push(returned);
        debug_assert!(sent.is_ok(), "nothing else fills this queue");
    }

    fn voice(&mut self, id: BackendPlaybackId) -> Option<&mut Voice> {
        self.room
            .voices
            .iter_mut()
            .find(|voice| voice.id == id)
            .map(|voice| &mut **voice)
    }

    /// Every voice, for a backend that ends.
    pub(super) fn take_voices(&mut self) -> impl Iterator<Item = Box<Voice>> + '_ {
        self.room.voices.drain(..)
    }

    pub(super) fn fill(&mut self, buffer: &mut [i16]) {
        self.obey();
        // With every voice paused (or none), the mix below would zero the
        // scratch, skip every voice, and clamp zeros: silence, and no voice
        // returned. Only a voice that is not paused can end.
        if self.scratch.is_empty() || self.room.voices.iter().all(|voice| voice.paused()) {
            buffer.fill(0);
            return;
        }

        // Each chunk of `buffer` is written whole by the clamp at its end.
        for chunk in buffer.chunks_mut(self.scratch.len()) {
            let scratch = &mut self.scratch[..chunk.len()];
            scratch.fill(0);
            let mut index = 0;
            while let Some(voice) = self.room.voices.get_mut(index) {
                let ended =
                    !voice.paused() && voice.mix_into(scratch, &mut self.room.streams, self.format);
                // Without room an ended voice stays; it is silent.
                if ended && !self.returned.is_full() {
                    let voice = self.room.voices.swap_remove(index);
                    let sent = self.returned.try_push(Returned::Voice(voice));
                    debug_assert!(sent.is_ok(), "nothing else fills this queue");
                } else {
                    index += 1;
                }
            }
            for (sample, mixed) in chunk.iter_mut().zip(self.scratch.iter()) {
                *sample = output_sample(*mixed);
            }
        }
    }
}
