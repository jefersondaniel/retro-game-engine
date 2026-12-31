# 0034. Direct-call audio: loop regions in frames, group volume, and unlock queueing

- Status: Accepted; the software mixer seeks OGG with `symphonia` as [0090](0090-symphonia-decodes-mp3-and-ogg-vorbis.md) says
- Date: 2026-10-31
- Amended by: [0108](0108-sound-is-mixed-on-its-own-thread.md) (hosts that own their output mix on a sound thread)
- Supersedes: [0014](0014-direct-call-audio.md)

## Context

ADR 0014 limited loop regions to resident sounds and to `f32` seconds, so long
music with an intro could not loop its section anywhere but in memory, and
loop points authored in sample frames (as music tools and loop tags give them)
had to round-trip through seconds. Streamed OGG did not exist on the software
mixer, so long OGG music failed to load there despite ADR 0015. Games also had
no music/effects volume split, no way to silence everything, and on the web
no way to start title music before the player's first gesture.

## Decision

- The game-facing API stays direct-call, with no event queue: `audio.play(sound,
  PlayParams)?` returns a `PlaybackHandle`; `stop`, `set_params`, `pause`, and
  `resume` act on it, and `playback_status` reports queued, playing, paused, or
  stopped. `stop_all` stops every playback. Pausing a queued playback holds
  back its start. Operations on stopped or absent handles do nothing.
- Groups (`AudioGroupId`) stop together and scale volume: `set_group_volume`
  multiplies each member's own volume, including later plays. The facade
  applies it to the parameters it sends, so backends see one volume per voice
  and need no buses.
- `LoopRegion` takes seconds or sample frames, `LoopRegion::seconds(range)` or
  `LoopRegion::frames(range)`, over any `RangeBounds`; an open end (`start..`)
  loops through the end of the sound. Frames count at the rate the sound was
  encoded at, on every host. `PlayParams::loop_region` captures it at play
  time; `set_params` never changes it.
- Loop regions apply to resident and streamed sounds:
  - software mixer: the stream worker ends each decode pass at the loop end
    and seeks to the loop start (symphonia for MP3, lewton page seeks for OGG;
    `symphonia` for both since [0090](0090-symphonia-decodes-mp3-and-ogg-vorbis.md),
    which says when a pass decodes from the start instead),
    so the seam is sample-exact;
  - wasm: resident buffers loop in the audio graph; media elements loop only
    whole files, so the backend seeks a streamed voice back once per frame,
    accurate to about a frame. The source rate for frame bounds comes from the
    file's headers, since `decodeAudioData` resamples.
- `AudioBackend` is a host seam. Game code never imports a backend type, and
  backend-native handles never enter framework types. Backends: wasm's
  `WebAudioBackend` (resident buffers plus streamed media elements; `fill` is a
  no-op), and the shared `engine-audio` software mixer for native and
  libretro, driven through `Audio::fill`
  ([0022](0022-threading-and-workers.md)).
- Before a host unlocks output (a browser's first click, tap, or key press),
  `play` keeps looping voices queued and starts them on unlock, and drops
  one-shots, since a late sound effect is wrong. `Audio::is_unlocked` reports
  the state; other hosts are always unlocked.
- `AudioConfig { sample_rate, channels }` configures software mixers. Graph
  backends ignore it.

## Consequences

- Long music with an intro loops the same way whether it is resident or
  streamed; only browser streams lose sample accuracy. Exact browser seams
  need resident audio or an AudioWorklet stream (backlog "Audio Playback API
  Extensions").
- A loop pass re-opens the stream and seeks, so a loop start deep in a long
  OGG costs a page seek plus up to 8,192 frames of preroll decoding per wrap.
- Group volume is a multiplier, not a mix bus: there are no group effects,
  and changing it sends one parameter update per playing member.
- Effects, buses, and completion callbacks remain backlog items ("Audio
  Playback API Extensions").
