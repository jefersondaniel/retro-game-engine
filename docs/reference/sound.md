+++
title = "Sound"
+++

Keep a `Sound` handle when several events should reuse the same audio content. The handle identifies a resource owned by `Audio`; it is not the samples themselves and it is not a currently playing voice. Loading the sound once lets your game play it many times.

A sound handle can be returned before loading has finished. Query `Audio::sound_status` and `sound_error` when readiness matters, such as a precisely timed music cue. Ordinary effects may use play-on-loading instead. Copying a handle neither copies the samples nor extends their lifetime.

## Example

The example uses `engine::prelude::*`; explicit `engine::` paths name types outside the prelude. Functions accepting `FrameContext` are helpers called from your game callback.

<!-- BEGIN COMPILED: sound -->

```rust
/// Whether the sound has loaded. A failed load is an error, so a loading
/// screen does not wait for it forever.
pub fn sound_ready(ctx: &mut FrameContext<'_>, sound: Sound) -> anyhow::Result<bool> {
    if let Some(error) = ctx.audio.sound_error(sound)? {
        anyhow::bail!("sound failed to load: {error}");
    }
    Ok(ctx.audio.sound_status(sound)? == ResourceStatus::Ready)
}
```
<!-- END COMPILED: sound -->

The helper receives a handle saved from `Assets::load_audio` or `Audio::create_sound`. Unload through the same owning audio service when your game no longer needs it. All aliases then become stale, and queued or active playback of that sound is stopped.

<!-- API: engine::Sound -->

## Learn More

Read the [audio guide](@/concepts/audio.md) for the complete workflow. Follow [Add text and sound](@/tutorials/add-text-and-sound.md) to connect playback to game input.
