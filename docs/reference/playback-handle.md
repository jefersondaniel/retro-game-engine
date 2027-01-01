+++
title = "PlaybackHandle"
+++

Control one occurrence of a sound. Each call to `Audio::play` returns a playback handle, so overlapping plays of the same `Sound` can be paused or stopped independently. Keep it in game state when a sound must follow a screen or interaction.

A playback handle is not a sound resource and cannot start playback by itself. Stopping the voice does not unload the sound. Once a voice has stopped, finished, failed, or been suppressed by the host, transport calls are accepted no-ops; resuming it does not start a new voice. `Audio::playback_status` reports `Stopped` for all these cases. Check the sound's load error separately ([PlaybackStatus](@/reference/playback-status.md)).

## Example

The example uses `engine::prelude::*`; explicit `engine::` paths name types outside the prelude. Functions accepting `FrameContext` are helpers called from your game callback.

<!-- BEGIN COMPILED: playback_handle -->

```rust
pub fn pause_voice(ctx: &mut FrameContext<'_>, voice: PlaybackHandle) -> anyhow::Result<()> {
    ctx.audio.pause(voice)?;
    Ok(())
}
```
<!-- END COMPILED: playback_handle -->

Call `resume` when the game should continue this voice, or `stop` to end it. An already-ready sound can begin immediately, so `play` followed by `pause` is not a guaranteed initially-paused constructor. The raw number is diagnostic only, not a save-file identity.

<!-- API: engine::PlaybackHandle -->

## Learn More

Read the [audio guide](@/concepts/audio.md) for the complete workflow. Follow [Add text and sound](@/tutorials/add-text-and-sound.md) to connect playback to game input.
