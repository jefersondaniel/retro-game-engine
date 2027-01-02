+++
title = "Fill a PCM stream without gaps"
weight = 61
+++

Use a PCM stream when your game makes the next piece of sound while
the previous piece plays. PCM means a sequence of sample values. You
supply those numbers directly. For a recording the engine can already
decode, use [file playback](@/advanced/advanced-audio.md) instead.

Here you'll make a steady tone, work out how much time the game has
to refill it and test what happens when the game falls behind. Start
with a running [Quick Start](@/quick-start/_index.md) game. You need
no sound file. To try changing notes first, open the
[PCM stream example](@/examples/pcm-stream.md). Use Right to start in
a browser. A click also toggles pause, which can make the first click
a confusing test of audio unlock.

## Keep one voice running

Copy these helpers into `src/lib.rs` beside your game implementation.
Keep the prelude import. The tone repeats because the calculation keeps
going around a circle. The phase records how far around it we got.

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

1. Give the game three fields, `stream: Sound`, `phase: f32` and
   `samples: Vec<i16>`.
2. In `new`, initialize them with `start_tone(ctx)?`, `0.0` and
   `Vec::with_capacity(2_205)` respectively.
3. Near the start of `frame`, before any early return, call
   `top_up_tone(ctx, self.stream, &mut self.phase, &mut self.samples)?`.
   Run the game and press a key if the browser is waiting for input.

Check for a steady 440 Hz tone. Resetting phase on every call can
introduce a jump where two pieces meet. Clearing the vector is safe
because the stream takes the samples during the push. The vector keeps
its allocation for next time.

The helper leaves the tone running. To add controls, keep the
`PlaybackHandle` returned by `play` alongside the sound, as the example
does. Pause and resume that handle. A second play on the same live
stream fails, and a loop region is invalid. For two independent voices
create two streams or mix the samples yourself. Unload the sound when
leaving the scene to stop playback and release the buffer.

## Count audio frames

One game frame is one opportunity to refill. One **audio frame** is
one instant of sound across all channels. At 22,050 Hz the output needs
22,050 audio frames per second at normal speed, however often the game
runs. A tenth of a second holds 2,205 frames.

| Format | Values in the first two frames | Values for 100 ms at 22,050 Hz |
|---|---|---|
| Mono | first, second | 2,205 |
| Stereo | left, right, left, right | 4,410 |

Both the free count and the return value of `push_pcm` count frames.
The mono helper generates exactly the free count. If a decoder gives
you stereo data in larger pieces, keep the part that didn't fit.
Use this helper only with a two-channel stream. It returns the number
of **values** to skip in the pending slice next time.

<!-- BEGIN COMPILED: stereo_frames -->

```rust
pub fn send_stereo(
    audio: &mut engine::Audio,
    stream: Sound,
    pending: &[i16],
) -> anyhow::Result<usize> {
    let accepted_frames = audio.push_pcm(stream, pending)?;
    Ok(accepted_frames * 2)
}
```
<!-- END COMPILED: stereo_frames -->

Try the arithmetic with a three-frame buffer before starting playback.
Push two pairs, then offer two more pairs. Only one pair fits on
the second call. Advance by two values and save the last pair. When
the buffer is full a push can accept zero. Return to the game and try
again next frame. A slice ending with an unpaired left value gives an
error even if there is room. Carry that value over until its partner
arrives.

## Choose how far ahead to write

At normal speed, divide the number of waiting frames by the sample
rate to get seconds of sound in the queue. For example, if 441 of
2,205 slots are free before the refill, 1,764 frames remain, or 80 ms.
A change of note written now waits behind those frames. The device can
add more delay.

At 60 game frames per second a refill usually has to replace about
368 mono values. Writing exactly 368 every time assumes a steady game
clock. A slow frame can use much more. Read the free count each time
and size the queue for the longest interval you need to cover. The
default is about a quarter second. The allowed range is one audio
frame through four seconds.

### Test a short buffer

Change only the duration in `start_tone`. Try 0.01 seconds, then 0.1.
For each run record ten seconds after startup. Keep the game at the
same frame rate and note the longest interval between refills. At
60 updates per second even a full 10 ms queue holds less than one
update interval. A full 100 ms queue can cover several such intervals.

Look for stretches of silence between pieces of tone. Count quiet
intervals lasting at least 5 ms and report the longest. A single sample
near zero is normal for a sine wave. If the free count reaches capacity,
the queue drained, but that reading alone cannot tell you how long it
was empty. The software mixer fills missing output with silence and
continues when more samples arrive. You don't need to start another
voice.

For a small example, the software mixer test supplies 10, 20 and 30
for five mono output frames at the same rate. It gets 10, 20, 30, 0, 0.
After a push of 40 and 50 the next three outputs are 40, 50, 0.

### What changed in a recording

The [PCM stream example](@/examples/pcm-stream.md) starts on a lower
note than the helper above. A desktop test left that note playing and
changed only `BUFFER_SECONDS`. It ran on one x86-64 Linux computer with
a virtual display and the software renderer. Each measurement covers
ten seconds of recorded output from a private audio server after
skipping the first second. Nobody judged the sound by ear.

| Buffer | Runs below −60 dBFS for at least 5 ms | Longest run | RMS level |
|---|---|---|---|
| 100 ms | 0 | None | −22.2 dBFS |
| 10 ms | 340 | 11 ms | −24.4 dBFS |

The 100 ms recording measured 261.6 Hz with a peak of −19.2 dBFS.
With 10 ms of space, 34.7% of the recording was quiet. The average
level changed by only 2.2 dB, so checking level alone could miss how
often the tone broke up. The longer buffer covered this run. Test
again under your game's heaviest load before choosing a size.

Repeat with the interactive example and change notes with Right.
Compare the time from the key press to the frequency change. Choose
the shortest queue that covers the slow frames you measured. If a
long calculation still interrupts playback, prepare blocks in a
[worker](@/concepts/background-work.md) and push them from the game
thread.

## Account for browser scheduling

The browser has a second place where sound can wait. Once per game
frame the engine hands queued samples to the browser in pieces of up
to 50 ms, aiming to schedule about 150 ms ahead. Those samples no
longer occupy slots in your queue. A full set of free slots can
therefore coexist with sound already scheduled to play.

If the page stops updating, only the scheduled pieces can play during
the stall. A larger game queue alone cannot feed the browser while the
page is stuck. After a gap the engine schedules a restart about 20 ms
ahead of the audio clock. Pausing cancels scheduled pieces and loses
those samples. For a gap test leave the voice running throughout and
record deliberate pauses separately.
