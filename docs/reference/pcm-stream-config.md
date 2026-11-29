+++
title = "PcmStreamConfig"
+++

`PcmStreamConfig` describes a sound the game feeds itself: its sample rate, its channel count (mono or interleaved stereo), and how many frames it buffers ahead of playback. Use a PCM stream for audio the game makes: a synthesizer, a tracker or MIDI player, or a decoder for a format the engine does not load.

Create the stream with `Audio::create_pcm_stream`, play it like any sound, and top it up every frame: `pcm_stream_free_frames` says how many frames fit and `push_pcm` takes them. A stream plays one voice at a time, takes no loop region, and never ends on its own; while it is empty it plays silence and continues when samples arrive. The buffer trades latency for safety against slow frames. A quarter second is the default; in a browser, about 0.15 s more is scheduled ahead in the audio graph.

## Example

The example uses `engine::prelude::*`; explicit `engine::` paths name types outside the prelude. Functions accepting `FrameContext` are helpers called from your game callback.

<!-- BEGIN COMPILED: pcm_stream_config -->

```rust
/// Pushes as much of a 440 Hz sine tone as the stream can take this frame.
pub fn top_up_tone(
    ctx: &mut FrameContext<'_>,
    stream: Sound,
    phase: &mut f32,
    samples: &mut Vec<i16>,
) -> anyhow::Result<()> {
    let free = ctx.audio.pcm_stream_free_frames(stream)?;
    samples.clear();
    for _ in 0..free {
        samples.push(((*phase * std::f32::consts::TAU).sin() * 8_000.0) as i16);
        *phase = (*phase + 440.0 / 22_050.0).fract();
    }
    ctx.audio.push_pcm(stream, samples)?;
    Ok(())
}

pub fn start_tone(ctx: &mut FrameContext<'_>) -> anyhow::Result<Sound> {
    let stream = ctx
        .audio
        .create_pcm_stream(PcmStreamConfig::new(22_050, 1).buffer_seconds(0.1))?;
    ctx.audio.play(stream, PlayParams::default().volume(0.3))?;
    Ok(stream)
}
```
<!-- END COMPILED: pcm_stream_config -->

<!-- API: engine::PcmStreamConfig -->

## Learn More

The [PCM Stream example](@/examples/pcm-stream.md) plays a tone you can retune. Read the [audio guide](@/concepts/audio.md) for groups, pause, and the browser unlock.
