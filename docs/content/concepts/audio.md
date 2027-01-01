+++
title = "Play effects and music"
weight = 100
+++

Play a coin sound once per pickup and keep one music track running
between pickups. You can pause the music while the player tries a sound
effect. In a browser, you can also tell a missing file from a sound
waiting for a click.

To try both sounds together, run the [volume menu](@/concepts/audio-settings.md)
in a copy of [Quick Start](@/quick-start/_index.md). It uses the pack's
`assets/sounds/coin.wav` and `assets/music/adventure.ogg`.
For just the pickup, use the helper below.

## Playing a sound

Put this helper from [Collect coins](@/tutorials/add-text-and-sound.md)
beside `impl Game` in `src/lib.rs`. It uses the Quick Start imports.

<!-- BEGIN COMPILED: pickup-sound -->

```rust
const PING: &str = "assets/sounds/coin.wav";

fn play_coin(ctx: &mut FrameContext<'_>, sound: Sound) -> anyhow::Result<()> {
    if let Some(error) = ctx.audio.sound_error(sound)? {
        engine::log::warn!("Could not load {PING}: {error}");
        return Ok(());
    }

    if ctx.audio.is_unlocked() && ctx.audio.sound_status(sound)? == ResourceStatus::Ready {
        if let Err(error) = ctx.audio.play(sound, PlayParams::default()) {
            engine::log::warn!("Could not play {PING}: {error}");
        }
    }
    Ok(())
}
```
<!-- END COMPILED: pickup-sound -->

Add a `ping: Sound` field to your game. In `new`, initialize it with
`ctx.assets.load_audio(PING)`. In `frame`, call `play_coin(ctx, self.ping)?`
where you increase the score. Calling it every frame the player touches
a coin could play many copies on top of each other.

The helper skips a pickup sound that would arrive late. For music we
usually want the opposite.

## Sounds that are still loading

Here is the startup code from the volume menu's `new`. The pair
`levels` holds music and effects settings from zero to four.
The menu deliberately tries one coin immediately so you can compare
a single play with a loop.

<!-- BEGIN COMPILED: start-mix -->

```rust
        let music_group = ctx.audio.create_group()?;
        let effects = ctx.audio.create_group()?;
        ctx.audio
            .set_group_volume(music_group, levels[0] as f32 / 4.0)?;
        ctx.audio
            .set_group_volume(effects, levels[1] as f32 / 4.0)?;

        let song = ctx.assets.load_audio("assets/music/adventure.ogg");
        let chime = ctx.assets.load_audio("assets/sounds/coin.wav");
        let music = ctx
            .audio
            .play(song, PlayParams::default().looped().group(music_group))?;
        // Try one coin at startup so we can compare it with the loop.
        let coin = ctx
            .audio
            .play(chime, PlayParams::default().group(effects))?;
```
<!-- END COMPILED: start-mix -->

`load_audio` gives you a [Sound](@/reference/sound.md) you can reuse.
`play` gives you a [PlaybackHandle](@/reference/playback-handle.md)
for this one request. Read the two columns on the menu separately.

| File status | What to check |
| --- | --- |
| `Loading` or `Installing` | The engine is getting the file or preparing it for playback. |
| `Ready` | The sound is installed. Check the unlock prompt and playback column next. |
| `Failed` | Read `sound_error` in the log. Check the path, letter case and format. |

In a browser, leave the page untouched at first. If it asks for a click,
look for `Queued` beside Music and `Stopped` beside Coin. Click inside
the game and wait for `Unlocked`. The loop can start when ready.
While locked, the engine drops one-shot effects like that first coin.
Press Space for a **new** coin.
A browser may already allow sound, or suspend it again later.
Check `is_unlocked()` each frame you need the prompt. A tap or key
press can also request permission, which may arrive after that input.

Request the loop once. If you repeatedly stop and replace it while
locked, the engine still checks those old handles at unlock. Enough
of them can delay the live request by several frames.

## Knowing when a sound ends

```text
play succeeds
  ├─ locked one-shot ──────────────────────────> Stopped
  ├─ waiting for file, unlock or room ─> Queued
  │                                      ▼ can start
  └─ ready and allowed ────────────────> Playing ── end ──> Stopped
                                         │   ▲
                                   pause │   │ resume
                                         ▼   │
                                         Paused
```

*One handle from request to finish.* You can also pause a queued
request. Resuming lets it try to start once its conditions are met.
Stopping, unloading or a playback failure can end a request early.
A loop repeats instead of taking the end arrow.

[PlaybackStatus](@/reference/playback-status.md) reports `is_alive()`
for queued, playing and paused requests. `Playing` alone cannot tell
you whether the speakers produced sound. Check for a muted group or
tab. Use a game timer for rules that must run even if audio fails.

## Pausing and stopping

The menu binds Enter to Start and Space to A in `config`. Here is
how `frame` handles each press. The second sound and group
(index 1) belong to the coin.

<!-- BEGIN COMPILED: music-keys -->

```rust
        if player.start().pressed() {
            if ctx.audio.playback_status(self.music) == PlaybackStatus::Paused {
                ctx.audio.resume(self.music)?;
            } else {
                ctx.audio.pause(self.music)?;
            }
        }
        if player.a().pressed() && ctx.audio.is_unlocked() {
            self.coin = ctx
                .audio
                .play(self.tracks[1], PlayParams::default().group(self.groups[1]))?;
        }
```
<!-- END COMPILED: music-keys -->

Try Enter, Space, Enter. Check that only the music changes to `Paused`
and that the coin can finish independently. A ready sound can start
briefly if you pause immediately after `play`.

When leaving the scene, `ctx.audio.stop(self.music)` ends that play.
`resume` cannot restart it. Call `play` again with the saved sound.
`stop_all()` ends even queued and paused requests.

## Volume groups

Create one [group](@/reference/audio-group-id.md) per control.
A sound at volume 0.6 in a group at 0.5 plays with a multiplier of 0.3.
[Save both controls](@/concepts/audio-settings.md) to restore them
before the first note.

## Volume, pan, and pitch

[PlayParams](@/reference/play-params.md) starts at volume 1, center
pan and normal speed. Pan from −1 (left) to 1 (right). Pitch 2 doubles
speed and raises the sound an octave where supported. Browser streams
ignore pitch. Keep the original settings when changing one with
`set_params` or you can lose the group and whole-track loop.

## Looping

Use `looped()` for the whole track. For an intro, replace it in the
startup code with `loop_region(LoopRegion::seconds(4.0..)?)` on a track
longer than four seconds. The first pass starts at zero. Each repeat
starts at four seconds. To change [the region](@/reference/loop-region.md),
stop and play again. Browser streams check the boundary once per frame
and seeking can add a gap.

## Which files to use

WAV works for short effects. The engine converts the samples and rejects
WAV above 30 seconds or 8 MiB of decoded 16-bit samples. For longer
tracks use mono or stereo OGG Vorbis or MP3. Streaming can still keep
the compressed file in memory. Browser MP3 always streams.
See [format limits](@/advanced/advanced-audio.md).

## Game-fed PCM streams

Making your own samples? See the [checked tone helper](@/reference/pcm-stream-config.md)
and [PCM stream example](@/examples/pcm-stream.md) for filling the buffer
as it plays.

## Freeing sounds

`ctx.audio.unload_sound(sound)?` stops all plays of that sound and
invalidates every copy of its handle. Repeating the unload is harmless.
See [freeing resources](@/concepts/resource-lifetime.md).

**Next** — [Add saved volume controls](@/concepts/audio-settings.md).
