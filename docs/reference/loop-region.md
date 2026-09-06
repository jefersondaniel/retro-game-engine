+++
title = "LoopRegion"
+++

Describe music with an introduction followed by a repeating section. Playback begins at the start of the resident sound, reaches the region end, then returns to the region start. Bounds are seconds from the beginning of the sound.

Choose the region in the original `Audio::play` request. The constructor rejects non-finite, negative, empty, or reversed ranges; the backend checks the end against the decoded duration. This precise resident-audio region is different from whole-file looping on streamed browser media.

## Example

The example uses `engine::prelude::*`; explicit `engine::` paths name types outside the prelude. Functions accepting `FrameContext` are helpers called from your game callback.

<!-- BEGIN COMPILED: loop_region -->

```rust
pub fn loop_region() -> anyhow::Result<PlayParams> {
    let region = LoopRegion::seconds(0.25..2.40)?;
    Ok(PlayParams::default().loop_region(region))
}
```
<!-- END COMPILED: loop_region -->

Pass these parameters to `Audio::play` with a resident sound long enough to contain the range. Later `set_params` calls cannot add, replace, clear, or disable the region captured at the original play. Stop this voice and start another to change that playback policy.

<!-- API: engine::LoopRegion -->

## Learn More

Read the [audio guide](/concepts/audio/) for the complete workflow. Follow [Add text and sound](/tutorials/add-text-and-sound/) to connect playback to game input.
