# 0015. Built-in audio formats, resident budget, and streaming

- Status: Superseded by [0035](0035-audio-formats-streaming-and-pcm-streams.md)
- Date: 2026-10-29
- Origin: [0012](../archive/plans/0012-mp3-wav-audio-loaders.md), [0029](../archive/plans/0029-native-desktop-audio-output.md), [0032.04](../archive/plans/0032.04-mp3-stream-routing.md), [0036](../archive/plans/0036-libretro-platform.md), [0036.02](../archive/plans/0036.02-shared-software-audio.md)

## Context

Games load SFX and long background music the same way, but fully decoding
a minute of music wastes memory, especially on wasm and libretro devices.

## Decision

- `ctx.assets.load_audio(path)` handles WAV, OGG, and MP3 by default and
  always returns a `Sound`. The loader and backend decide whether the payload
  is resident or streamed. Game code does not choose.
- Resident sounds are capped at 30 s or 8 MiB of i16-equivalent PCM
  (`RESIDENT_MAX_SECONDS` / `RESIDENT_MAX_I16_BYTES` in
  `engine-core/src/audio_decode.rs`). Longer compressed music streams. WAV
  over budget is an error.
- Decoders:
  - WAV: `hound`.
  - MP3 resident decode off wasm: `puremp3` in `engine-core`.
  - Streamed MP3 and OGG on native and libretro: `symphonia` and `lewton` in
    `engine-audio`, on bounded workers.
  - wasm: browser decoding for resident sounds, and media elements (Blob URLs
    for in-memory bytes) for streams. Rust decoders are not compiled into
    wasm.
- Streamed compressed bytes are one shared `Arc<[u8]>`, never copied per
  install.

## Consequences

- One loading call teaches all audio. The trade-off is that whether a sound
  streams is implicit and only visible through diagnostics.
- Other codecs are opt-in custom loaders (backlog "Full Default Loader
  Coverage").
