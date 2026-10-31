+++
title = "Audio"
weight = 150
+++

## Three Audio Identities

- `Sound` is a store-backed asset handle for decoded, encoded, or streamed
  source data, or for a PCM stream the game feeds itself.
- `PlaybackHandle` identifies one queued/active playback event for transport
  control.
- `AudioGroupId` is a retained runtime bucket for controlling related voices.

The game-facing API is direct-call. There is no event queue to construct and
drain:

```rust
let jump = ctx.assets.load_audio("game/jump.ogg");
let handle = ctx.audio.play(
    jump,
    PlayParams::default().volume(0.7).pitch(1.05),
)?;
```

Default parameters are volume 1, center pan 0, pitch 1, one-shot playback, no
loop region, and no group.

Generated/helper audio can bypass file loading with validated PCM:

```rust
let pcm = DecodedPcm::new(sample_rate, channels, interleaved_i16_samples)?;
let sound = ctx.audio.create_sound(SoundPayload::Pcm(pcm))?;
```

The audio subsystem still owns installation and backend state; game code keeps
the returned `Sound` handle rather than a device-native object.

`GameConfig::audio` configures software-mixer output. Its default is 48,000 Hz,
two channels, and both values must be non-zero. Software-mixer hosts consume
that format when constructing output; graph-style backends such as WebAudio can
ignore it because the host graph owns its device format.

## Game-Fed PCM Streams

For audio the game makes itself, such as a synthesizer, a tracker or MIDI
player, or a decoder for another format, create a PCM stream and top it up
every frame:

```rust
let stream = ctx
    .audio
    .create_pcm_stream(PcmStreamConfig::new(22_050, 1).buffer_seconds(0.1))?;
ctx.audio.play(stream, PlayParams::default())?;

// Each frame: render as many frames as fit, then push them.
let free = ctx.audio.pcm_stream_free_frames(stream)?;
let samples = synth.render(free);
ctx.audio.push_pcm(stream, &samples)?;
```

A stream plays one voice at a time with the usual volume, pan, pitch, group,
and pause controls. It takes no loop region and never ends on its own: while it
is empty it plays silence, and it continues when samples arrive. Latency is the
buffer, plus about 0.15 s scheduled ahead in a browser. See the
[PCM Stream example](/examples/pcm-stream/).

## Loading And Start Behavior

`play` accepts a still-loading sound. On hosts whose start gate is open, the
playback queues and starts after installation. If loading fails, the queued
playback is removed.

Native streamed playback has a 16-worker active-or-retiring budget. A direct
`play` of a ready stream returns an actionable capacity error when that budget is
full. A stream accepted while loading stays queued if installation reaches the
same limit and retries automatically after an existing worker finishes shutdown.

Browser autoplay policy is different: sound cannot play until the player's
first click, tap, or key press. Until then, `ctx.audio.is_unlocked()` is false,
looping voices such as music stay queued and start on unlock, and one-shot
sound effects are dropped rather than saved for a late burst. Every other host
is always unlocked. Prompt the player in your own screen if audio matters.

For casual sound effects, play-on-loading is convenient. For a timing-critical
music cue, gate the first play on
`ctx.audio.sound_status(sound)? == ResourceStatus::Ready` and surface
`ctx.audio.sound_error(sound)?` if it fails.

## Groups And Transport

```rust
let voices = ctx.audio.create_group()?;
let speech = ctx.audio.play(
    voice_line,
    PlayParams::default().group(voices),
)?;

ctx.audio.pause(speech)?;
ctx.audio.resume(speech)?;
ctx.audio.set_params(speech, PlayParams::default().volume(0.4))?;
ctx.audio.set_group_volume(voices, 0.5)?;
ctx.audio.stop(speech);
ctx.audio.stop_group(voices)?;
ctx.audio.destroy_group(voices)?;
ctx.audio.stop_all();
```

Pausing a queued sound prevents it from starting until resumed. Operations on a
stopped, finished, failed, or host-suppressed playback are accepted no-ops.
A group's volume multiplies each member's own volume, now and for later plays,
so one group for music and one for sound effects give players two volume
settings. Destroying a group stops members and makes later group operations
stale. `stop_all` stops every playback at once.

`play(); pause();` is not a guaranteed initial-paused constructor: an already
ready sound may start briefly. Initial-paused playback is not implemented.

## Looping

`PlayParams::looped()` loops the whole sound. A loop region plays an intro
once, then repeats a section until the voice stops:

```rust
let region = LoopRegion::seconds(0.25..2.40)?;
let music = ctx.audio.play(
    sound,
    PlayParams::default().volume(0.5).loop_region(region),
)?;
```

Bounds are seconds or sample frames from the sound start.
`LoopRegion::frames(185_220..1_702_260)` takes the loop points music tools
report, counted at the sound's own sample rate, and an open end such as
`LoopRegion::frames(185_220..)` loops through the end of the sound. Bounds must
be non-empty, and seconds finite and non-negative. The region is captured by
the original `play` call; a later `set_params` cannot add, replace, or clear it.

Loop regions work on resident and streamed sounds. The software mixer loops
streamed music sample-exactly. Browser media elements can only loop a whole
file, so a streamed browser voice seeks back to the loop start once per frame,
which is accurate to about a frame.

## Backend Policy And Cleanup

Hosts may implement audio through a software mixer, an audio graph, streamed
media, or another environment service. `GameConfig::audio` defines the format
software mixers consume; graph backends may adapt to their device format. Games
should not branch on backend type or use playback completion timing as
authoritative simulation input.

`Audio::unload_sound` is idempotent and tears down backend state plus queued or
active playbacks for that sound. `Audio::sound_status` and `Audio::sound_error`
are the authoritative queries for the owner-scoped handle.

**Next:** browse [Platform Scene](/examples/platform-scene/) for streamed music,
resident loop regions, pause/resume, and gameplay SFX. See
[Advanced Audio](/advanced/advanced-audio/) for readiness and format trade-offs.
