+++
title = "LoopRegion"
+++

Describe music with an introduction followed by a repeating section. Playback begins at the start of the sound, reaches the region end, then returns to the region start. Bounds are seconds or sample frames from the beginning of the sound; frames count at the sound's own sample rate, the way music tools and loop tags report loop points. An open end (`start..`) loops through the end of the sound.

Choose the region in the original `Audio::play` request. The constructors reject empty or reversed ranges, and seconds that are non-finite or negative; keep the region inside the sound, since streamed playback may not reject an out-of-range end. Regions work on resident and streamed sounds. The browser checks streamed media once per frame and may take longer to seek. Use seconds for a URL-backed MP3 whose source rate is unknown, and a resident sound for a precise seam.

## Example

The example uses `engine::prelude::*`; explicit `engine::` paths name types outside the prelude. Functions accepting `FrameContext` are helpers called from your game callback.

<!-- BEGIN COMPILED: loop_region -->

```rust
pub fn loop_region() -> anyhow::Result<PlayParams> {
    // Loop points in sample frames; `LoopRegion::seconds(4.2..38.6)` is the
    // same region in seconds for a 44.1 kHz sound, and `185_220..` would loop
    // through the end of the sound.
    let region = LoopRegion::frames(185_220..1_702_260)?;
    Ok(PlayParams::default().loop_region(region))
}
```
<!-- END COMPILED: loop_region -->

Pass these parameters to `Audio::play` with a sound long enough to contain the range. Later `set_params` calls cannot add, replace, clear, or disable the region captured at the original play. Stop this voice and start another to change that playback policy.

<!-- API: engine::LoopRegion -->

## Learn More

Read the [audio guide](@/concepts/audio.md) for the complete workflow. Follow [Add text and sound](@/tutorials/add-text-and-sound.md) to connect playback to game input.
