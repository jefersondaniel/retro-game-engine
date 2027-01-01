+++
title = "PlaybackStatus"
+++

`PlaybackStatus` tells where one playback is in its life: queued while it waits for loading, audio unlock or a playback slot, playing, paused, or stopped. Query it with `Audio::playback_status` whenever the game needs to know whether a voice is still sounding, for example to sequence music or to keep a sound from interrupting itself.

The status is current as of the host's last audio preparation, which runs before every frame. A non-looping voice becomes `Stopped` once it has played to its end on every host; so does a voice that was stopped, failed, or suppressed. A stopped handle stays stopped: `play` returns a new handle.

## Example

The example uses `engine::prelude::*`; explicit `engine::` paths name types outside the prelude. Functions accepting `FrameContext` are helpers called from your game callback.

<!-- BEGIN COMPILED: playback_status -->

```rust
/// A voice slot that never cuts its own sound short: a new request waits
/// until the previous voice has finished.
pub fn play_unless_busy(
    ctx: &mut FrameContext<'_>,
    slot: &mut Option<PlaybackHandle>,
    sound: Sound,
) -> anyhow::Result<()> {
    if slot.is_some_and(|voice| ctx.audio.playback_status(voice).is_alive()) {
        return Ok(());
    }
    *slot = Some(ctx.audio.play(sound, PlayParams::default())?);
    Ok(())
}
```
<!-- END COMPILED: playback_status -->

<!-- API: engine::PlaybackStatus -->

## Learn More

[PlaybackHandle](@/reference/playback-handle.md) controls the voice. Read the [audio guide](@/concepts/audio.md) for the complete workflow.
