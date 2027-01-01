+++
title = "Audio"
weight = 100
+++

## Playing A Sound

Load a sound once, then play it whenever something happens:

```rust
// In new: load the sound and keep its handle in your game struct.
let jump_sound = ctx.assets.load_audio("game/sounds/jump.ogg");

// In frame, when the player jumps:
ctx.audio.play(self.jump_sound, PlayParams::default())?;
```

Three types take part:

| Type | What it is |
|---|---|
| `Sound` | A handle to audio data. `load_audio` returns it while the file may still be loading. Keep it for later plays. |
| `PlaybackHandle` | One playing instance, returned by `play`. Keep it to pause, stop, or change that one playback, such as the music. Sound effects usually ignore it. |
| `AudioGroupId` | A volume control shared by several playbacks, such as all music ([Volume groups](#volume-groups)). |

Two plays of the same sound file can overlap. A game-fed PCM stream
allows only one playback at a time.

## Volume, Pan, And Pitch

`PlayParams` sets how one playback sounds:

| Setting | Default | Range and meaning |
|---|---|---|
| `volume(v)` | `1.0` | `0.0` is silent, `1.0` is the file's own loudness |
| `pan(p)` | `0.0` (center) | `-1.0` is full left, `1.0` full right |
| `pitch(p)` | `1.0` | `2.0` plays an octave higher and twice as fast; `0.5` an octave lower and half speed |
| `looped()` | off | Repeats the whole sound until stopped |
| `loop_region(...)` | none | Plays an intro once, then repeats a part ([Looping](#looping)) |
| `group(g)` | none | Puts the playback in a volume group |

```rust
// A hit sound that comes from where the enemy is, a little random in pitch
// so repeated hits do not sound identical (`variation` from your own RNG).
let pan = (enemy_x / screen_width) * 2.0 - 1.0;
ctx.audio.play(
    hit_sound,
    PlayParams::default().pan(pan).pitch(1.0 + variation * 0.1),
)?;
```

Pan works on every host. In a browser, streamed music ignores pitch.
Use a short, fully decoded sound when a pitch change matters there.

## Which Files To Use

| File | Use it for |
|---|---|
| WAV | Short sound effects. The engine reads and converts the samples when loading. |
| OGG (Vorbis) | Effects and music; much smaller than WAV |
| MP3 | Music, when that is what you have |

A WAV file must fit both limits: 30 seconds and 8 MiB of decoded 16-bit
samples. A larger WAV fails to load. Use OGG or MP3 for long music.
The engine can decode these a little at a time as they play. It may still
keep the whole compressed file in memory. Browsers stream MP3 even when
it is short. See [Advanced audio](@/advanced/advanced-audio.md).

A game that generates sound itself, such as a synthesizer, can also make a
`Sound` from raw samples (`ctx.audio.create_sound(SoundPayload::Pcm(...))`) or
stream them ([Game-fed PCM streams](#game-fed-pcm-streams)).

## Knowing When A Sound Ends

`ctx.audio.playback_status(handle)` says where one playback is:

| Status | Meaning |
|---|---|
| `Queued` | Waiting for the sound to load, browser audio to unlock, or room to start a queued voice. |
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
is empty it plays silence, and it continues when samples arrive. A frame that
takes longer than the buffer empties it, while loaded sounds play on. Latency is the
buffer, plus about 0.15 s scheduled ahead in a browser. See the
[PCM Stream example](@/examples/pcm-stream.md).

## Sounds That Are Still Loading

You can call `play` before a sound has loaded. When the host allows
playback, the request waits for the sound. A load failure ends the request.

For a cue that must start with an animation, wait for both
`ctx.audio.sound_status(sound)? == ResourceStatus::Ready` and
`ctx.audio.is_unlocked()`. Check `ctx.audio.sound_error(sound)?` for a
failure. Even then, the audio device decides when the sound is heard.
There is no way to schedule a start on an exact sample.

**In a browser**, sound cannot play until the player's first click, tap, or
key press: browsers block it. Until then `ctx.audio.is_unlocked()` is false.
Looping sounds and game-fed PCM streams wait for the unlock. One-shot effects
requested before it are dropped, so they do not all play at once late, and
the browser console says so once. Every other platform is always unlocked. Ask for the click on your own screen if
sound matters:

```rust
// The title music can be started right away; it waits for the unlock.
if !ctx.audio.is_unlocked() {
    // draw "Click or press any key to enable sound"
}
```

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

## Pausing And Stopping

Each `play` returns a `PlaybackHandle` that controls that one playback. Keep
the handles of sounds you will need to control, such as the music.

**A pause menu** pauses the music, then resumes it:

```rust
// Opening the pause menu.
ctx.audio.pause(self.music)?;

// Closing it.
ctx.audio.resume(self.music)?;
```

**Changing a playing sound**, for example lowering the music under
dialogue, replaces its settings:

```rust
ctx.audio.set_params(self.music, PlayParams::default().volume(0.4))?;
```

**Leaving a level** stops its sounds:

```rust
ctx.audio.stop(self.music);           // one playback
ctx.audio.stop_group(self.effects)?;  // every playback in a group
ctx.audio.stop_all();                 // everything
```

`pause`, `resume`, `set_params`, and `stop_group` return a `Result`;
`stop` and `stop_all` cannot fail. Pausing or stopping a playback that has
already ended does nothing. A sound paused while still loading starts only
when resumed. Calling `pause` right after `play` may let a ready sound be
heard for an instant: there is no way to start a sound already paused.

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

Loop regions work on resident and streamed sounds. The software mixer uses
sample positions. For streamed browser audio the engine checks the position
once per frame and seeks when it crosses a loop boundary. The seek can
take longer than a frame. Use a resident sound for a precise seam.

For an MP3 streamed from a URL, the browser backend may not know the
original sample rate. It then uses the audio context's rate to interpret
frame numbers. Give the loop points in seconds for that case.

## Freeing Sounds

`ctx.audio.unload_sound(sound)` frees a sound's memory and stops every
playback of it, so unloading a level's music also silences it. Calling it
twice is harmless.

Do not use the moment a sound ends to drive game rules, such as ending a
level: how long playback takes depends on the platform's audio device. Use
your own timers for rules, and sound for feedback.

**Next:** [Assets and loading](@/concepts/assets-loading.md) covers loading
files in more depth. The [Platform Scene example](@/examples/platform-scene.md)
has music, looping, pause, and sound effects;
[Advanced audio](@/advanced/advanced-audio.md) covers formats and limits.
