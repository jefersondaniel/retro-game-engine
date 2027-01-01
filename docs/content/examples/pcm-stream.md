+++
title = "PCM Stream"
description = "Synthesizes a tone in game code and plays it through a PCM stream."
template = "example.html"
[extra]
generated_by = "docs-generator"
package = "pcm-stream"
wasm = true
+++

Synthesizes a tone in game code and plays it through a PCM stream.

## What To Expect

A sine tone plays and the screen tint follows the note, from deep blue at the lowest to warm orange at the highest. In a browser the tone starts with the first click, tap, or key press.

## Controls

- Left and right arrows step down and up a C major scale
- Space or a click pauses and resumes the tone

## What This Teaches

- Creating a game-fed PCM stream
- Topping the stream up each frame with `pcm_stream_free_frames` and `push_pcm`
- Pausing a stream voice like any playback

## Portable Source

The shared `Game` implementation uses `engine::prelude::*`. Host launchers and generated web artifacts package that same game code; they do not fork gameplay logic.

## Run In Browser

<div class="example-runner" data-example="pcm-stream">
  <canvas id="engine-canvas" tabindex="0" aria-label="PCM Stream canvas"></canvas>
</div>

Focus the canvas for keyboard controls. Click, tap or press a key to enable audio before testing a sound effect. Runtime diagnostics are reported in the developer console.

## Run It From The Repository

This example lives in the engine's repository, with its files under `examples/`. To run it on your machine, clone the repository and run the commands in its folder. There, `cargo rge` runs the repository's own copy of `rge-cli`, so it needs no install. To make a game of your own, follow the [Quick Start](@/quick-start/_index.md) instead.

```bash
git clone https://github.com/jefersondaniel/retro-game-engine.git
cd retro-game-engine
cargo run -p pcm-stream --features native
cargo build -p pcm-stream --features libretro --lib
cargo rge apk -p pcm-stream --run
cargo rge ios -p pcm-stream --run
cargo rge web -p pcm-stream --serve
```

For the browser, `cargo rge web --serve` builds the example with its files into `target/rge-web/<package>/` and serves it at `http://127.0.0.1:3000/`. It needs the `wasm-bindgen` CLI at the version the repository's `Cargo.lock` pins, and prints the line that installs it when it is missing.

For libretro, load `target/debug/libpcm_stream.so` in RetroArch on Linux, with an empty `.rge` file at the repository's top folder as the content: the examples load their files by paths such as `examples/assets/...` from there. See [Libretro](@/advanced/libretro.md) for frontend launch, Flatpak access, other operating systems and controls.

For Android, connect a device with USB debugging enabled; `cargo rge apk --run` packages the example with its files, installs and starts the APK through `adb`, and `adb logcat -s engine` shows host reports. See [Android app support](@/advanced/android.md) for requirements and touch and Back key behavior.

For iOS, run `cargo rge ios --run` on a Mac with Xcode; it builds the app into `target/rge-ios/<package>/`, then boots an iOS Simulator, installs, and launches it. See [iOS app support](@/advanced/ios.md) for physical devices, touch, and console output.

## Troubleshooting

- `wasm-bindgen` missing or another version: run the `cargo install` line `cargo rge web` prints.
- Asset 404s in the browser: the example's `[package.metadata.rge]` must list the folder its paths start with.
- Silent browser audio: click, tap, or press a key on the page first. Looping music requested earlier starts then; one-shot sounds requested before the unlock are dropped, so trigger them again.
## Source Files

Start with the expanded shared `Game` implementation. The page turns each rendered source section into an accessible disclosure when JavaScript is available; without JavaScript, all syntax-highlighted source remains visible.

### Source File: Shared game logic (start here)

`examples/pcm-stream/src/lib.rs`

```rust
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

```

### Source File: Thin native wrapper

`examples/pcm-stream/src/main.rs`

```rust
//! Native launcher for the shared pcm-stream example.

engine::run!(pcm_stream::ToneSynth);

```
