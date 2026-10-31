+++
title = "Audio"
weight = 100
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
loop region, and no group. Pan runs from -1.0 (full left) to 1.0 (full
right) and sounds the same on every host, so a hit can come from where it
happened on screen:

```rust
let pan = (enemy_x / screen_width) * 2.0 - 1.0;
ctx.audio.play(hit_sound, PlayParams::default().pan(pan))?;
```

Pitch changes speed and pitch together (`2.0` is an octave up, twice as
fast). Software-mixing hosts resample with linear interpolation, so pitched
sounds and sounds at other sample rates stay clean.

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

## Knowing When A Sound Ends

`ctx.audio.playback_status(handle)` says where one playback is:

| Status | Meaning |
|---|---|
| `Queued` | `play` was called while the sound is still loading; it starts when the sound is ready. |
| `Playing` | It is playing. |
| `Paused` | `pause` stopped it at its position; `resume` continues. |
| `Stopped` | It finished, was stopped, failed, or never started. The handle is dead. |

`is_alive()` is true for the first three. For example, after a level is
cleared, play a short victory jingle and start the next level's music only
once the jingle has ended:

```rust
// When the level is cleared:
self.jingle = ctx.audio.play(victory_jingle, PlayParams::default())?;

// Every frame afterwards:
if self.music.is_none() && !ctx.audio.playback_status(self.jingle).is_alive() {
    self.music = Some(ctx.audio.play(self.next_music, PlayParams::default().looped())?);
}
```

Use this for presentation (what plays next), not as a game clock: when a
sound ends depends on the host's audio device.

## Game-Fed PCM Streams

For audio the game makes itself, sample by sample, such as a synthesizer, a
tracker or MIDI player, an emulated sound chip, or a decoder for another
format, create a PCM stream, play it like any sound, and every frame fill
the room that has freed up with 16-bit samples. This plays a 440 Hz tone:

```rust
// Once: a mono stream at 22 050 Hz that holds 0.1 s of audio.
let config = PcmStreamConfig::new(22_050, 1).buffer_seconds(0.1);
let stream = ctx.audio.create_pcm_stream(config)?;
ctx.audio.play(stream, PlayParams::default())?;

// Every frame: generate exactly as many samples as the stream has room for.
let free = ctx.audio.pcm_stream_free_frames(stream)?;
self.samples.clear();
for _ in 0..free {
    let sample = (self.phase * std::f32::consts::TAU).sin() * 12_000.0;
    self.samples.push(sample as i16);
    self.phase = (self.phase + 440.0 / 22_050.0).fract();
}
ctx.audio.push_pcm(stream, &self.samples)?;
```

Stereo streams take interleaved samples (left, right, left, right, …), and a
buffer holds at most `PcmStreamConfig::MAX_BUFFER_SECONDS` (4 s). A stream plays one voice at a time with the usual volume, pan, pitch, group,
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
is always unlocked. Prompt the player in your own screen if audio matters:

```rust
// The title music can be started right away; it waits for the unlock.
if !ctx.audio.is_unlocked() {
    // draw "Click or press any key to enable sound"
}
```

For casual sound effects, play-on-loading is convenient. For a timing-critical
music cue, gate the first play on
`ctx.audio.sound_status(sound)? == ResourceStatus::Ready` and surface
`ctx.audio.sound_error(sound)?` if it fails.

## Volume Groups

A group gives related sounds one volume control. The usual case is a
settings menu with separate "Music" and "Sound effects" sliders: create one
group for each, play every sound in its group, and set the group's volume
when the player moves a slider. Sounds already playing follow the change.

```rust
// Once, in Game::new:
let music = ctx.audio.create_group()?;
let effects = ctx.audio.create_group()?;
ctx.audio.play(title_music, PlayParams::default().looped().group(music))?;

// Whenever a sound effect plays:
ctx.audio.play(footstep, PlayParams::default().group(effects))?;

// When the player moves the sliders (0.0 is silent, 1.0 is full volume):
ctx.audio.set_group_volume(music, 0.4)?;
ctx.audio.set_group_volume(effects, 1.0)?;
```

## Transport

Each `play` returns a handle that controls that one playback. Groups and
`stop_all` control many at once, for example when quitting to the title
screen with music, ambience, and effects still playing:

```rust
ctx.audio.pause(music_handle)?;              // pause menu
ctx.audio.resume(music_handle)?;
ctx.audio.set_params(music_handle, PlayParams::default().volume(0.4))?;
ctx.audio.stop(music_handle);
ctx.audio.stop_group(effects)?;              // silence every effect
ctx.audio.destroy_group(effects)?;
ctx.audio.stop_all();                        // back to the title screen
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

`PlayParams::looped()` loops the whole sound. Many music tracks instead play
an intro once and then repeat only the main part. A loop region marks the
part that repeats:

```text
 0 s         4 s                                   end
 |-- intro --|------------ loop -------------------|
               ▲ after the end, playback jumps back to 4 s
```

```rust
let music = ctx.assets.load_audio("music/stage1.ogg");
// A loop region implies looping; `4.0..` means "from 4 s to the end".
let params = PlayParams::default().loop_region(LoopRegion::seconds(4.0..)?);
ctx.audio.play(music, params)?;
```

Bounds are seconds or sample frames from the sound start.
`LoopRegion::frames(185_220..1_702_260)` takes the loop points music tools
report, counted at the sound's own sample rate, and an open end such as
`LoopRegion::frames(185_220..)` loops through the end of the sound. Bounds must
be non-empty, and seconds finite and non-negative. The region is captured by
the original `play` call; a later `set_params` cannot add, replace, or clear it.

A region given in frames only becomes seconds once the sound's sample rate is
known, so reading a region back takes the rate:

```rust
const MUSIC_RATE: u32 = 44_100; // the rate the file was encoded at
let start = region.start_seconds(MUSIC_RATE);
let end: Option<f64> = region.end_seconds(MUSIC_RATE); // None: loops to the end of the sound
```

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
