+++
title = "Advanced Audio"
weight = 60
+++

## What This Page Adds

[Audio](@/concepts/audio.md) covers playing sounds, volume, looping, groups,
and generated sound. This page covers what comes up as a game's sound grows:
which files to use and how the engine plays them, limits on overlapping
sounds, cues that must start on time, and how platforms differ.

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
| Desktop, Android, iOS, RetroArch | Yes | Exact |
| Browser | Ignored (plays at normal speed) | Checked once per frame. Seeking can add a further delay. |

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

## Cues That Must Start On Time

Playing a sound that is still loading can start it late. A one-shot effect
requested before browser audio unlocks is dropped. For music or a voice
line that goes with an animation, check both the sound and the host:

```rust
// In frame, until the music has started:
if self.music_playback.is_none() {
    if let Some(error) = ctx.audio.sound_error(self.music)? {
        anyhow::bail!("music failed to load: {error}");
    }
    if ctx.audio.sound_status(self.music)? == ResourceStatus::Ready
        && ctx.audio.is_unlocked()
    {
        self.music_playback = Some(ctx.audio.play(self.music, PlayParams::default().looped())?);
    }
}
```

Even then, `play` starts the sound as soon as the device can, not on an
exact sample: there is no scheduled start.

## Limiting Overlapping Sounds

Separate plays of a sound file can overlap. Many quick pickups can make
a loud burst, and a character who speaks twice quickly can talk over
itself. Games usually want rules such as "at most three
of this sound at once" or "a new voice line stops the previous one". Keep
the `PlaybackHandle`s you started and decide before each `play`:

```rust
use std::collections::VecDeque;

/// Plays a sound with at most `limit` copies at once; the oldest stops.
struct LimitedSound {
    sound: Sound,
    limit: usize,
    playing: VecDeque<PlaybackHandle>,
}

impl LimitedSound {
    fn play(&mut self, ctx: &mut FrameContext<'_>, params: PlayParams) -> anyhow::Result<()> {
        // Forget playbacks that already ended.
        self.playing
            .retain(|&handle| ctx.audio.playback_status(handle).is_alive());
        if self.limit == 0 {
            return Ok(());
        }
        if self.playing.len() >= self.limit {
            if let Some(oldest) = self.playing.pop_front() {
                ctx.audio.stop(oldest);
            }
        }
        self.playing.push_back(ctx.audio.play(self.sound, params)?);
        Ok(())
    }
}
```

A "one voice line per character" rule is the same with a limit of 1, one
`LimitedSound` per character.

Use these rules for what the player hears, not for game logic: when a sound
ends depends on the platform's audio device.

## Generated Sound: Timing

A [PCM stream](@/concepts/audio.md#game-fed-pcm-streams) plays samples your
game pushes. Keep its buffer longer than your slowest frame: a game that
pushes once per frame at 60 frames per second needs more than about 17 ms,
and 0.1 s leaves room for slow frames. In a browser, pushed samples are
scheduled about 0.15 s ahead, so a pause in the page longer than that leaves
a gap, and pausing the stream drops what was already scheduled. If computing
the samples is expensive, do it in a [background worker](@/concepts/background-work.md)
and push the results from `frame`.

## Known Limits

These apply on desktop, Android, iOS and RetroArch, where the engine decodes
OGG and MP3 itself; in a browser, the browser decodes them.

- **OGG Vorbis plays in mono and stereo only.** A file with more channels
  is refused with the error "OGG Vorbis with N channels: the engine plays
  mono and stereo": when it loads, if the file begins with its Vorbis
  header, as ordinary files do; otherwise when the engine opens it, so a
  short sound ends failed and a long, streamed one fails when it plays.
  Earlier versions loaded a short one and played only its first two
  channels (front left and centre), and refused a long one. Re-encode it to
  stereo: `ffmpeg -i in.ogg -ac 2 -c:a libvorbis out.ogg`.
- **One rare stereo OGG layout decodes wrongly, without an error.** The
  decoder undoes a stereo file's channel coupling in the wrong order when
  the file declares two coupling steps. No encoder tested writes that
  (libvorbis and FFmpeg's own encoder, at several settings; 167 stereo
  files from varied sources all declare one step). If a stereo OGG sounds
  wrong only in this engine, re-encode it with libvorbis.
- **Streamed MP3 trusts its length header.** A long MP3 whose Xing or Info
  header states fewer frames than it holds ends early. Rewrite the header
  with `ffmpeg -i in.mp3 -c copy out.mp3`, or re-encode it.
- **A streamed sound with a loop region of a few frames is mostly
  silence.** Each loop reaches the mixer as a separate piece of a few
  frames, and only a few pieces arrive each time the mixer fills its buffer.
  Keep such a sound short enough to be loaded whole, or play its samples
  through a [PCM stream](@/concepts/audio.md#game-fed-pcm-streams).
- **Some OGG loops read the file from the start on each loop.** That happens
  when the loop starts in a later stream of a file made of several joined
  streams, or anywhere in a file whose first stream has a damaged page, or
  that has bytes before its first page. The loop is correct but costs more
  the further into the track it starts. A loop that starts in an intact
  first stream still jumps straight there. Re-encode such a file to one
  clean stream: `ffmpeg -i in.ogg -c:a libvorbis out.ogg`.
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
