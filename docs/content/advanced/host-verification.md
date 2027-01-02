+++
title = "Check a new host"
description = "Test startup, frame timing, service failures, graphics recovery and shutdown. Record what reached the player."
weight = 134
+++

Start with the [two-frame test](@/advanced/writing-a-host.md).
A pass tells you that its game survived a simulated reset and the
loop stopped on request. Now test the loop you'll ship. If you leave
the test loop in charge, even a perfect record tells you nothing
about the platform's event handling.

Keep a short log for each run. Record the build, target, renderer,
audio mode and input source. Give each event a frame number and a
name. For a load or write, include an identifier so you can match
the request to its result. Use a short run for this test. Printing
every frame can change the timing you're trying to measure.

## Start once, then refuse to start

Give `Probe` a [storage ID](@/concepts/saving-data.md) reserved for
testing in `Game::config`. With the default unset ID, the host skips
loading saved data. Run the probe through
your host's normal construction path. For these trials replace the
probe's fixed timing assertions with log entries and remove the whole
request match, including the third-frame panic. Use your platform's
close action until you add a quit button. Record when the host has read
the configuration, when storage finishes loading and when the game
enters `new`. The game must be able to inspect saved data at that
point. On an asynchronous host, delay the load deliberately and
check that no game frame slips through while you wait.

For a second run, arrange for `new` to return an error with a
distinctive message. Check these three things.

1. You can find the message in the host's error output.
2. The log contains no call to `frame`.
3. The host releases what it opened. Start again with the error
   removed and check that startup still succeeds.

Repeat with a file request just before the error. If exit hangs,
check whether the host is waiting for a loader that needs the game
thread to release space. The native host queues requests during
construction and starts its loading threads after construction
succeeds.

## Check the clock and one button

Bind quit to the release of a button. Remove the
quit binding again for the longer trials.
Record the frame number, `dt`, elapsed time, focus and button
state at the start of each game frame.

| Trial | What to look for |
| --- | --- |
| Press, hold for three frames, release | One press edge, held state across frames and one release edge. Two presses suggest the host reused an old transition. |
| Stall a variable-rate loop for a second while visible | Elapsed time includes the stall. The game step stays at or below `host::MAX_FRAME_DT` (250 milliseconds). |
| Suspend and resume a variable-rate host | The gap doesn't become a large simulation step. Check where the host resets its previous timestamp. |
| Step a fixed-rate host slowly, then quickly | Each call advances by the same simulated duration even when the real intervals differ. |

Losing focus and suspending the loop are separate events. If the
host continues to deliver frames without focus, check `ctx.focused`
before blaming the clock. The game decides whether to pause.
See [time and focus](@/concepts/frame-context.md).

## Trace a picture and a sound

Use a small picture with different corners and a short sound you can
identify. Request both in `new`. Record the frame where each result
becomes ready, then ask the game to draw the picture and start the
sound. Repeat with a deliberately missing file. A failed request
should reach the game as an error. A request that stays pending
needs a trace through the source, completion queue and preparation
calls.

Check the outputs separately.

- Capture the presented picture. Resize to a different shape and
  compare all four corners with the [projection](@/reference/projection.md)
  the game chose. Try a pointer press on one corner. A correct image
  with a misplaced press points to the conversion from output to
  game coordinates.
- Record `playback_status` during a one-shot sound and listen at the
  output. A final `Stopped` can also mean playback failed. With silent
  audio, record only what you can
  measure. A successful play request doesn't establish that samples
  reached a speaker.

## Recover without restarting the game

Keep a visible counter and a picture on screen. Change the counter,
then trigger the platform's graphics recovery path. Record when the
backend becomes usable again and when the game receives
`on_graphics_reset`. For example, the native host resets its graphics
backend and refreshes renderer capabilities before that callback.

Compare the last picture before recovery with the first usable one
afterward. Check that the picture returns and the counter continues
from the same game. If the counter starts over, look for a second
call to `new`. If only the picture disappears, check the backend's
texture resources. Record whether you forced a callback, rebuilt a
backend or actually lost a device. They exercise different code.

## Close with work outstanding

Keep the same storage ID and [register a worker](@/advanced/jobs-and-workers.md).
Write a distinct value to a test save, start the worker and ask to
quit. Record the last frame, the worker shutdown result and the
outcome of the write. The `Game` trait has no shutdown callback.
Plan this work in the host while its services are still available.

On a host that can wait at exit, bound the wait and report a timeout.
The native host checks worker shutdown and then tries to finish
storage writes with a time limit. On a platform that can discard the
page or process, also test saving during play. You may never get a
last chance to wait.

Reopen the same save location in a fresh run and read the value in
`new`. Repeat with a backend that rejects a write. Check for
[failed storage status](@/reference/storage.md) during play and make
sure your report distinguishes a failed write from a confirmed save.

For each trial keep the expected result, actual result and evidence
together. For example, a test log can establish callback order, a
capture can establish visible recovery and a second run can establish
persistence. Leave any output you couldn't observe marked unverified.
