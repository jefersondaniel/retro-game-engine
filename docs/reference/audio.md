+++
title = "Audio"
+++

Play sound effects and music through the audio service in `FrameContext`. `Audio` owns installed sounds, playback instances, and groups; your game decides when a sound should start or stop. One loaded sound can be played several times at once, with a separate `PlaybackHandle` for each voice.

Request content through `Assets::load_audio`, then pass the returned `Sound` to `Audio::play`. A loading sound can queue until ready. On the browser, sound waits for the player's first click, tap, or key press: `is_unlocked` reports it, looping voices and game-fed PCM streams wait for unlock, and earlier one-shots are dropped. Keep the playback handle if you need transport control.

## Example

The example uses `engine::prelude::*`; explicit `engine::` paths name types outside the prelude. Functions accepting `FrameContext` are helpers called from your game callback.

<!-- BEGIN COMPILED: audio_voice -->

```rust
pub fn audio_voice(ctx: &mut FrameContext<'_>, sound: Sound) -> anyhow::Result<PlaybackHandle> {
    ctx.audio.play(sound, PlayParams::default().volume(0.7))
}
```
<!-- END COMPILED: audio_voice -->

Call this helper from a game callback with a `Sound` you previously obtained
from `Assets::load_audio`. It returns one playback handle; keep the original
sound handle in the scene that owns its eventual unload.

A failed sound can return a playback handle without producing sound.
While browser audio is locked, even a looping request for a failed sound
can remain queued until unlock.
Inspect `sound_status` and `sound_error` when your game needs to report a load
failure; a successful `play` call alone is not proof of audible playback.

`set_params` replaces live parameters rather than patching them. Keep your chosen `PlayParams` in game state when changing one field. A loop region is captured by the original `play` call and cannot be replaced later. Use `unload_sound` when the sound is no longer needed; it also stops its playbacks.

<!-- API: engine::Audio -->

## Learn More

Read the [audio guide](@/concepts/audio.md) for the complete workflow. Follow [Add text and sound](@/tutorials/add-text-and-sound.md) to connect playback to game input.
