+++
title = "PlayParams"
+++

Choose the volume, stereo position, pitch, looping, and group for one playback. Start with `PlayParams::default()` and use fluent methods to express the differences you want. These values describe a voice, not the underlying `Sound` asset.

Defaults are volume 1, centered pan 0, pitch 1, one-shot playback, no loop region, and no group. Pan conventionally runs from −1 at the left to +1 at the right; pitch 2 plays at twice the source rate. Prefer finite values and positive pitch for portable playback.

Every host applies volume and pan with the same balance law. The software
mixer applies pitch to every voice; in the browser, resident sounds apply pitch
but streamed media does not. These parameters therefore describe the shared
request without guaranteeing identical audible effects on every backend. See the
[audio limitations](@/advanced/advanced-audio.md) when choosing a content route.

## Example

The example uses `engine::prelude::*`; explicit `engine::` paths name types outside the prelude. Functions accepting `FrameContext` are helpers called from your game callback.

<!-- BEGIN COMPILED: play_params -->

```rust
pub fn play_params() -> PlayParams {
    PlayParams::default().volume(0.6).pan(-0.25).pitch(1.05)
}
```
<!-- END COMPILED: play_params -->

When updating an existing voice, supply the complete desired parameters to `Audio::set_params`. Starting again from defaults also resets fields you did not reapply, including group membership. Loop-region capture is the exception: its original bounds remain attached to that voice.

<!-- API: engine::PlayParams -->

## Learn More

Read the [audio guide](@/concepts/audio.md) for the complete workflow. Follow [Add text and sound](@/tutorials/add-text-and-sound.md) to connect playback to game input.
