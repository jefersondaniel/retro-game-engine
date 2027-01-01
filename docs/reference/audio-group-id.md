+++
title = "AudioGroupId"
+++

Create an `AudioGroupId` once in `Game::new` for each volume control.
Pass it to `PlayParams::group` every time you start a sound that should
follow that control. Two plays of the same file can use different groups.

A new group starts at 1. Calling `set_group_volume` changes the multiplier
for current and future plays. At 0.5 a sound with its own volume of 0.6
gets 0.3. At zero a playing sound advances silently.

## Example

Use this helper with `use engine::prelude::*;` in `src/lib.rs`.

<!-- BEGIN COMPILED: audio_group -->

```rust
pub fn audio_group(ctx: &mut FrameContext<'_>, sound: Sound) -> engine::Result<AudioGroupId> {
    let group = ctx.audio.create_group()?;
    ctx.audio.set_group_volume(group, 0.5)?;
    ctx.audio.play(sound, PlayParams::default().group(group))?;
    Ok(group)
}
```
<!-- END COMPILED: audio_group -->

Call this once with a loaded effect. Keep the group for later effects.
Use `ctx.audio.stop_group(group)?` to stop its members and keep the
setting. Use `ctx.audio.destroy_group(group)?` to stop them and release
the group. Unload the sounds separately when you leave the scene.

<!-- API: engine::AudioGroupId -->

## Learn More

[Save music and effect levels](@/concepts/audio-settings.md) and restore them before playback.
