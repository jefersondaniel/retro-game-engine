+++
title = "AudioGroupId"
+++

Use an audio group to stop a related set of voices together, such as dialogue belonging to the current scene. `AudioGroupId` identifies the group inside its owning `Audio` service. Assign each voice to the group with `PlayParams::group` when starting playback.

A group also scales volume: `set_group_volume` multiplies each member's own volume, including voices started later, so a music group and an effects group give players separate volume settings. It has no effects of its own. `stop_group` stops current members and leaves the group available for later plays. `destroy_group` stops its members and releases the group; later non-cleanup uses are stale errors.

## Example

The example uses `engine::prelude::*`; explicit `engine::` paths name types outside the prelude. Functions accepting `FrameContext` are helpers called from your game callback.

<!-- BEGIN COMPILED: audio_group -->

```rust
pub fn audio_group(ctx: &mut FrameContext<'_>, sound: Sound) -> anyhow::Result<AudioGroupId> {
    let group = ctx.audio.create_group()?;
    ctx.audio.play(sound, PlayParams::default().group(group))?;
    Ok(group)
}
```
<!-- END COMPILED: audio_group -->

Keep the returned group in your scene. Call `ctx.audio.stop_group(group)?` to silence its current voices, or `ctx.audio.destroy_group(group)?` during teardown. The group does not own the sound asset, so unload scene-owned sounds separately.

<!-- API: engine::AudioGroupId -->

## Learn More

Read the [audio guide](@/concepts/audio.md) for the complete workflow. Follow [Add text and sound](@/tutorials/add-text-and-sound.md) to connect playback to game input.
