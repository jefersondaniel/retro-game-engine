//! Synthesizes a tone in game code and plays it through a PCM stream.

#![allow(dead_code)]

use engine::prelude::*;

const SAMPLE_RATE: u32 = 22_050;
/// A tenth of a second: short enough that note changes feel immediate, long
/// enough to ride out a slow frame when the game pushes once per frame.
const BUFFER_SECONDS: f32 = 0.1;
const VOLUME: f32 = 0.3;
const AMPLITUDE: f32 = 12_000.0;
/// One octave of the C major scale, in hertz.
const NOTES: [f32; 8] = [
    261.63, 293.66, 329.63, 349.23, 392.00, 440.00, 493.88, 523.25,
];
const KEYBOARD_BINDINGS: &[KeyboardBinding] = &[
    KeyboardBinding::player(KeyboardKey::ArrowLeft, PlayerId::P1, PlayerButton::Left),
    KeyboardBinding::player(KeyboardKey::ArrowRight, PlayerId::P1, PlayerButton::Right),
    KeyboardBinding::player(KeyboardKey::Space, PlayerId::P1, PlayerButton::A),
];

pub struct ToneSynth {
    stream: Sound,
    voice: PlaybackHandle,
    paused: bool,
    note: usize,
    /// Position in the waveform, in cycles (`0.0..1.0`).
    phase: f32,
    /// Reused each frame for the samples pushed to the stream.
    samples: Vec<i16>,
}

impl Game for ToneSynth {
    fn config() -> GameConfig {
        GameConfig {
            title: "PCM Stream",
            internal_resolution: uvec2(640, 360),
            input: InputConfig::default().with_keyboard(KEYBOARD_BINDINGS),
            ..GameConfig::default()
        }
    }

    fn new(ctx: &mut FrameContext<'_>) -> anyhow::Result<Self> {
        let config = PcmStreamConfig::new(SAMPLE_RATE, 1).buffer_seconds(BUFFER_SECONDS);
        let stream = ctx.audio.create_pcm_stream(config)?;
        // In a browser this voice waits for the first click, tap, or key
        // press, then starts on its own.
        let voice = ctx
            .audio
            .play(stream, PlayParams::default().volume(VOLUME))?;
        let synth = Self {
            stream,
            voice,
            paused: false,
            note: 0,
            phase: 0.0,
            samples: Vec::with_capacity(config.buffer_frames as usize),
        };
        synth.show_note(ctx);
        Ok(synth)
    }

    fn frame(&mut self, ctx: &mut FrameContext<'_>) -> anyhow::Result<()> {
        let p1 = ctx.input.players().p1();
        if p1.right().pressed() {
            self.note = (self.note + 1).min(NOTES.len() - 1);
            self.show_note(ctx);
        }
        if p1.left().pressed() {
            self.note = self.note.saturating_sub(1);
            self.show_note(ctx);
        }
        if p1.a().pressed() || ctx.input.pointer().primary().pressed() {
            self.paused = !self.paused;
            if self.paused {
                ctx.audio.pause(self.voice)?;
            } else {
                ctx.audio.resume(self.voice)?;
            }
        }

        // Keep the stream full: render exactly as many frames as it takes.
        let free = ctx.audio.pcm_stream_free_frames(self.stream)?;
        let step = NOTES[self.note] / SAMPLE_RATE as f32;
        self.samples.clear();
        for _ in 0..free {
            let sample = (self.phase * std::f32::consts::TAU).sin() * AMPLITUDE;
            self.samples.push(sample as i16);
            self.phase = (self.phase + step).fract();
        }
        ctx.audio.push_pcm(self.stream, &self.samples)?;
        Ok(())
    }
}

impl ToneSynth {
    /// Tints the screen by note, from deep blue to warm orange.
    fn show_note(&self, ctx: &mut FrameContext<'_>) {
        let t = self.note as f32 / (NOTES.len() - 1) as f32;
        ctx.renderer
            .set_clear_color(Color::rgb(0.08 + 0.6 * t, 0.11 + 0.2 * t, 0.30 - 0.2 * t));
    }
}

engine::run!(ToneSynth);
