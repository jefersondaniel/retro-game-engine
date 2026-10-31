# 0014. Direct-call audio over a host-owned `AudioBackend`

- Status: Superseded by [0034](0034-loop-regions-in-frames-on-every-sound.md)
- Date: 2026-10-29
- Origin: guide §1 "Audio Contract", [0004](../archive/plans/0004-audio-runtime-wasm.md), [0023](../archive/plans/0023-bgm-intro-loop-region.md), [0025](../archive/plans/0025-audio-pause-resume.md), [0026](../archive/plans/0026-wasm-runtime-polish.md), [0029](../archive/plans/0029-native-desktop-audio-output.md), [0036.02](../archive/plans/0036.02-shared-software-audio.md)

## Context

The browser has a graph-based audio API with a gesture unlock, desktop has
callback-driven devices, and libretro pulls samples from `retro_run`. Game
code should play sounds the same way on all of them.

## Decision

- The game-facing API is direct-call, with no event queue: `audio.play(sound,
  PlayParams)?` returns a `PlaybackHandle`, and `stop`, `set_params`,
  `pause`, and `resume` act on it. `AudioGroup`s group playbacks.
- `PlayParams::loop_region(LoopRegion::seconds(start..end)?)` sets up an
  intro-then-loop. It is captured at play time and `set_params` never
  changes it.
- Pausing a queued (still-loading) playback holds back its start. Operations
  on stopped or absent handles do nothing.
- `AudioBackend` is a host seam. Game code never imports a backend type, and
  backend-native handles never enter framework types.
- Backends:
  - wasm: `WebAudioBackend` (resident buffers plus streamed media elements;
    `fill` is a no-op). Playback requested before unlock is dropped with a
    diagnostic, not queued.
  - native and libretro: the shared `engine-audio` software mixer, driven
    through `Audio::fill`. Native feeds `cpal` through an SPSC ring
    ([0005](0005-single-threaded-game-thread.md)). Libretro pushes
    interleaved stereo `i16` every `retro_run`, including silence, and
    duplicates mono.
- `AudioConfig { sample_rate, channels }` configures software mixers. Graph
  backends ignore it.

## Consequences

- Streamed wasm music loops the whole file. Loop regions there apply only to
  resident sounds.
- Natural-completion events and effects/buses are backlog items ("Audio
  Playback API Extensions").
