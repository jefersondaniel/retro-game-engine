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
| Which files | WAV files, and OGG or MP3 files up to 30 seconds (or 8 MiB once decoded) | OGG and MP3 files longer than that |
| Memory | The whole decoded sound | A little at a time, while it plays |
| Starts | Instantly | After a short read |
| Typical use | Effects, voice lines, short jingles | Music, long ambience |

A three-minute track loaded whole would take about 30 MiB of memory;
streamed, it takes a small, fixed amount. So keep effects short and
uncompressed or OGG, and music in OGG.

| Platform | Pitch on streamed music | Loop point accuracy on streamed music |
|---|---|---|
| Desktop, Android, iOS, RetroArch | Yes | Exact |
| Browser | Ignored (plays at normal speed) | Within about one frame |

If a loop point in a browser must be exact, keep that track under 30 seconds
so it is loaded whole.

Desktop plays at most 16 streamed sounds at once (music and long ambience,
not effects). Starting a 17th returns an error; one that was waiting to
finish loading waits until a slot frees up.

## Cues That Must Start On Time

Playing a sound that is still loading starts it late, when it finishes
loading. That is fine for effects, but music that must start on a beat, or a
voice line synced to an animation, should wait until the sound is ready:

```rust
// In frame, until the music has started:
if self.music_playback.is_none() {
    if let Some(error) = ctx.audio.sound_error(self.music)? {
        anyhow::bail!("music failed to load: {error}");
    }
    if ctx.audio.sound_status(self.music)? == ResourceStatus::Ready {
        self.music_playback = Some(ctx.audio.play(self.music, PlayParams::default().looped())?);
    }
}
```

Even then, `play` starts the sound as soon as the device can, not on an
exact sample: there is no scheduled start.

## Limiting Overlapping Sounds

Every `play` starts a new playback, so twenty coins collected in one second
make twenty overlapping coin sounds, and a character who speaks twice
quickly talks over itself. Games usually want rules such as "at most three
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
