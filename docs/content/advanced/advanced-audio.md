+++
title = "Advanced Audio"
weight = 60
+++

A row of coins can trigger ten sounds in one game frame. Keep the score
from all ten and play only the last three. Then choose which sounds can
afford a late start and which belong in memory before play begins.

Start with the pickup in [Play effects and music](@/concepts/audio.md).
If your game creates samples itself, go to
[Fill a PCM stream](@/advanced/pcm-streams.md).

## Limiting overlapping sounds

A `Sound` identifies the recording. Each call to `play` gives you a
handle for one performance of it, called a voice. Turning down a group
changes how loud its voices are together. It leaves every voice running.

Put this helper beside your game in `src/lib.rs`. It keeps a queue with
the oldest request at the front. Use the same prelude imports as the
pickup example.

<!-- BEGIN COMPILED: bounded_pickups -->

```rust
use std::collections::VecDeque;

pub fn play_pickup(
    audio: &mut engine::Audio,
    sound: Sound,
    voices: &mut VecDeque<PlaybackHandle>,
) -> anyhow::Result<()> {
    voices.retain(|&voice| audio.playback_status(voice).is_alive());
    if !audio.is_unlocked() || audio.sound_status(sound)? != ResourceStatus::Ready {
        return Ok(());
    }
    if voices.len() == 3 {
        if let Some(oldest) = voices.pop_front() {
            audio.stop(oldest);
        }
    }
    voices.push_back(audio.play(sound, PlayParams::default().volume(0.25))?);
    Ok(())
}
```
<!-- END COMPILED: bounded_pickups -->

Add a field `voices: VecDeque<PlaybackHandle>` and initialize it with
`VecDeque::with_capacity(3)` in `new`. Only this helper should add to
the queue. Where you collect each coin, replace the old sound call with
`play_pickup(ctx.audio, self.ping, &mut self.voices)?`. Keep scoring
outside the helper. If playback errors should leave the game running,
log the error as in the original pickup helper instead of propagating it.

Try four calls in one frame after the file is ready and audio is unlocked.
Inspect the handles immediately after each call. Assuming successful starts
and no finishes, label them in order of arrival.

| Request | Handles kept | What changed |
|---|---|---|
| A, B, C | A, B, C | Three copies can overlap |
| D | B, C, D | A was stopped before D started |
| E after C finishes | B, D, E | Removing C made room without cutting off B |

A paused A still counts. Otherwise resuming paused sounds could break the
limit. A queued voice counts too. A stopped handle can stay in the queue
until the next pickup, so use [playback status](@/reference/playback-status.md)
to check an individual voice. Dropping a handle alone lets playback continue.

The order matters. Stopping first keeps the limit even during the switch.
If the replacement fails, the old sound is already gone. For a voice line
that must finish, skip the new request while the queue is full instead.
For characters who may interrupt themselves, use one queue per character
and change the comparison to one. Capacity alone only reserves memory.

Several copies of the same waveform starting together can add up to a
much louder peak. The helper starts each at a quarter volume. Check the
loudest burst with the music running too. If peaks flatten at the output
limit, lower the helper's volume from `0.25` and repeat the same burst.

## Cues that must start on time

The helper skips a late pickup. For a cue you need to keep, check
`sound_error` first so a broken file cannot leave you waiting forever.
Wait for both `ResourceStatus::Ready` and `is_unlocked()`, then request
playback once and save its handle. See the
[music startup example](@/concepts/audio.md#sounds-that-are-still-loading).
A browser drops a one-shot requested while locked. A loop can wait for
unlock and start after the scene that requested it. Stop that handle when
leaving the scene.

Even a ready sound has to reach the output device. There is no scheduled
start at an exact sample. Drive the score and animation from game time.
For a short cue that must repeat cleanly, compare the two playback paths
below before choosing the file.

## Short Sounds And Long Music

The engine plays a sound in one of two ways, and picks automatically:

| | **Loaded whole** | **Streamed** |
|---|---|---|
| Which files | Short WAV and OGG files, and short MP3 files outside the browser | Long OGG and MP3 files, and all browser MP3 files |
| Memory | The whole decoded sound | Decode buffers, and sometimes the whole compressed file |
| Starts | Once loaded and the host allows playback | May need more data before it can play |
| Typical use | Effects, voice lines, short jingles | Music, long ambience |

The resident limits are 30 seconds and 8 MiB of decoded 16-bit samples.
Exceeding either rejects a WAV file. OGG and MP3 can stream instead.
Streaming saves decoded sample memory. A compressed file supplied as bytes
still takes memory, and a browser can stream an MP3 directly from its URL.

| Platform | Pitch on streamed music | Loop point accuracy on streamed music |
|---|---|---|
| Desktop, Android, iOS, libretro | Yes | Mixer uses frame boundaries |
| Browser | Ignored (plays at normal speed) | The browser's media element loops whole files. The engine checks explicit loop regions once per game frame. Seeking can add a delay. |

For a precise browser loop, use a resident sound such as a WAV within both
limits. A short MP3 still streams. Give loop points in seconds when the
browser does not know the file's sample rate.

The software mixer allows 16 streamed voices at once. Starting another
ready voice can return an error. A voice already queued while loading
can wait for a slot.

The browser has a different limit: 16 streamed sounds installed or
installing, with at most 8 installs pending. A streamed file supplied
as bytes is limited to 16 MiB. Unload sounds you have finished with.
The byte limit does not apply to an MP3 streamed directly from a URL.

### Compare two versions of one loop

Make a four-second WAV at 48,000 Hz with a 440 Hz tone for the first
0.2 seconds and silence for the rest. Encode a copy as a 128 kb/s MP3.
Use each file in turn as the music in the same scene.
Insert `.pitch(2.0)` after `.looped()` in the
[volume menu](@/concepts/audio-settings.md) before the group setting.
Press Right once to unlock audio. Measure from the start of each
pulse to the start of the next so startup time stays out of the result.

Here are two 22-second recordings of web release builds in an unmuted
headless browser on one x86-64 Linux computer. The test measured the
output of a private audio server without a listening test.

| File | Pulse frequency | Pulse duration | Time between starts |
|---|---|---|---|
| Resident WAV | 880 Hz | 0.101 s | 2.000 s for all 10 intervals |
| Streamed MP3 | 440 Hz | 0.201 s | 4.010–4.011 s over 4 intervals |

The WAV doubled in pitch and ran twice as fast. The MP3 kept its
original pitch and speed. The MP3 looped as a whole file, so the engine's
per-frame region check did not run for it. The extra 10–11 ms could include
encoder padding or time spent restarting the loop. This test cannot
separate those causes or predict timing in another browser.

## Known Limits

These apply on desktop, Android, iOS and libretro, where the engine decodes
OGG and MP3 itself; in a browser, the browser decodes them.

- **OGG Vorbis plays in mono and stereo only.** A file with more channels
  is refused with the error "OGG Vorbis with N channels: the engine plays
  mono and stereo": when it loads, if the file begins with its Vorbis
  header, as ordinary files do; otherwise when the engine opens it, so a
  short sound ends failed and a long, streamed one fails when it plays.
  Re-encode it to stereo.
- **One rare stereo OGG layout decodes wrongly, without an error.** The
  decoder undoes a stereo file's channel coupling in the wrong order when
  the file declares two coupling steps. If stereo playback sounds
  wrong, try a fresh export with one coupling step.
- **Streamed MP3 trusts its length header.** A long MP3 whose Xing or Info
  header states fewer frames than it holds ends early. Rebuild the length
  header or re-encode the track.
- **A streamed sound with a loop region of a few frames is mostly
  silence.** Each loop reaches the mixer as a separate piece of a few
  frames, and only a few pieces arrive each time the mixer fills its buffer.
  Keep such a sound short enough to be loaded whole, or play its samples
  through a [PCM stream](@/advanced/pcm-streams.md).
- **Some OGG loops read the file from the start on each loop.** That happens
  when the loop starts in a later stream of a file made of several joined
  streams, or anywhere in a file whose first stream has a damaged page, or
  that has bytes before its first page. The loop is correct but costs more
  the further into the track it starts. A loop that starts in an intact
  first stream still jumps straight there. Export a single clean stream.
- **The engine does not limit the memory the OGG decoder asks for when it
  opens a file.** A crafted header can declare tables of tens of MiB, and a
  failed allocation ends the program; the limit on decoded sound memory
  does not cover this, and a bundled file is no safer than a downloaded one.
  Ship OGG files made by a trusted encoder, or re-encode them before
  shipping, and validate files that come from players or the network before
  loading them.

## Not Available Yet

There is no seeking within a sound, no fades or crossfades (lower the
volume over a few frames with `set_params` instead), no callback when a sound
ends (check `playback_status` each frame), and no way to start a sound
already paused. The [Platform Scene example](@/examples/platform-scene.md) shows
music, looping, pause, and effects together.
