# 0034. Direct-call audio with loop regions in frames on every sound

- Status: Accepted
- Date: 2026-10-31
- Supersedes: [0014](0014-direct-call-audio.md)

## Context

ADR 0014 limited loop regions to resident sounds and to `f32` seconds, so long
music with an intro could not loop its section anywhere but in memory, and
loop points authored in sample frames (as music tools and loop tags give them)
had to round-trip through seconds. Streamed OGG did not exist on the software
mixer, so long OGG music failed to load there despite ADR 0015.

## Decision

- The game-facing API stays direct-call, with no event queue: `audio.play(sound,
  PlayParams)?` returns a `PlaybackHandle`; `stop`, `set_params`, `pause`, and
  `resume` act on it, and `playback_status` reports queued, playing, paused, or
  stopped. `AudioGroup`s group playbacks. Pausing a queued playback holds back
  its start. Operations on stopped or absent handles do nothing.
- `LoopRegion` takes seconds or sample frames, `LoopRegion::seconds(range)` or
  `LoopRegion::frames(range)`, over any `RangeBounds`; an open end (`start..`)
  loops through the end of the sound. Frames count at the rate the sound was
  encoded at, on every host. `PlayParams::loop_region` captures it at play
  time; `set_params` never changes it.
- Loop regions apply to resident and streamed sounds:
  - software mixer: the stream worker ends each decode pass at the loop end
    and seeks to the loop start (symphonia for MP3, lewton page seeks for OGG),
    so the seam is sample-exact;
  - wasm: resident buffers loop in the audio graph; media elements loop only
    whole files, so the backend seeks a streamed voice back once per frame,
    accurate to about a frame. The source rate for frame bounds comes from the
    file's headers, since `decodeAudioData` resamples.
- `AudioBackend` is a host seam. Game code never imports a backend type, and
  backend-native handles never enter framework types. Backends: wasm's
  `WebAudioBackend` (resident buffers plus streamed media elements; `fill` is a
  no-op; playback requested before unlock is dropped with a diagnostic), and
  the shared `engine-audio` software mixer for native and libretro, driven
  through `Audio::fill` ([0022](0022-threading-and-workers.md)).
- `AudioConfig { sample_rate, channels }` configures software mixers. Graph
  backends ignore it.

## Consequences

- Long music with an intro loops the same way whether it is resident or
  streamed; only browser streams lose sample accuracy. Exact browser seams
  need resident audio or an AudioWorklet stream (backlog "Audio Playback API
  Extensions").
- A loop pass re-opens the stream and seeks, so a loop start deep in a long
  OGG costs a page seek plus up to 8,192 frames of preroll decoding per wrap.
- Effects, buses, and completion callbacks remain backlog items ("Audio
  Playback API Extensions").
