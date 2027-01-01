+++
title = "PlaybackStatus"
+++

Call `ctx.audio.playback_status(handle)` to decide when to allow
another play. A request can be `Queued` while it waits for the file,
permission or room to start. Both `Playing` and `Paused` count as alive
too, even at zero volume.

The host processes completion before each frame. A finished, cancelled,
failed or dropped request can all give you `Stopped`. Check the sound's
load error separately if you need to know why. A stopped handle stays
stopped. Each new call to `play` gives you a different handle.

## Example

Use this helper with `use engine::prelude::*;` in `src/lib.rs`.

<!-- BEGIN COMPILED: playback_status -->

```rust
/// Ignore another press while the previous request is still alive.
pub fn play_unless_busy(
    ctx: &mut FrameContext<'_>,
    slot: &mut Option<PlaybackHandle>,
    sound: Sound,
) -> engine::Result<()> {
    if slot.is_some_and(|voice| ctx.audio.playback_status(voice).is_alive()) {
        return Ok(());
    }
    *slot = Some(ctx.audio.play(sound, PlayParams::default())?);
    Ok(())
}
```
<!-- END COMPILED: playback_status -->

Keep the slot in your game, initially `None`. Call the helper on each
press. It skips presses during loading, playback and pause. Once the
handle reports `Stopped`, the next press can start a new play.

<!-- API: engine::PlaybackStatus -->

## Learn More

[PlaybackHandle](@/reference/playback-handle.md) controls the voice. Read the [playback diagram](@/concepts/audio.md#knowing-when-a-sound-ends) for the complete workflow.
